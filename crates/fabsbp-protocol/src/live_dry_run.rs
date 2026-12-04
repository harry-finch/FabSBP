//! `LEVEL 6 — AUTOMATED NON-CUTTING JOB` dry-run `.sbp` executor for `M13` (`R-017`).
//!
//! Safety guarantees enforced by construction:
//! - Requires `HardwareAuthorityLevel::Level6AutomatedNonCuttingJob` via `ensure_authority`.
//! - Structurally **impossible** to emit `0xF0` digital output writes or any Modbus spindle
//!   command (`OUT == 0x00` verified before starting, during pauses, and after completion).
//! - Any spindle (`C6`/`TR`) or output (`SO`) step in the compiled plan is explicitly recorded
//!   as inhibited (`inhibited_outputs_count`) and never sent to USB.
//! - Supports live lock-free `Feed override` (`25..=150 %`, cutting segments only, rapids
//!   unchanged), clean `Pause` (`0x78` + `SafeZ` retract) / `Resume` (exact `±0 pas`), and
//!   clean `Stop / Abort` (`0x78` + `SafeZ` + `0xC0` session disarm).

use crate::live_manual::{
    await_completion_and_idle, build_immediate_end_block, encode_ramped_linear_steps,
    exchange_st50, execute_move_segments, pack_stream_192, prepare_stream_192,
    push_interpolated_segment_steps, set_active_op, LiveV2xxTelemetry, ManualMoveSegment,
    PositionProvenance, MANUAL_MAX_SPEED_XY_MM_S, MANUAL_MAX_SPEED_Z_MM_S, MANUAL_START_SPEED_MM_S,
    V2XX_MIN_ENCODABLE_SPEED_MM_S,
};
use crate::live_readonly::{Cp210xReadOnlyLink, IO_TIMEOUT};
use crate::stepgen::{
    mm_to_steps, steps_to_mm, STEPS_PER_MM_XY, STEPS_PER_MM_Z, V2XX_CUT_BLOCK_LEN,
};
use crate::v2xx::{
    decode_step_stream, input_bits, verify_motion_block, V2xxControlCommand, V2xxMotionAck6,
};
use crate::ProtocolError;
use fabsbp_core::Point3Mm;
use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// Durable lifecycle & physical-confirmation event pushed directly by the V2xx worker thread
/// to the daemon's journal writer (`INT-AUDIT-02.1`, strictly decoupled from UI polling).
///
/// `EventConfirmed` is ONLY emitted after `ST50` idle confirmation or a completed non-motion
/// step boundary — NEVER from `ACK6` ring-buffer projection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LiveJobEvent {
    Started { run_id: u64 },
    EventConfirmed { run_id: u64, completed_count: usize },
    PauseConfirmed { run_id: u64 },
    Resumed { run_id: u64 },
    Completed { run_id: u64, total_events: usize },
    Aborted { run_id: u64, detail: Option<String> },
    Faulted { run_id: u64, detail: String },
}

/// Live execution phase of an automated `LEVEL 6` dry-run `.sbp` job.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LiveJobPhase {
    #[default]
    Idle,
    Running,
    Paused,
    Completed,
    Aborted,
    Faulted,
}

/// Self-contained motion or control step compiled from `ExecutionPlan` for `LEVEL 6` dry-run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum LiveDryRunStep {
    /// Linear or rapid move to absolute **machine** step counters.
    Linear {
        event_index: usize,
        source_line: usize,
        target_steps: [i32; 3],
        feed_mm_s: f64,
        is_rapid: bool,
    },
    /// Circular or helical `CG` arc to absolute **machine** mm target.
    Arc {
        event_index: usize,
        source_line: usize,
        target_machine_mm: Point3Mm,
        center_offset_xy_mm: (f64, f64),
        clockwise: bool,
        feed_mm_s: f64,
    },
    /// Programmed dwell (`PAUSE <seconds>`).
    Dwell {
        event_index: usize,
        source_line: usize,
        duration_s: f64,
    },
    /// Indefinite operator pause (`PAUSE` or `PAUSE "message"`) awaiting explicit Resume/Stop (`AUD-003`).
    OperatorPause {
        event_index: usize,
        source_line: usize,
        message: Option<String>,
    },
    /// Spindle or output intent explicitly inhibited in `LEVEL 6` dry-run (`OUT == 0x00`).
    InhibitedOutput {
        event_index: usize,
        source_line: usize,
        label: String,
    },
}

/// Complete `LEVEL 6` dry-run job payload dispatched to the live V2xx worker thread.
#[derive(Debug, Clone, PartialEq)]
pub struct LiveDryRunJob {
    pub run_id: u64,
    pub source_file: String,
    pub plan_sha256: String,
    pub total_plan_events: usize,
    pub planned_duration_s: f64,
    pub safe_z_machine_steps: i32,
    /// Effective profile XY velocity ceiling (`mm/s`), strictly enforced AFTER feed override (`AUD-108`).
    pub max_xy_mm_s: f64,
    /// Effective profile Z velocity ceiling (`mm/s`), strictly enforced AFTER feed override & on `SafeZ` retract (`AUD-108`).
    pub max_z_mm_s: f64,
    pub steps: Vec<LiveDryRunStep>,
}

/// Applies `feed_override_pct` and strictly re-clamps to the active profile ceiling (`AUD-108`).
#[must_use]
pub fn effective_live_feed_mm_s(
    base_feed_mm_s: f64,
    override_pct: u16,
    profile_ceiling_mm_s: f64,
) -> f64 {
    let cap = profile_ceiling_mm_s.max(V2XX_MIN_ENCODABLE_SPEED_MM_S);
    let scale = f64::from(override_pct.clamp(25, 150)) / 100.0;
    (base_feed_mm_s * scale).clamp(V2XX_MIN_ENCODABLE_SPEED_MM_S, cap)
}

/// Computes the safe auxiliary retract/reentry velocity respecting the profile ceiling (`AUD-108`).
#[must_use]
pub fn bounded_auxiliary_speed_mm_s(nominal_mm_s: f64, profile_ceiling_mm_s: f64) -> f64 {
    let cap = profile_ceiling_mm_s.max(V2XX_MIN_ENCODABLE_SPEED_MM_S);
    nominal_mm_s.min(cap).max(V2XX_MIN_ENCODABLE_SPEED_MM_S)
}

/// Encodes a circular or helical `CG` arc into gap-free `192 B` V2xx motion blocks (`±0` steps).
///
/// Full 360° circles (`start_steps == end_steps` with non-zero radius) are encoded across all
/// four quadrants and verified to emit non-zero step events (`R-032`).
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    clippy::too_many_lines
)]
pub fn encode_ramped_arc_steps(
    start_steps: [i32; 3],
    end_machine_mm: Point3Mm,
    center_offset_xy_mm: (f64, f64),
    clockwise: bool,
    feed_mm_s: f64,
) -> Result<Vec<Vec<u8>>, ProtocolError> {
    encode_ramped_arc_steps_with_chord_tol(
        start_steps,
        end_machine_mm,
        center_offset_xy_mm,
        clockwise,
        feed_mm_s,
        None,
        None,
    )
}

/// Encodes a circular or helical `CG` arc with optional explicit chordal sagitta tolerance
/// (`arc_chord_tol_mm`, `R-034`) and optional explicit entry/exit speeds (`R-035`).
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    clippy::too_many_lines
)]
pub fn encode_ramped_arc_steps_with_chord_tol(
    start_steps: [i32; 3],
    end_machine_mm: Point3Mm,
    center_offset_xy_mm: (f64, f64),
    clockwise: bool,
    feed_mm_s: f64,
    arc_chord_tol_mm: Option<f64>,
    boundary_speeds_mm_s: Option<(f64, f64)>,
) -> Result<Vec<Vec<u8>>, ProtocolError> {
    let start_mm = steps_to_mm(start_steps);
    let end_steps = mm_to_steps(end_machine_mm);

    let cx = start_mm.x + center_offset_xy_mm.0;
    let cy = start_mm.y + center_offset_xy_mm.1;
    let radius = center_offset_xy_mm.0.hypot(center_offset_xy_mm.1);
    if radius < 1e-4 {
        if start_steps == end_steps {
            return Ok(Vec::new());
        }
        let delta = [
            end_steps[0] - start_steps[0],
            end_steps[1] - start_steps[1],
            end_steps[2] - start_steps[2],
        ];
        return encode_ramped_linear_steps(delta, feed_mm_s);
    }

    let a0 = (start_mm.y - cy).atan2(start_mm.x - cx);
    let a1 = (end_machine_mm.y - cy).atan2(end_machine_mm.x - cx);
    let sweep = if start_steps == end_steps {
        // Exact 360° full circle regardless of ±0.5-step quantization between `start_mm` and `end_machine_mm` (`R-032`).
        TAU
    } else {
        let mut s = if clockwise { a0 - a1 } else { a1 - a0 };
        while s <= 1e-6 {
            s += TAU;
        }
        s
    };

    let arc_len = radius * sweep;
    let segments = if let Some(tol) = arc_chord_tol_mm {
        let safe_tol = tol.clamp(0.002, radius * 0.5);
        // Exact chordal sagitta bound: h = R * (1 - cos(dtheta / 2)) <= safe_tol.
        let cos_half = (1.0 - safe_tol / radius).clamp(-1.0, 1.0);
        let max_dtheta = (2.0 * cos_half.acos()).max(1e-3);
        let by_tol = (sweep / max_dtheta).ceil() as usize;
        by_tol.clamp(8, 2048)
    } else {
        ((arc_len / 0.35).ceil() as usize).clamp(8, 512)
    };
    let speed = feed_mm_s.clamp(3.5, MANUAL_MAX_SPEED_XY_MM_S);
    let (v_start_in, v_end_out) = boundary_speeds_mm_s.map_or_else(
        || {
            let vs = MANUAL_START_SPEED_MM_S.min(speed);
            (vs, vs)
        },
        |(vi, vo)| (vi.clamp(3.5, speed), vo.clamp(3.5, speed)),
    );

    let mut raw_stream = Vec::with_capacity(((arc_len * STEPS_PER_MM_XY) as usize) * 2 + 256);
    raw_stream.extend_from_slice(&[0x74, 0x00]);
    let mut cur_steps = start_steps;
    let mut has_header = false;
    let mut last_dir = 0_u8;
    let mut last_reload = 0_u16;
    let mut s_traveled = 0.0_f64;

    for i in 1..=segments {
        let next_steps = if i == segments {
            end_steps
        } else {
            let frac = (i as f64) / (segments as f64);
            let angle = if clockwise {
                a0 - sweep * frac
            } else {
                a0 + sweep * frac
            };
            let pt = Point3Mm {
                x: cx + radius * angle.cos(),
                y: cy + radius * angle.sin(),
                z: start_mm.z + (end_machine_mm.z - start_mm.z) * frac,
            };
            mm_to_steps(pt)
        };
        let delta = [
            next_steps[0] - cur_steps[0],
            next_steps[1] - cur_steps[1],
            next_steps[2] - cur_steps[2],
        ];
        if delta == [0, 0, 0] {
            continue;
        }
        let seg_len = (f64::from(delta[0]) / STEPS_PER_MM_XY)
            .hypot(f64::from(delta[1]) / STEPS_PER_MM_XY)
            .hypot(f64::from(delta[2]) / STEPS_PER_MM_Z)
            .max(1e-6);
        let s_next = (s_traveled + seg_len).min(arc_len);
        let v_in = speed
            .min(
                v_start_in
                    .mul_add(v_start_in, 2.0 * CHAIN_ACCEL_MM_S2 * s_traveled)
                    .sqrt(),
            )
            .min(
                v_end_out
                    .mul_add(
                        v_end_out,
                        2.0 * CHAIN_ACCEL_MM_S2 * (arc_len - s_traveled).max(0.0),
                    )
                    .sqrt(),
            );
        let v_out = speed
            .min(
                v_start_in
                    .mul_add(v_start_in, 2.0 * CHAIN_ACCEL_MM_S2 * s_next)
                    .sqrt(),
            )
            .min(
                v_end_out
                    .mul_add(
                        v_end_out,
                        2.0 * CHAIN_ACCEL_MM_S2 * (arc_len - s_next).max(0.0),
                    )
                    .sqrt(),
            );
        push_interpolated_segment_steps(
            &mut raw_stream,
            delta,
            v_in,
            speed,
            v_out,
            CHAIN_ACCEL_MM_S2,
            &mut has_header,
            &mut last_dir,
            &mut last_reload,
        );
        s_traveled = s_next;
        cur_steps = next_steps;
    }

    raw_stream.push(0x78);
    let blocks = pack_stream_192(&raw_stream)?;

    // Independently verify every checksum, non-empty motion for non-zero radius, and exact ±0 step decode BEFORE returning.
    let mut concat = Vec::with_capacity(blocks.len() * (V2XX_CUT_BLOCK_LEN - 1));
    for block in &blocks {
        concat.extend_from_slice(verify_motion_block(block)?);
    }
    let decoded = decode_step_stream(&concat)?;
    let expected = [
        end_steps[0] - start_steps[0],
        end_steps[1] - start_steps[1],
        end_steps[2] - start_steps[2],
    ];
    if !decoded.ended_cleanly || decoded.delta_steps != expected || decoded.total_step_events == 0 {
        return Err(ProtocolError::ConstrainedMotionBoundViolation(format!(
            "vérification arc CG pré-USB échouée : attendu {expected:?}, décodé {:?} ({} pas)",
            decoded.delta_steps, decoded.total_step_events
        )));
    }
    Ok(blocks)
}

/// Encodes only the remaining portion of an arc after an interruption at `paused_at`,
/// guaranteeing that a completed full circle never re-executes a second full revolution (`R-032`).
pub fn encode_arc_remainder_after_pause(
    paused_at: [i32; 3],
    target_machine_mm: Point3Mm,
    center_machine_xy_mm: (f64, f64),
    clockwise: bool,
    feed_mm_s: f64,
    already_moved_steps: u32,
) -> Result<Vec<Vec<u8>>, ProtocolError> {
    let end_steps = mm_to_steps(target_machine_mm);
    // If the cutter already moved on this arc and stopped right on the target endpoint,
    // no remaining sweep exists — never trigger a spurious second 360° circle.
    if already_moved_steps > 0 && paused_at == end_steps {
        return Ok(Vec::new());
    }
    let cur_mm = steps_to_mm(paused_at);
    let offset = (
        center_machine_xy_mm.0 - cur_mm.x,
        center_machine_xy_mm.1 - cur_mm.y,
    );
    encode_ramped_arc_steps(paused_at, target_machine_mm, offset, clockwise, feed_mm_s)
}

/// Single decoded step sample reconstructed offline from `192 B` V2xx motion blocks (`R-032` / `R-034` / `R-035`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DecodedStepSample {
    pub steps: [i32; 3],
    pub position_mm: Point3Mm,
    /// Instantaneous step-timer rate converted to effective feed in `mm/s` (from `0x40`/`0x60..0x6F`).
    pub step_rate_hz: f64,
    pub dt_s: f64,
}

/// Full offline trajectory reconstructed step-by-step from framed V2xx motion blocks.
#[derive(Debug, Clone, PartialEq)]
pub struct DecodedTrajectory {
    pub samples: Vec<DecodedStepSample>,
    pub total_step_events: u32,
    pub total_distance_mm: f64,
    pub total_duration_s: f64,
    pub bounds_min_mm: Point3Mm,
    pub bounds_max_mm: Point3Mm,
    pub ended_cleanly: bool,
}

/// Reconstructs the exact step-by-step XYZ trajectory and timing decoded from framed `192 B`
/// V2xx motion blocks (`R-032`, `R-034`, `R-035`).
#[allow(clippy::too_many_lines)]
pub fn reconstruct_trajectory_from_blocks(
    start_steps: [i32; 3],
    blocks: &[Vec<u8>],
) -> Result<DecodedTrajectory, ProtocolError> {
    use crate::v2xx::V2XX_TIMER_CLOCK_HZ;

    let start_mm = steps_to_mm(start_steps);
    let mut samples = vec![DecodedStepSample {
        steps: start_steps,
        position_mm: start_mm,
        step_rate_hz: 0.0,
        dt_s: 0.0,
    }];
    let mut bounds_min = start_mm;
    let mut bounds_max = start_mm;
    if blocks.is_empty() {
        return Ok(DecodedTrajectory {
            samples,
            total_step_events: 0,
            total_distance_mm: 0.0,
            total_duration_s: 0.0,
            bounds_min_mm: bounds_min,
            bounds_max_mm: bounds_max,
            ended_cleanly: true,
        });
    }

    let payload_len = V2XX_CUT_BLOCK_LEN - 1;
    let mut concat = Vec::with_capacity(blocks.len() * payload_len);
    for block in blocks {
        concat.extend_from_slice(verify_motion_block(block)?);
    }

    let mut dirs = [1_i32; 3];
    let mut cur = start_steps;
    let mut prev_mm = start_mm;
    let mut cur_reload: u16 = 0xD000;
    let mut total_step_events = 0_u32;
    let mut total_distance_mm = 0.0_f64;
    let mut total_duration_s = 0.0_f64;
    let mut ended_cleanly = false;
    let mut idx = 0_usize;

    while idx < concat.len() {
        let byte = concat[idx];
        match byte {
            0x00 => idx += 1,
            0x74 => {
                if idx + 1 >= concat.len() {
                    return Err(ProtocolError::TruncatedStepStream { offset: idx });
                }
                idx += 2;
            }
            0x78 => {
                ended_cleanly = true;
                break;
            }
            0x40 => {
                if idx + 8 > concat.len() {
                    return Err(ProtocolError::TruncatedStepStream { offset: idx });
                }
                let dir_byte = concat[idx + 1];
                dirs = [
                    if (dir_byte & 0x01) != 0 { 1 } else { -1 },
                    if (dir_byte & 0x02) != 0 { 1 } else { -1 },
                    if (dir_byte & 0x04) != 0 { 1 } else { -1 },
                ];
                cur_reload = u16::from_be_bytes([concat[idx + 6], concat[idx + 7]]);
                idx += 8;
            }
            0x60..=0x6F => {
                if idx + 1 >= concat.len() {
                    return Err(ProtocolError::TruncatedStepStream { offset: idx });
                }
                let hi = byte | 0x90;
                cur_reload = u16::from_be_bytes([hi, concat[idx + 1]]);
                idx += 2;
            }
            0x01..=0x3F => {
                let interpolated_biaxis = (byte & 0x01) != 0;
                if interpolated_biaxis && idx + 1 >= concat.len() {
                    return Err(ProtocolError::TruncatedStepStream { offset: idx });
                }
                if (byte & 0x02) != 0 {
                    cur[0] += dirs[0];
                }
                if (byte & 0x04) != 0 {
                    cur[1] += dirs[1];
                }
                if (byte & 0x08) != 0 {
                    cur[2] += dirs[2];
                }
                if interpolated_biaxis {
                    if (byte & 0x02) != 0 && (byte & 0x04) == 0 {
                        cur[1] += dirs[1];
                    } else if (byte & 0x04) != 0 && (byte & 0x02) == 0 {
                        cur[0] += dirs[0];
                    }
                }
                if (byte & 0x1E) != 0 {
                    total_step_events = total_step_events.saturating_add(1);
                    let ticks = (65_536_u32.saturating_sub(u32::from(cur_reload))).max(1);
                    let rate_hz = f64::from(V2XX_TIMER_CLOCK_HZ) / f64::from(ticks);
                    let dt_s = 1.0 / rate_hz;
                    let mm = steps_to_mm(cur);
                    let ds = (mm.x - prev_mm.x)
                        .hypot(mm.y - prev_mm.y)
                        .hypot(mm.z - prev_mm.z);
                    total_distance_mm += ds;
                    total_duration_s += dt_s;
                    bounds_min.x = bounds_min.x.min(mm.x);
                    bounds_min.y = bounds_min.y.min(mm.y);
                    bounds_min.z = bounds_min.z.min(mm.z);
                    bounds_max.x = bounds_max.x.max(mm.x);
                    bounds_max.y = bounds_max.y.max(mm.y);
                    bounds_max.z = bounds_max.z.max(mm.z);
                    samples.push(DecodedStepSample {
                        steps: cur,
                        position_mm: mm,
                        step_rate_hz: rate_hz,
                        dt_s,
                    });
                    prev_mm = mm;
                }
                idx += if interpolated_biaxis { 2 } else { 1 };
            }
            other => {
                return Err(ProtocolError::UnknownStepOpcode {
                    offset: idx,
                    byte: other,
                });
            }
        }
    }

    Ok(DecodedTrajectory {
        samples,
        total_step_events,
        total_distance_mm,
        total_duration_s,
        bounds_min_mm: bounds_min,
        bounds_max_mm: bounds_max,
        ended_cleanly,
    })
}

/// Offline encoded motion chunk preserving OpenSBP event provenance (`R-032`).
#[derive(Debug, Clone)]
pub struct OfflineEncodedChunk {
    pub event_indices: Vec<usize>,
    pub source_lines: Vec<usize>,
    pub start_steps: [i32; 3],
    pub end_steps: [i32; 3],
    pub blocks: Vec<Vec<u8>>,
    pub block_event_indices: Vec<usize>,
}

/// Encodes a sequence of `LiveDryRunStep` offline into exact `192 B` V2xx motion blocks using
/// the same encoder as live execution, preserving event provenance for every block (`R-032`).
#[allow(clippy::too_many_lines)]
pub fn encode_dry_run_steps_offline(
    start_steps: [i32; 3],
    steps: &[LiveDryRunStep],
    override_pct: u16,
    max_xy_mm_s: f64,
    max_z_mm_s: f64,
) -> Result<Vec<OfflineEncodedChunk>, ProtocolError> {
    let mut chunks = Vec::new();
    let mut cur = start_steps;
    let mut step_idx = 0_usize;

    while step_idx < steps.len() {
        match &steps[step_idx] {
            LiveDryRunStep::Linear {
                event_index,
                source_line,
                target_steps,
                feed_mm_s,
                is_rapid: true,
            } => {
                let delta = [
                    target_steps[0] - cur[0],
                    target_steps[1] - cur[1],
                    target_steps[2] - cur[2],
                ];
                if delta != [0, 0, 0] {
                    let blocks = encode_ramped_linear_steps(delta, *feed_mm_s)?;
                    let blk_evs = vec![*event_index; blocks.len()];
                    chunks.push(OfflineEncodedChunk {
                        event_indices: vec![*event_index],
                        source_lines: vec![*source_line],
                        start_steps: cur,
                        end_steps: *target_steps,
                        blocks,
                        block_event_indices: blk_evs,
                    });
                }
                cur = *target_steps;
                step_idx += 1;
            }
            LiveDryRunStep::Linear {
                is_rapid: false, ..
            } => {
                let mut chain = Vec::new();
                let mut ev_indices = Vec::new();
                let mut src_lines = Vec::new();
                let mut chain_end = step_idx;
                let mut prev_pos = cur;
                let mut prev_delta: Option<[i32; 3]> = None;

                while chain_end < steps.len() {
                    let LiveDryRunStep::Linear {
                        event_index: ev_i,
                        source_line: src_l,
                        target_steps: tgt,
                        feed_mm_s: spd,
                        is_rapid: false,
                    } = &steps[chain_end]
                    else {
                        break;
                    };
                    let d = [
                        tgt[0] - prev_pos[0],
                        tgt[1] - prev_pos[1],
                        tgt[2] - prev_pos[2],
                    ];
                    if let Some(pd) = prev_delta {
                        if d != [0, 0, 0] && !segments_are_smoothly_chainable(pd, d) {
                            break;
                        }
                    }
                    if d != [0, 0, 0] {
                        prev_delta = Some(d);
                    }
                    let seg_is_z = d[0] == 0 && d[1] == 0 && d[2] != 0;
                    let axis_cap = if seg_is_z { max_z_mm_s } else { max_xy_mm_s };
                    chain.push(PolylineSegment {
                        event_index: *ev_i,
                        target_steps: *tgt,
                        feed_mm_s: effective_live_feed_mm_s(*spd, override_pct, axis_cap),
                    });
                    ev_indices.push(*ev_i);
                    src_lines.push(*src_l);
                    prev_pos = *tgt;
                    chain_end += 1;
                }

                let encoded = encode_continuous_polyline(cur, &chain)?;
                if !encoded.blocks.is_empty() {
                    chunks.push(OfflineEncodedChunk {
                        event_indices: ev_indices,
                        source_lines: src_lines,
                        start_steps: cur,
                        end_steps: prev_pos,
                        blocks: encoded.blocks,
                        block_event_indices: encoded.block_event_indices,
                    });
                }
                cur = prev_pos;
                step_idx = chain_end;
            }
            LiveDryRunStep::Arc {
                event_index,
                source_line,
                target_machine_mm,
                center_offset_xy_mm,
                clockwise,
                feed_mm_s,
            } => {
                let eff_speed = effective_live_feed_mm_s(*feed_mm_s, override_pct, max_xy_mm_s);
                let blocks = encode_ramped_arc_steps(
                    cur,
                    *target_machine_mm,
                    *center_offset_xy_mm,
                    *clockwise,
                    eff_speed,
                )?;
                let end_steps = mm_to_steps(*target_machine_mm);
                if !blocks.is_empty() {
                    let blk_evs = vec![*event_index; blocks.len()];
                    chunks.push(OfflineEncodedChunk {
                        event_indices: vec![*event_index],
                        source_lines: vec![*source_line],
                        start_steps: cur,
                        end_steps,
                        blocks,
                        block_event_indices: blk_evs,
                    });
                }
                cur = end_steps;
                step_idx += 1;
            }
            LiveDryRunStep::Dwell { .. }
            | LiveDryRunStep::OperatorPause { .. }
            | LiveDryRunStep::InhibitedOutput { .. } => {
                step_idx += 1;
            }
        }
    }

    Ok(chunks)
}

/// Shared runtime controls for a `LEVEL 6` dry-run `.sbp` job.
pub struct DryRunControls<'a> {
    pub stop_flag: &'a Arc<AtomicBool>,
    pub abort_retract_stop_flag: &'a Arc<AtomicBool>,
    pub pause_flag: &'a Arc<AtomicBool>,
    pub resume_flag: &'a Arc<AtomicBool>,
    pub feed_override_pct: &'a Arc<AtomicU16>,
    pub event_tx: Option<&'a mpsc::Sender<LiveJobEvent>>,
}

/// Explicit, auditable outcome of the abort -> retract -> `0xC0` disarm -> `ST50` sequence (`INT-AUDIT-02.2`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AbortDisarmOutcome {
    pub phase: LiveJobPhase,
    pub retract_completed: bool,
    pub disarm_confirmed: bool,
    pub final_status: Option<crate::v2xx::V2xxStatus50>,
    pub error_detail: Option<String>,
}

/// Executes the controlled abort -> `SafeZ` retract -> `0xC0` session disarm -> `ST50` verification
/// sequence without ever masking an intermediate retract, disarm, `OUT != 0`, or `IN4` failure.
pub fn run_abort_disarm_sequence<Ctx, FRetract, FDisarm, FPoll>(
    ctx: &mut Ctx,
    in4_fault: bool,
    retract_stop_flag: &Arc<AtomicBool>,
    retract_fn: FRetract,
    disarm_fn: FDisarm,
    poll_fn: FPoll,
) -> AbortDisarmOutcome
where
    FRetract: FnOnce(&mut Ctx, &Arc<AtomicBool>) -> Result<(), ProtocolError>,
    FDisarm: FnOnce(&mut Ctx) -> Result<(), ProtocolError>,
    FPoll: FnOnce(&mut Ctx) -> Result<crate::v2xx::V2xxStatus50, ProtocolError>,
{
    let mut errors: Vec<String> = Vec::new();
    if in4_fault {
        errors.push("arrêt d'urgence Stop (IN4) déclenché pendant le job".to_owned());
    }

    let retract_completed = if in4_fault {
        false
    } else if retract_stop_flag.load(Ordering::SeqCst) {
        errors.push("dégagement Z d'abandon interrompu par un second Stop".to_owned());
        false
    } else {
        match retract_fn(ctx, retract_stop_flag) {
            Ok(()) if retract_stop_flag.load(Ordering::SeqCst) => {
                errors.push("dégagement Z d'abandon interrompu par un second Stop".to_owned());
                false
            }
            Ok(()) => true,
            Err(err) => {
                errors.push(format!("échec du dégagement Z d'abandon : {err}"));
                false
            }
        }
    };

    let disarm_confirmed = match disarm_fn(ctx) {
        Ok(()) => true,
        Err(err) => {
            errors.push(format!("échec du désarmement session 0xC0 : {err}"));
            false
        }
    };

    let final_status = match poll_fn(ctx) {
        Ok(st) => {
            if st.outputs_low != 0 {
                errors.push(format!(
                    "sorties non nulles après abandon : OUT=0x{:02X}",
                    st.outputs_low
                ));
            }
            if st.in4_stop_triggered() && !in4_fault {
                errors.push(
                    "arrêt d'urgence Stop (IN4) actif après dégagement/désarmement".to_owned(),
                );
            }
            Some(st)
        }
        Err(err) => {
            errors.push(format!("vérification ST50 post-abandon impossible : {err}"));
            None
        }
    };

    let clean_abort = !in4_fault && retract_completed && disarm_confirmed && errors.is_empty();
    let error_detail = if errors.is_empty() {
        None
    } else {
        Some(errors.join(" ; "))
    };
    AbortDisarmOutcome {
        phase: if clean_abort {
            LiveJobPhase::Aborted
        } else {
            LiveJobPhase::Faulted
        },
        retract_completed,
        disarm_confirmed,
        final_status,
        error_detail,
    }
}

fn emit_job_event(controls: &DryRunControls<'_>, event: LiveJobEvent) {
    if let Some(tx) = controls.event_tx {
        let _ = tx.send(event);
    }
}

enum StreamOutcome {
    Finished,
    Paused,
    Aborted,
    In4Fault,
}

const CHAIN_ACCEL_MM_S2: f64 = 320.0;

/// One cutting linear segment inside a continuous look-ahead polyline stream.
#[derive(Debug, Clone, Copy)]
pub struct PolylineSegment {
    pub event_index: usize,
    pub target_steps: [i32; 3],
    pub feed_mm_s: f64,
}

/// Encoded continuous multi-segment stream with exact per-block metadata for live telemetry.
pub struct EncodedPolylineStream {
    pub blocks: Vec<Vec<u8>>,
    pub block_cum_steps: Vec<[i32; 3]>,
    pub block_event_indices: Vec<usize>,
}

/// Decodes exact cumulative machine steps at the end of EVERY `192 B` block in a stream,
/// preserving `0x40` direction state across block boundaries (including `-X`, `-Y`, `-Z` moves!).
pub fn compute_cumulative_block_steps(start_steps: [i32; 3], blocks: &[Vec<u8>]) -> Vec<[i32; 3]> {
    if blocks.is_empty() {
        return Vec::new();
    }
    let payload_len = V2XX_CUT_BLOCK_LEN - 1;
    let mut concat = Vec::with_capacity(blocks.len() * payload_len);
    for block in blocks {
        if let Ok(payload) = verify_motion_block(block) {
            concat.extend_from_slice(payload);
        }
    }

    let mut out = Vec::with_capacity(blocks.len());
    let mut dirs = [1_i32; 3];
    let mut cur = start_steps;
    let mut idx = 0_usize;
    let mut next_block_boundary = payload_len;

    while idx < concat.len() {
        while idx >= next_block_boundary && out.len() < blocks.len() {
            out.push(cur);
            next_block_boundary += payload_len;
        }
        let byte = concat[idx];
        match byte {
            0x74 | 0x60..=0x6F => idx += 2,
            0x78 => break,
            0x40 => {
                if idx + 8 > concat.len() {
                    break;
                }
                let dir_byte = concat[idx + 1];
                dirs = [
                    if (dir_byte & 0x01) != 0 { 1 } else { -1 },
                    if (dir_byte & 0x02) != 0 { 1 } else { -1 },
                    if (dir_byte & 0x04) != 0 { 1 } else { -1 },
                ];
                idx += 8;
            }
            0x01..=0x3F => {
                let interpolated_biaxis = (byte & 0x01) != 0;
                if interpolated_biaxis && idx + 1 >= concat.len() {
                    break;
                }
                if (byte & 0x02) != 0 {
                    cur[0] += dirs[0];
                }
                if (byte & 0x04) != 0 {
                    cur[1] += dirs[1];
                }
                if (byte & 0x08) != 0 {
                    cur[2] += dirs[2];
                }
                if interpolated_biaxis {
                    if (byte & 0x02) != 0 && (byte & 0x04) == 0 {
                        cur[1] += dirs[1];
                    } else if (byte & 0x04) != 0 && (byte & 0x02) == 0 {
                        cur[0] += dirs[0];
                    }
                }
                idx += if interpolated_biaxis { 2 } else { 1 };
            }
            _ => idx += 1,
        }
    }
    while out.len() < blocks.len() {
        out.push(cur);
    }
    out
}

/// Returns `true` when two consecutive cutting segments should stay chained in ONE continuous
/// V2xx stream (smooth curve / circle chords with turn angle `< ~81°` and no pure-Z switch).
#[allow(clippy::similar_names)]
fn segments_are_smoothly_chainable(prev_delta: [i32; 3], next_delta: [i32; 3]) -> bool {
    let p_dx = f64::from(prev_delta[0]) / STEPS_PER_MM_XY;
    let p_dy = f64::from(prev_delta[1]) / STEPS_PER_MM_XY;
    let p_dz = f64::from(prev_delta[2]) / STEPS_PER_MM_Z;
    let p_len = p_dx.hypot(p_dy).hypot(p_dz);

    let n_dx = f64::from(next_delta[0]) / STEPS_PER_MM_XY;
    let n_dy = f64::from(next_delta[1]) / STEPS_PER_MM_XY;
    let n_dz = f64::from(next_delta[2]) / STEPS_PER_MM_Z;
    let n_len = n_dx.hypot(n_dy).hypot(n_dz);

    if p_len < 1e-4 || n_len < 1e-4 {
        return true;
    }
    let prev_is_z_dominant = (p_dz.abs() / p_len) > 0.7;
    let next_is_z_dominant = (n_dz.abs() / n_len) > 0.7;
    if prev_is_z_dominant != next_is_z_dominant {
        return false;
    }
    let cos_theta = (p_dx * n_dx + p_dy * n_dy + p_dz * n_dz) / (p_len * n_len);
    cos_theta > 0.15
}

/// Encodes a chain of consecutive cutting linear segments into ONE continuous gap-free `192 B`
/// V2xx stream with look-ahead corner blending and pre-USB `±0` step verification.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    clippy::too_many_lines
)]
pub fn encode_continuous_polyline(
    start_steps: [i32; 3],
    segments: &[PolylineSegment],
) -> Result<EncodedPolylineStream, ProtocolError> {
    struct SegGeom {
        event_index: usize,
        delta: [i32; 3],
        len_mm: f64,
        unit: [f64; 3],
        v_max: f64,
    }

    let mut geoms = Vec::with_capacity(segments.len());
    let mut cur = start_steps;
    for seg in segments {
        let delta = [
            seg.target_steps[0] - cur[0],
            seg.target_steps[1] - cur[1],
            seg.target_steps[2] - cur[2],
        ];
        if delta == [0, 0, 0] {
            continue;
        }
        let dx = f64::from(delta[0]) / STEPS_PER_MM_XY;
        let dy = f64::from(delta[1]) / STEPS_PER_MM_XY;
        let dz = f64::from(delta[2]) / STEPS_PER_MM_Z;
        let len_mm = dx.hypot(dy).hypot(dz).max(1e-6);
        let z_dom = (dz.abs() / len_mm) > 0.7;
        let axis_cap = if z_dom {
            MANUAL_MAX_SPEED_Z_MM_S
        } else {
            MANUAL_MAX_SPEED_XY_MM_S
        };
        let v_max = seg.feed_mm_s.clamp(3.5, axis_cap);
        geoms.push(SegGeom {
            event_index: seg.event_index,
            delta,
            len_mm,
            unit: [dx / len_mm, dy / len_mm, dz / len_mm],
            v_max,
        });
        cur = seg.target_steps;
    }

    if geoms.is_empty() {
        return Ok(EncodedPolylineStream {
            blocks: Vec::new(),
            block_cum_steps: Vec::new(),
            block_event_indices: Vec::new(),
        });
    }

    let n = geoms.len();
    let mut v_junc = vec![0.0_f64; n + 1];
    v_junc[0] = MANUAL_START_SPEED_MM_S.min(geoms[0].v_max);
    v_junc[n] = MANUAL_START_SPEED_MM_S.min(geoms[n - 1].v_max);
    for i in 1..n {
        let g0 = &geoms[i - 1];
        let g1 = &geoms[i];
        let v_pair = g0.v_max.min(g1.v_max);
        let cos_t = (g0.unit[0] * g1.unit[0] + g0.unit[1] * g1.unit[1] + g0.unit[2] * g1.unit[2])
            .clamp(-1.0, 1.0);
        let v_min_corner = MANUAL_START_SPEED_MM_S.min(v_pair);
        v_junc[i] = if cos_t >= 0.94 {
            v_pair
        } else if cos_t <= 0.15 {
            v_min_corner
        } else {
            (v_pair * cos_t * cos_t).max(v_min_corner)
        };
    }

    // Backward + forward trapezoidal acceleration look-ahead (`320 mm/s²`).
    for i in (0..n).rev() {
        let max_entry = (v_junc[i + 1]
            .mul_add(v_junc[i + 1], 2.0 * CHAIN_ACCEL_MM_S2 * geoms[i].len_mm))
        .sqrt();
        v_junc[i] = v_junc[i].min(max_entry).min(geoms[i].v_max);
    }
    for i in 0..n {
        let max_exit =
            (v_junc[i].mul_add(v_junc[i], 2.0 * CHAIN_ACCEL_MM_S2 * geoms[i].len_mm)).sqrt();
        v_junc[i + 1] = v_junc[i + 1].min(max_exit).min(geoms[i].v_max);
    }

    let total_steps_est: usize = geoms
        .iter()
        .map(|g| {
            g.delta[0]
                .unsigned_abs()
                .max(g.delta[1].unsigned_abs())
                .max(g.delta[2].unsigned_abs()) as usize
        })
        .sum();
    let mut raw_stream = Vec::with_capacity(total_steps_est + n * 16 + 64);
    raw_stream.extend_from_slice(&[0x74, 0x00]);

    let mut has_header = false;
    let mut last_dir = 0_u8;
    let mut last_reload = 0_u16;
    let mut seg_byte_marks: Vec<(usize, usize)> = Vec::with_capacity(n);

    for (i, g) in geoms.iter().enumerate() {
        push_interpolated_segment_steps(
            &mut raw_stream,
            g.delta,
            v_junc[i],
            g.v_max,
            v_junc[i + 1],
            CHAIN_ACCEL_MM_S2,
            &mut has_header,
            &mut last_dir,
            &mut last_reload,
        );
        seg_byte_marks.push((raw_stream.len(), g.event_index));
    }

    raw_stream.push(0x78);
    let blocks = pack_stream_192(&raw_stream)?;

    // Independent pre-USB verification: exact ±0 steps across the entire chained polyline.
    let payload_len = V2XX_CUT_BLOCK_LEN - 1;
    let mut concat = Vec::with_capacity(blocks.len() * payload_len);
    for block in &blocks {
        concat.extend_from_slice(verify_motion_block(block)?);
    }
    let decoded = decode_step_stream(&concat)?;
    let expected = [
        cur[0] - start_steps[0],
        cur[1] - start_steps[1],
        cur[2] - start_steps[2],
    ];
    if !decoded.ended_cleanly || decoded.delta_steps != expected {
        return Err(ProtocolError::ConstrainedMotionBoundViolation(format!(
            "vérification polyligne pré-USB échouée : attendu {expected:?}, décodé {:?}",
            decoded.delta_steps
        )));
    }

    let block_cum_steps = compute_cumulative_block_steps(start_steps, &blocks);
    let mut block_event_indices = Vec::with_capacity(blocks.len());
    let mut mark_idx = 0_usize;
    let last_ev = seg_byte_marks.last().map_or(0, |m| m.1);
    for blk_i in 0..blocks.len() {
        let byte_end = (blk_i + 1) * payload_len;
        while mark_idx + 1 < seg_byte_marks.len() && seg_byte_marks[mark_idx].0 <= byte_end {
            mark_idx += 1;
        }
        block_event_indices.push(seg_byte_marks.get(mark_idx).map_or(last_ev, |m| m.1));
    }

    Ok(EncodedPolylineStream {
        blocks,
        block_cum_steps,
        block_event_indices,
    })
}

#[allow(clippy::similar_names)]
fn find_nearest_segment_index(
    start_steps: [i32; 3],
    chain: &[PolylineSegment],
    paused_at: [i32; 3],
) -> usize {
    let mut best_idx = 0_usize;
    let mut best_d2 = f64::INFINITY;
    let mut seg_start = start_steps;
    for (idx, seg) in chain.iter().enumerate() {
        let ax = f64::from(seg_start[0]);
        let ay = f64::from(seg_start[1]);
        let az = f64::from(seg_start[2]);
        let bx = f64::from(seg.target_steps[0]);
        let by = f64::from(seg.target_steps[1]);
        let bz = f64::from(seg.target_steps[2]);
        let px = f64::from(paused_at[0]);
        let py = f64::from(paused_at[1]);
        let pz = f64::from(paused_at[2]);
        let abx = bx - ax;
        let aby = by - ay;
        let abz = bz - az;
        let len2 = abx * abx + aby * aby + abz * abz;
        let t = if len2 > 1e-6 {
            ((px - ax) * abx + (py - ay) * aby + (pz - az) * abz) / len2
        } else {
            0.0
        }
        .clamp(0.0, 1.0);
        let qx = ax + t * abx;
        let qy = ay + t * aby;
        let qz = az + t * abz;
        let d2 = (px - qx).powi(2) + (py - qy).powi(2) + (pz - qz).powi(2);
        if d2 < best_d2 {
            best_d2 = d2;
            best_idx = idx;
        }
        seg_start = seg.target_steps;
    }
    best_idx
}

#[allow(clippy::too_many_arguments)]
fn stream_blocks_interruptible(
    link: &mut Cp210xReadOnlyLink,
    start_steps: [i32; 3],
    blocks: &[Vec<u8>],
    cum_steps: &[[i32; 3]],
    block_event_indices: Option<&[usize]>,
    job_start: Instant,
    paused_total_s: f64,
    controls: &DryRunControls<'_>,
    telemetry: &Arc<Mutex<LiveV2xxTelemetry>>,
) -> Result<StreamOutcome, ProtocolError> {
    if blocks.is_empty() {
        return Ok(StreamOutcome::Finished);
    }

    let _ = prepare_stream_192(link)?;
    let total = blocks.len();
    let mut outcome = StreamOutcome::Finished;

    for (idx, block) in blocks.iter().enumerate() {
        if idx > 0 && controls.stop_flag.load(Ordering::SeqCst) {
            let end_blk = build_immediate_end_block()?;
            link.bulk_write(&end_blk)?;
            let ack_raw = link.bulk_read_exact(6, IO_TIMEOUT)?;
            let _ = V2xxMotionAck6::decode(&ack_raw)?;
            outcome = StreamOutcome::Aborted;
            break;
        }
        if idx > 0 && controls.pause_flag.load(Ordering::SeqCst) {
            let end_blk = build_immediate_end_block()?;
            link.bulk_write(&end_blk)?;
            let ack_raw = link.bulk_read_exact(6, IO_TIMEOUT)?;
            let _ = V2xxMotionAck6::decode(&ack_raw)?;
            outcome = StreamOutcome::Paused;
            break;
        }

        link.bulk_write(block)?;
        let ack_raw = link.bulk_read_exact(6, IO_TIMEOUT)?;
        let ack = V2xxMotionAck6::decode(&ack_raw)?;
        let in4 = (ack.inputs_low & input_bits::IN4_STOP) != 0;
        let queued = 8_usize.saturating_sub(usize::from(ack.free_slots));
        let est_done_blocks = (idx + 1).saturating_sub(queued);
        let live_steps = if est_done_blocks > 0 && !cum_steps.is_empty() {
            cum_steps[(est_done_blocks - 1).min(cum_steps.len() - 1)]
        } else {
            start_steps
        };
        let live_ev = block_event_indices.and_then(|evs| {
            if est_done_blocks > 0 && !evs.is_empty() {
                Some(evs[(est_done_blocks - 1).min(evs.len() - 1)])
            } else {
                None
            }
        });
        if let Ok(mut guard) = telemetry.lock() {
            guard.inputs_low = ack.inputs_low;
            guard.inputs_high = ack.inputs_high;
            guard.in4_stop = in4;
            guard.axis_steps = live_steps;
            guard.position_mm = steps_to_mm(live_steps);
            guard.position_provenance = PositionProvenance::QueueProjected;
            if let Some(ev_i) = live_ev {
                // ACK6 queue projection updates display preview ONLY — NEVER physical confirmation!
                guard.job_projected_events = guard.job_projected_events.max(ev_i);
            }
            guard.job_elapsed_active_s =
                (job_start.elapsed().as_secs_f64() - paused_total_s).max(0.0);
            guard.blocks_buffered_total = guard.blocks_buffered_total.saturating_add(1);
        }

        if in4 {
            controls.stop_flag.store(true, Ordering::SeqCst);
            if idx + 1 < total {
                let end_blk = build_immediate_end_block()?;
                let _ = link.bulk_write(&end_blk);
                let _ = link.bulk_read_exact(6, IO_TIMEOUT);
            }
            outcome = StreamOutcome::In4Fault;
            break;
        }

        // Keep 3-4 blocks queued (`free_slots >= 4`) so motion stays silky-smooth yet
        // Pause/Stop responds well within < 1 s.
        if idx + 1 < total && ack.free_slots <= 4 {
            let wait_ms = if ack.free_slots <= 2 { 35 } else { 15 };
            let mut waited = 0_u64;
            while waited < wait_ms
                && !controls.stop_flag.load(Ordering::SeqCst)
                && !controls.pause_flag.load(Ordering::SeqCst)
            {
                thread::sleep(Duration::from_millis(5));
                waited += 5;
            }
        }
    }

    let st_complete = await_completion_and_idle(link, telemetry)?;
    if st_complete.outputs_low != 0 {
        return Err(ProtocolError::PreFlightSafetyBlocked(format!(
            "alerte sécurité LEVEL 6 : OUT=0x{:02X} non nul pendant l'exécution",
            st_complete.outputs_low
        )));
    }
    if let Ok(mut guard) = telemetry.lock() {
        guard.blocks_confirmed_total = guard.blocks_confirmed_total.saturating_add(1);
    }
    Ok(outcome)
}

fn safe_retract_z(
    link: &mut Cp210xReadOnlyLink,
    safe_z_steps: i32,
    max_z_mm_s: f64,
    stop_flag: &Arc<AtomicBool>,
    telemetry: &Arc<Mutex<LiveV2xxTelemetry>>,
) -> Result<(), ProtocolError> {
    let cur_z = telemetry.lock().map_or(0, |g| g.axis_steps[2]);
    let dz = safe_z_steps - cur_z;
    if dz > 0 {
        let retract_speed =
            bounded_auxiliary_speed_mm_s(20.0, max_z_mm_s.min(MANUAL_MAX_SPEED_Z_MM_S));
        execute_move_segments(
            link,
            &[ManualMoveSegment {
                delta_steps: [0, 0, dz],
                cruise_speed_mm_s: retract_speed,
            }],
            stop_flag,
            telemetry,
        )?;
    }
    Ok(())
}

enum PauseWaitOutcome {
    Resumed,
    Aborted,
    In4Fault,
}

fn wait_while_paused(
    link: &mut Cp210xReadOnlyLink,
    job: &LiveDryRunJob,
    paused_steps: [i32; 3],
    pause_label: Option<&str>,
    controls: &DryRunControls<'_>,
    telemetry: &Arc<Mutex<LiveV2xxTelemetry>>,
) -> Result<PauseWaitOutcome, ProtocolError> {
    let run_id = job.run_id;
    // Retract Z cleanly to SafeZ just like SB3 (`05-pause-reprise-abandon.pcapng`).
    // Pass `controls.stop_flag` so pressing Stop during pause retract interrupts immediately (`AUD-006`).
    set_active_op(telemetry, Some("Pause — dégagement Z sécurité..."));
    safe_retract_z(
        link,
        job.safe_z_machine_steps,
        job.max_z_mm_s,
        controls.stop_flag,
        telemetry,
    )?;
    if telemetry.lock().is_ok_and(|g| g.in4_stop) {
        return Ok(PauseWaitOutcome::In4Fault);
    }
    if controls.stop_flag.load(Ordering::SeqCst) {
        return Ok(PauseWaitOutcome::Aborted);
    }

    controls.pause_flag.store(false, Ordering::SeqCst);
    controls.resume_flag.store(false, Ordering::SeqCst);
    let op_text = pause_label.map_or_else(
        || "En pause (LEVEL 6) — Reprendre ou Stop".to_owned(),
        ToOwned::to_owned,
    );
    if let Ok(mut guard) = telemetry.lock() {
        guard.moving = false;
        guard.job_phase = LiveJobPhase::Paused;
        guard.active_operation = Some(op_text);
    }
    emit_job_event(controls, LiveJobEvent::PauseConfirmed { run_id });

    // Idle poll 0xE0 at ~10 Hz until Resume or Stop.
    loop {
        if controls.stop_flag.load(Ordering::SeqCst) {
            return Ok(PauseWaitOutcome::Aborted);
        }
        if controls.resume_flag.load(Ordering::SeqCst) {
            controls.resume_flag.store(false, Ordering::SeqCst);
            break;
        }
        let st = exchange_st50(link, &V2xxControlCommand::PollStatus)?;
        if let Ok(mut guard) = telemetry.lock() {
            guard.inputs_low = st.inputs_low;
            guard.inputs_high = st.inputs_high;
            guard.outputs_low = st.outputs_low;
            guard.in4_stop = st.in4_stop_triggered();
            guard.axis_steps = st.axis_steps;
            guard.last_st50_axis_steps = st.axis_steps;
            guard.position_mm = steps_to_mm(st.axis_steps);
            guard.position_provenance = PositionProvenance::ControllerSt50;
            guard.poll_count = guard.poll_count.saturating_add(1);
        }
        if st.in4_stop_triggered() {
            controls.stop_flag.store(true, Ordering::SeqCst);
            return Ok(PauseWaitOutcome::In4Fault);
        }
        thread::sleep(Duration::from_millis(100));
    }

    // Re-enter cleanly at exact `paused_steps` (`XY` first at SafeZ, then `Z` down).
    if let Ok(mut guard) = telemetry.lock() {
        guard.moving = true;
        guard.job_phase = LiveJobPhase::Running;
        guard.active_operation = Some("Reprise — retour à la position de pause...".to_owned());
    }
    emit_job_event(controls, LiveJobEvent::Resumed { run_id });
    let cur = telemetry.lock().map_or(paused_steps, |g| g.axis_steps);
    let mut reentry = Vec::new();
    let dx = paused_steps[0] - cur[0];
    let dy = paused_steps[1] - cur[1];
    let xy_reentry_speed =
        bounded_auxiliary_speed_mm_s(25.0, job.max_xy_mm_s.min(MANUAL_MAX_SPEED_XY_MM_S));
    let z_reentry_speed =
        bounded_auxiliary_speed_mm_s(12.0, job.max_z_mm_s.min(MANUAL_MAX_SPEED_Z_MM_S));
    if dx != 0 || dy != 0 {
        reentry.push(ManualMoveSegment {
            delta_steps: [dx, dy, 0],
            cruise_speed_mm_s: xy_reentry_speed,
        });
    }
    let dz = paused_steps[2] - cur[2];
    if dz != 0 {
        reentry.push(ManualMoveSegment {
            delta_steps: [0, 0, dz],
            cruise_speed_mm_s: z_reentry_speed,
        });
    }
    if !reentry.is_empty() {
        execute_move_segments(link, &reentry, controls.stop_flag, telemetry)?;
    }
    if telemetry.lock().is_ok_and(|g| g.in4_stop) {
        Ok(PauseWaitOutcome::In4Fault)
    } else if controls.stop_flag.load(Ordering::SeqCst) {
        Ok(PauseWaitOutcome::Aborted)
    } else {
        Ok(PauseWaitOutcome::Resumed)
    }
}

#[allow(clippy::unnecessary_wraps)]
fn clean_abort_disarm(
    link: &mut Cp210xReadOnlyLink,
    job: &LiveDryRunJob,
    in4_fault: bool,
    controls: &DryRunControls<'_>,
    telemetry: &Arc<Mutex<LiveV2xxTelemetry>>,
) -> Result<(), ProtocolError> {
    let run_id = job.run_id;
    let outcome = run_abort_disarm_sequence(
        link,
        in4_fault,
        controls.abort_retract_stop_flag,
        |lnk, retract_stop| {
            set_active_op(telemetry, Some("Abandon — dégagement Z sécurité..."));
            safe_retract_z(
                lnk,
                job.safe_z_machine_steps,
                job.max_z_mm_s,
                retract_stop,
                telemetry,
            )
        },
        |lnk| {
            exchange_st50(
                lnk,
                &V2xxControlCommand::Raw6([0xC0, 0x00, 0x00, 0x00, 0x00, 0xFF]),
            )
            .map(|_| ())
        },
        |lnk| exchange_st50(lnk, &V2xxControlCommand::PollStatus),
    );

    if let Ok(mut guard) = telemetry.lock() {
        guard.moving = false;
        guard.active_operation = None;
        guard.job_phase = outcome.phase;
        if let Some(ref st) = outcome.final_status {
            guard.outputs_low = st.outputs_low;
            guard.inputs_low = st.inputs_low;
            guard.inputs_high = st.inputs_high;
            guard.in4_stop = st.in4_stop_triggered();
            guard.axis_steps = st.axis_steps;
            guard.last_st50_axis_steps = st.axis_steps;
            guard.position_mm = steps_to_mm(st.axis_steps);
            guard.position_provenance = PositionProvenance::ControllerSt50;
        }
        if let Some(ref detail) = outcome.error_detail {
            guard.last_error = Some(detail.clone());
        }
    }

    match outcome.phase {
        LiveJobPhase::Aborted => emit_job_event(
            controls,
            LiveJobEvent::Aborted {
                run_id,
                detail: None,
            },
        ),
        _ => emit_job_event(
            controls,
            LiveJobEvent::Faulted {
                run_id,
                detail: outcome.error_detail.unwrap_or_else(|| {
                    "abandon incomplet (erreur dégagement/désarmement)".to_owned()
                }),
            },
        ),
    }
    Ok(())
}

/// Executes a full compiled `.sbp` plan in `LEVEL 6` dry-run mode (`OUT == 0x00`).
#[allow(clippy::too_many_lines)]
pub(crate) fn execute_dry_run_job(
    link: &mut Cp210xReadOnlyLink,
    job: &LiveDryRunJob,
    controls: &DryRunControls<'_>,
    telemetry: &Arc<Mutex<LiveV2xxTelemetry>>,
) -> Result<(), ProtocolError> {
    // Do NOT clear `stop_flag` here (`AUD-005`): flags are reset atomically at admission
    // before enqueue, so a Stop issued between admission and worker pickup is never lost.
    if controls.stop_flag.load(Ordering::SeqCst) {
        if let Ok(mut guard) = telemetry.lock() {
            guard.moving = false;
            guard.active_operation = None;
            guard.job_run_id = Some(job.run_id);
            guard.job_phase = LiveJobPhase::Aborted;
        }
        emit_job_event(
            controls,
            LiveJobEvent::Aborted {
                run_id: job.run_id,
                detail: Some("annulé avant prise en charge worker".to_owned()),
            },
        );
        return Ok(());
    }

    let st_pre = exchange_st50(link, &V2xxControlCommand::PollStatus)?;
    if st_pre.outputs_low != 0 {
        return Err(ProtocolError::PreFlightSafetyBlocked(format!(
            "sorties non nulles avant démarrage LEVEL 6 : OUT=0x{:02X}",
            st_pre.outputs_low
        )));
    }
    if st_pre.in4_stop_triggered() {
        return Err(ProtocolError::PreFlightSafetyBlocked(
            "bouton Stop (IN4) actif — démarrage refusé".to_owned(),
        ));
    }

    let job_start = Instant::now();
    let mut paused_total_s = 0.0_f64;

    if let Ok(mut guard) = telemetry.lock() {
        guard.moving = true;
        guard.continuous_axis = None;
        guard.job_run_id = Some(job.run_id);
        guard.job_plan_sha256 = Some(job.plan_sha256.clone());
        guard.job_phase = LiveJobPhase::Running;
        guard.job_projected_events = 0;
        guard.job_confirmed_events = 0;
        guard.job_total_events = job.total_plan_events;
        guard.job_planned_duration_s = job.planned_duration_s;
        guard.job_elapsed_active_s = 0.0;
        guard.job_paused_s = 0.0;
        guard.inhibited_outputs_count = 0;
        guard.last_error = None;
        guard.active_operation = Some(format!("À vide (L6) : {}", job.source_file));
    }
    emit_job_event(controls, LiveJobEvent::Started { run_id: job.run_id });

    let mut step_idx = 0_usize;
    while step_idx < job.steps.len() {
        if controls.stop_flag.load(Ordering::SeqCst) {
            return clean_abort_disarm(link, job, false, controls, telemetry);
        }

        if controls.pause_flag.load(Ordering::SeqCst) {
            let cur = telemetry.lock().map_or([0, 0, 0], |g| g.axis_steps);
            let p0 = Instant::now();
            let pause_res = wait_while_paused(link, job, cur, None, controls, telemetry)?;
            paused_total_s += p0.elapsed().as_secs_f64();
            match pause_res {
                PauseWaitOutcome::Resumed => continue,
                PauseWaitOutcome::Aborted => {
                    return clean_abort_disarm(link, job, false, controls, telemetry);
                }
                PauseWaitOutcome::In4Fault => {
                    return clean_abort_disarm(link, job, true, controls, telemetry);
                }
            }
        }

        let override_pct = controls
            .feed_override_pct
            .load(Ordering::Relaxed)
            .clamp(25, 150);

        let step = &job.steps[step_idx];
        match step {
            LiveDryRunStep::InhibitedOutput {
                event_index, label, ..
            } => {
                let confirmed = *event_index + 1;
                if let Ok(mut guard) = telemetry.lock() {
                    guard.inhibited_outputs_count = guard.inhibited_outputs_count.saturating_add(1);
                    guard.job_confirmed_events = guard.job_confirmed_events.max(confirmed);
                    guard.job_projected_events = guard.job_projected_events.max(confirmed);
                    guard.active_operation = Some(format!("Inhibé (L6 OUT=0) : {label}"));
                }
                emit_job_event(
                    controls,
                    LiveJobEvent::EventConfirmed {
                        run_id: job.run_id,
                        completed_count: confirmed,
                    },
                );
                step_idx += 1;
            }
            LiveDryRunStep::Dwell {
                event_index,
                duration_s,
                ..
            } => {
                set_active_op(
                    telemetry,
                    Some(&format!("Pause programmée ({duration_s:.1} s)...")),
                );
                let end_at = Instant::now() + Duration::from_secs_f64(duration_s.max(0.0));
                while Instant::now() < end_at {
                    if controls.stop_flag.load(Ordering::SeqCst) {
                        return clean_abort_disarm(link, job, false, controls, telemetry);
                    }
                    if controls.pause_flag.load(Ordering::SeqCst) {
                        let cur = telemetry.lock().map_or([0, 0, 0], |g| g.axis_steps);
                        let p0 = Instant::now();
                        let pause_res =
                            wait_while_paused(link, job, cur, None, controls, telemetry)?;
                        paused_total_s += p0.elapsed().as_secs_f64();
                        match pause_res {
                            PauseWaitOutcome::Resumed => {}
                            PauseWaitOutcome::Aborted => {
                                return clean_abort_disarm(link, job, false, controls, telemetry);
                            }
                            PauseWaitOutcome::In4Fault => {
                                return clean_abort_disarm(link, job, true, controls, telemetry);
                            }
                        }
                    }
                    thread::sleep(Duration::from_millis(50));
                }
                let confirmed = *event_index + 1;
                if let Ok(mut guard) = telemetry.lock() {
                    guard.job_confirmed_events = guard.job_confirmed_events.max(confirmed);
                    guard.job_projected_events = guard.job_projected_events.max(confirmed);
                    guard.job_elapsed_active_s =
                        (job_start.elapsed().as_secs_f64() - paused_total_s).max(0.0);
                    guard.job_paused_s = paused_total_s;
                }
                emit_job_event(
                    controls,
                    LiveJobEvent::EventConfirmed {
                        run_id: job.run_id,
                        completed_count: confirmed,
                    },
                );
                step_idx += 1;
            }
            LiveDryRunStep::OperatorPause {
                event_index,
                source_line,
                message,
            } => {
                let cur = telemetry.lock().map_or([0, 0, 0], |g| g.axis_steps);
                let label = match message {
                    Some(msg) if !msg.trim().is_empty() => {
                        format!("Pause opérateur (l.{source_line}) : {msg}")
                    }
                    _ => format!("Pause opérateur (l.{source_line}) — Reprendre ou Stop"),
                };
                let p0 = Instant::now();
                let pause_res =
                    wait_while_paused(link, job, cur, Some(&label), controls, telemetry)?;
                paused_total_s += p0.elapsed().as_secs_f64();
                match pause_res {
                    PauseWaitOutcome::Resumed => {}
                    PauseWaitOutcome::Aborted => {
                        return clean_abort_disarm(link, job, false, controls, telemetry);
                    }
                    PauseWaitOutcome::In4Fault => {
                        return clean_abort_disarm(link, job, true, controls, telemetry);
                    }
                }
                let confirmed = *event_index + 1;
                if let Ok(mut guard) = telemetry.lock() {
                    guard.job_confirmed_events = guard.job_confirmed_events.max(confirmed);
                    guard.job_projected_events = guard.job_projected_events.max(confirmed);
                    guard.job_elapsed_active_s =
                        (job_start.elapsed().as_secs_f64() - paused_total_s).max(0.0);
                    guard.job_paused_s = paused_total_s;
                }
                emit_job_event(
                    controls,
                    LiveJobEvent::EventConfirmed {
                        run_id: job.run_id,
                        completed_count: confirmed,
                    },
                );
                step_idx += 1;
            }
            LiveDryRunStep::Linear {
                event_index,
                target_steps,
                feed_mm_s,
                is_rapid,
                ..
            } => {
                let cur = telemetry.lock().map_or([0, 0, 0], |g| g.axis_steps);
                if *is_rapid {
                    let delta = [
                        target_steps[0] - cur[0],
                        target_steps[1] - cur[1],
                        target_steps[2] - cur[2],
                    ];
                    if delta == [0, 0, 0] {
                        let confirmed = *event_index + 1;
                        if let Ok(mut guard) = telemetry.lock() {
                            guard.job_confirmed_events = guard.job_confirmed_events.max(confirmed);
                            guard.job_projected_events = guard.job_projected_events.max(confirmed);
                        }
                        emit_job_event(
                            controls,
                            LiveJobEvent::EventConfirmed {
                                run_id: job.run_id,
                                completed_count: confirmed,
                            },
                        );
                        step_idx += 1;
                        continue;
                    }
                    set_active_op(
                        telemetry,
                        Some(&format!(
                            "Rapide (ev {}/{})",
                            event_index + 1,
                            job.total_plan_events
                        )),
                    );
                    let blocks = encode_ramped_linear_steps(delta, *feed_mm_s)?;
                    let cum_steps = compute_cumulative_block_steps(cur, &blocks);
                    match stream_blocks_interruptible(
                        link,
                        cur,
                        &blocks,
                        &cum_steps,
                        None,
                        job_start,
                        paused_total_s,
                        controls,
                        telemetry,
                    )? {
                        StreamOutcome::Finished => {
                            let confirmed = *event_index + 1;
                            if let Ok(mut guard) = telemetry.lock() {
                                guard.job_confirmed_events =
                                    guard.job_confirmed_events.max(confirmed);
                                guard.job_projected_events =
                                    guard.job_projected_events.max(confirmed);
                                guard.job_elapsed_active_s =
                                    (job_start.elapsed().as_secs_f64() - paused_total_s).max(0.0);
                                guard.job_paused_s = paused_total_s;
                            }
                            emit_job_event(
                                controls,
                                LiveJobEvent::EventConfirmed {
                                    run_id: job.run_id,
                                    completed_count: confirmed,
                                },
                            );
                            step_idx += 1;
                        }
                        StreamOutcome::Paused => {
                            let paused_at = telemetry.lock().map_or(cur, |g| g.axis_steps);
                            let p0 = Instant::now();
                            let pause_res =
                                wait_while_paused(link, job, paused_at, None, controls, telemetry)?;
                            paused_total_s += p0.elapsed().as_secs_f64();
                            match pause_res {
                                PauseWaitOutcome::Resumed => {}
                                PauseWaitOutcome::Aborted => {
                                    return clean_abort_disarm(
                                        link, job, false, controls, telemetry,
                                    );
                                }
                                PauseWaitOutcome::In4Fault => {
                                    return clean_abort_disarm(
                                        link, job, true, controls, telemetry,
                                    );
                                }
                            }
                        }
                        StreamOutcome::Aborted => {
                            return clean_abort_disarm(link, job, false, controls, telemetry);
                        }
                        StreamOutcome::In4Fault => {
                            return clean_abort_disarm(link, job, true, controls, telemetry);
                        }
                    }
                } else {
                    // Look-ahead continuous chaining across smooth cutting linear segments
                    // (e.g. 60+ chord circles in VCarve/PartWorks `.sbp` files like `trophee.sbp`).
                    let mut chain = Vec::new();
                    let mut chain_end = step_idx;
                    let mut prev_pos = cur;
                    let mut prev_delta: Option<[i32; 3]> = None;

                    while chain_end < job.steps.len() {
                        let LiveDryRunStep::Linear {
                            event_index: ev_i,
                            target_steps: tgt,
                            feed_mm_s: spd,
                            is_rapid: false,
                            ..
                        } = &job.steps[chain_end]
                        else {
                            break;
                        };
                        let d = [
                            tgt[0] - prev_pos[0],
                            tgt[1] - prev_pos[1],
                            tgt[2] - prev_pos[2],
                        ];
                        if let Some(pd) = prev_delta {
                            if d != [0, 0, 0] && !segments_are_smoothly_chainable(pd, d) {
                                break;
                            }
                        }
                        if d != [0, 0, 0] {
                            prev_delta = Some(d);
                        }
                        let seg_is_z = d[0] == 0 && d[1] == 0 && d[2] != 0;
                        let axis_cap = if seg_is_z {
                            job.max_z_mm_s
                        } else {
                            job.max_xy_mm_s
                        };
                        chain.push(PolylineSegment {
                            event_index: *ev_i,
                            target_steps: *tgt,
                            feed_mm_s: effective_live_feed_mm_s(*spd, override_pct, axis_cap),
                        });
                        prev_pos = *tgt;
                        chain_end += 1;
                    }

                    if chain.is_empty() {
                        step_idx += 1;
                        continue;
                    }
                    let last_ev = chain.last().map_or(*event_index, |s| s.event_index);
                    let encoded = encode_continuous_polyline(cur, &chain)?;
                    if encoded.blocks.is_empty() {
                        let confirmed = last_ev + 1;
                        if let Ok(mut guard) = telemetry.lock() {
                            guard.job_confirmed_events = guard.job_confirmed_events.max(confirmed);
                            guard.job_projected_events = guard.job_projected_events.max(confirmed);
                        }
                        emit_job_event(
                            controls,
                            LiveJobEvent::EventConfirmed {
                                run_id: job.run_id,
                                completed_count: confirmed,
                            },
                        );
                        step_idx = chain_end;
                        continue;
                    }
                    set_active_op(
                        telemetry,
                        Some(&format!(
                            "{} (ev {}/{}, avance {}%)",
                            if chain.len() > 1 {
                                format!("Courbe continue ×{}", chain.len())
                            } else {
                                "Trajet".to_owned()
                            },
                            event_index + 1,
                            job.total_plan_events,
                            override_pct
                        )),
                    );
                    match stream_blocks_interruptible(
                        link,
                        cur,
                        &encoded.blocks,
                        &encoded.block_cum_steps,
                        Some(&encoded.block_event_indices),
                        job_start,
                        paused_total_s,
                        controls,
                        telemetry,
                    )? {
                        StreamOutcome::Finished => {
                            let confirmed = last_ev + 1;
                            if let Ok(mut guard) = telemetry.lock() {
                                guard.job_confirmed_events =
                                    guard.job_confirmed_events.max(confirmed);
                                guard.job_projected_events =
                                    guard.job_projected_events.max(confirmed);
                                guard.job_elapsed_active_s =
                                    (job_start.elapsed().as_secs_f64() - paused_total_s).max(0.0);
                                guard.job_paused_s = paused_total_s;
                            }
                            emit_job_event(
                                controls,
                                LiveJobEvent::EventConfirmed {
                                    run_id: job.run_id,
                                    completed_count: confirmed,
                                },
                            );
                            step_idx = chain_end;
                        }
                        StreamOutcome::Paused => {
                            let paused_at = telemetry.lock().map_or(cur, |g| g.axis_steps);
                            let resume_offset = find_nearest_segment_index(cur, &chain, paused_at);
                            let p0 = Instant::now();
                            let pause_res =
                                wait_while_paused(link, job, paused_at, None, controls, telemetry)?;
                            paused_total_s += p0.elapsed().as_secs_f64();
                            match pause_res {
                                PauseWaitOutcome::Resumed => {}
                                PauseWaitOutcome::Aborted => {
                                    return clean_abort_disarm(
                                        link, job, false, controls, telemetry,
                                    );
                                }
                                PauseWaitOutcome::In4Fault => {
                                    return clean_abort_disarm(
                                        link, job, true, controls, telemetry,
                                    );
                                }
                            }
                            step_idx += resume_offset;
                        }
                        StreamOutcome::Aborted => {
                            return clean_abort_disarm(link, job, false, controls, telemetry);
                        }
                        StreamOutcome::In4Fault => {
                            return clean_abort_disarm(link, job, true, controls, telemetry);
                        }
                    }
                }
            }
            LiveDryRunStep::Arc {
                event_index,
                target_machine_mm,
                center_offset_xy_mm,
                clockwise,
                feed_mm_s,
                ..
            } => {
                // Loop until the arc genuinely finishes, handling arbitrary repeated pauses,
                // aborts, or IN4 stops without ever discarding a secondary outcome (`AUD-006`).
                let initial_cur = telemetry.lock().map_or([0, 0, 0], |g| g.axis_steps);
                let orig_mm = steps_to_mm(initial_cur);
                let cx = orig_mm.x + center_offset_xy_mm.0;
                let cy = orig_mm.y + center_offset_xy_mm.1;
                let mut arc_start = initial_cur;
                let mut moved_steps_on_arc = 0_u32;

                loop {
                    let ov_now = controls
                        .feed_override_pct
                        .load(Ordering::Relaxed)
                        .clamp(25, 150);
                    let eff_speed = effective_live_feed_mm_s(*feed_mm_s, ov_now, job.max_xy_mm_s);
                    set_active_op(
                        telemetry,
                        Some(&format!(
                            "Arc CG (ev {}/{}, avance {}%)",
                            event_index + 1,
                            job.total_plan_events,
                            ov_now
                        )),
                    );
                    let blocks = encode_arc_remainder_after_pause(
                        arc_start,
                        *target_machine_mm,
                        (cx, cy),
                        *clockwise,
                        eff_speed,
                        moved_steps_on_arc,
                    )?;
                    let cum_steps = compute_cumulative_block_steps(arc_start, &blocks);
                    match stream_blocks_interruptible(
                        link,
                        arc_start,
                        &blocks,
                        &cum_steps,
                        None,
                        job_start,
                        paused_total_s,
                        controls,
                        telemetry,
                    )? {
                        StreamOutcome::Finished => {
                            let confirmed = *event_index + 1;
                            if let Ok(mut guard) = telemetry.lock() {
                                guard.job_confirmed_events =
                                    guard.job_confirmed_events.max(confirmed);
                                guard.job_projected_events =
                                    guard.job_projected_events.max(confirmed);
                                guard.job_elapsed_active_s =
                                    (job_start.elapsed().as_secs_f64() - paused_total_s).max(0.0);
                                guard.job_paused_s = paused_total_s;
                            }
                            emit_job_event(
                                controls,
                                LiveJobEvent::EventConfirmed {
                                    run_id: job.run_id,
                                    completed_count: confirmed,
                                },
                            );
                            step_idx += 1;
                            break;
                        }
                        StreamOutcome::Paused => {
                            let paused_at = telemetry.lock().map_or(arc_start, |g| g.axis_steps);
                            let p0 = Instant::now();
                            let pause_res =
                                wait_while_paused(link, job, paused_at, None, controls, telemetry)?;
                            paused_total_s += p0.elapsed().as_secs_f64();
                            match pause_res {
                                PauseWaitOutcome::Resumed => {}
                                PauseWaitOutcome::Aborted => {
                                    return clean_abort_disarm(
                                        link, job, false, controls, telemetry,
                                    );
                                }
                                PauseWaitOutcome::In4Fault => {
                                    return clean_abort_disarm(
                                        link, job, true, controls, telemetry,
                                    );
                                }
                            }
                            let delta_moved = paused_at[0].abs_diff(arc_start[0])
                                + paused_at[1].abs_diff(arc_start[1])
                                + paused_at[2].abs_diff(arc_start[2]);
                            moved_steps_on_arc =
                                moved_steps_on_arc.saturating_add(delta_moved.max(1));
                            arc_start = paused_at;
                        }
                        StreamOutcome::Aborted => {
                            return clean_abort_disarm(link, job, false, controls, telemetry);
                        }
                        StreamOutcome::In4Fault => {
                            return clean_abort_disarm(link, job, true, controls, telemetry);
                        }
                    }
                }
            }
        }
    }

    // Final idle confirmation (`0xE0`), strictly verifying `OUT == 0x00` and no IN4 stop (`AUD-006`).
    let st_end = exchange_st50(link, &V2xxControlCommand::PollStatus)?;
    if st_end.outputs_low != 0 {
        return Err(ProtocolError::PreFlightSafetyBlocked(format!(
            "alerte sécurité fin de job LEVEL 6 : OUT=0x{:02X} non nul",
            st_end.outputs_low
        )));
    }
    if st_end.in4_stop_triggered() {
        return clean_abort_disarm(link, job, true, controls, telemetry);
    }
    if let Ok(mut guard) = telemetry.lock() {
        guard.moving = false;
        guard.active_operation = None;
        guard.job_phase = LiveJobPhase::Completed;
        guard.job_confirmed_events = job.total_plan_events;
        guard.job_projected_events = job.total_plan_events;
        guard.job_elapsed_active_s = (job_start.elapsed().as_secs_f64() - paused_total_s).max(0.0);
        guard.job_paused_s = paused_total_s;
        guard.outputs_low = st_end.outputs_low;
        guard.axis_steps = st_end.axis_steps;
        guard.last_st50_axis_steps = st_end.axis_steps;
        guard.position_mm = steps_to_mm(st_end.axis_steps);
        guard.position_provenance = PositionProvenance::ControllerSt50;
    }
    emit_job_event(
        controls,
        LiveJobEvent::Completed {
            run_id: job.run_id,
            total_events: job.total_plan_events,
        },
    );
    Ok(())
}
