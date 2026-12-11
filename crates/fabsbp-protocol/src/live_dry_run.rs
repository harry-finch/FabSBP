//! `LEVEL 6 — AUTOMATED NON-CUTTING JOB` (`M13` / `M14`) and `LEVEL 7 — SPINDLE & OUTPUTS` (`M15`) `.sbp` executor.
//!
//! Safety guarantees enforced by construction:
//! - Requires `HardwareAuthorityLevel::Level6AutomatedNonCuttingJob` (or `Level7SpindleOutputControl` when
//!   `allow_spindle_outputs == true`) via `ensure_authority`.
//! - In `LEVEL 6` (`allow_spindle_outputs == false`), it is structurally **impossible** to activate
//!   any digital output (`allowed_outputs_mask == 0x00`, `OUT == 0x00` verified before starting,
//!   before every motion stream, during pauses, and after completion). On nominal completion, zero
//!   `0xF0` write is emitted; on Abort / Stop / Fault / Disconnect, a defensive `0xF0 00 00`
//!   (all-OFF) disarm frame is sent and verified against `ST50[49] == 0x00`.
//! - Any spindle (`C6`/`TR`) or output (`SO`) step in the compiled plan is explicitly recorded
//!   as inhibited (`inhibited_outputs_count`) in `LEVEL 6` and never activates an output.
//! - Supports live lock-free `Feed override` (`25..=150 %`, cutting segments only, rapids
//!   unchanged), clean `Pause` (`0x78` + `SafeZ` retract) / `Resume` (exact `±0 pas`), and
//!   clean `Stop / Abort` (`0xF0 00 00` + `0x78` + `SafeZ` + `0xC0` session disarm).

use crate::live_manual::{
    await_completion_and_idle, encode_ramped_linear_steps, exchange_st50, execute_move_segments,
    execute_move_segments_with_outputs, pack_stream_192, prepare_stream_192,
    push_interpolated_segment_steps, set_active_op, LiveV2xxTelemetry, ManualMoveSegment,
    OutputsDisarmState, PositionProvenance, MANUAL_MAX_SPEED_XY_MM_S, MANUAL_MAX_SPEED_Z_MM_S,
    MANUAL_START_SPEED_MM_S, V2XX_MIN_ENCODABLE_SPEED_MM_S,
};
use crate::live_readonly::{V2xxByteLink, IO_TIMEOUT};
use crate::live_spindle::SpindleRpmPort;
use crate::motion_planner::{
    encode_cut_segments, plan_motion_steps, uses_historical_encoder, AxisDynamics, ContourConfig,
};
use crate::stepgen::{
    mm_to_steps, steps_to_mm, STEPS_PER_MM_XY, STEPS_PER_MM_Z, V2XX_CUT_BLOCK_LEN,
};
use crate::v2xx::{
    decode_step_stream, frame_motion_block, input_bits, output_bits, verify_motion_block,
    V2xxControlCommand, V2xxMotionAck6,
};
use crate::ProtocolError;
use fabsbp_core::{HardwareAuthorityLevel, Point3Mm};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::f64::consts::TAU;
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// Qualified low-byte digital output mask allowed during `LEVEL 7` (`M15`) spindle execution:
/// strictly `OUT1` (HSD spindle) + `OUT4` (auxiliary interlock), confirmed in M2 captures `06`/`08`.
pub const LEVEL7_SPINDLE_OUTPUT_MASK: u8 = output_bits::OUT1_SPINDLE | output_bits::OUT4_AUX;

/// Durable lifecycle & physical-confirmation event pushed directly by the V2xx worker thread
/// to the daemon's journal writer (`INT-AUDIT-02.1`, strictly decoupled from UI polling).
///
/// `EventConfirmed` is ONLY emitted after `ST50` idle confirmation or a completed non-motion
/// step boundary — NEVER from `ACK6` ring-buffer projection.
#[derive(Debug, Clone, PartialEq)]
pub enum LiveJobEvent {
    Started {
        run_id: u64,
    },
    EventConfirmed {
        run_id: u64,
        completed_count: usize,
    },
    /// Completed one preparatory recovery re-entry stage (`SafeZ`, `XY`, `Z`) WITHOUT advancing
    /// the `.sbp` event cursor (`AUD-005`).
    RecoveryReentryStepCompleted {
        run_id: u64,
        stage: String,
    },
    PauseConfirmed {
        run_id: u64,
    },
    ManualJogDuringPause {
        run_id: u64,
        delta_mm: Point3Mm,
    },
    ReentryPrepared {
        run_id: u64,
    },
    Resumed {
        run_id: u64,
    },
    Completed {
        run_id: u64,
        total_events: usize,
    },
    Aborted {
        run_id: u64,
        detail: Option<String>,
    },
    ControllerLost {
        run_id: u64,
        detail: String,
    },
    Faulted {
        run_id: u64,
        detail: String,
    },
}

/// Operator action queued while a `LEVEL 6` dry-run job is in confirmed pause (`M14`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PauseAction {
    /// Bounded finite jog requested during confirmed pause (locks direct resume until re-entry).
    ManualJog {
        delta_steps: [i32; 3],
        cruise_speed_mm_s: f64,
    },
    /// Controlled re-entry preparation (`SafeZ` -> exact paused `XY`, `ST50` verified).
    PrepareReentry,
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

impl LiveJobPhase {
    #[cfg(test)]
    pub(crate) fn request_resume(self, signal: &AtomicBool) -> Result<(), ProtocolError> {
        self.request_resume_checked(false, true, signal)
    }

    pub(crate) fn request_resume_checked(
        self,
        manual_jog_occurred: bool,
        reentry_verified: bool,
        signal: &AtomicBool,
    ) -> Result<(), ProtocolError> {
        if self != Self::Paused {
            return Err(ProtocolError::PreFlightSafetyBlocked(
                "reprise refusée : pause non confirmée".into(),
            ));
        }
        if manual_jog_occurred && !reentry_verified {
            return Err(ProtocolError::PreFlightSafetyBlocked(
                "reprise directe refusée : outil déplacé pendant la pause — exécutez « Préparer la ré-entrée (SafeZ → XY) » avant de reprendre"
                    .into(),
            ));
        }
        signal.store(true, Ordering::SeqCst);
        Ok(())
    }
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
    /// `LEVEL 7` (`M15`) Modbus RTU spindle RPM setpoint write + mandatory `0x0023` readback.
    SpindleSetSpeed {
        event_index: usize,
        source_line: usize,
        rpm: u16,
    },
    /// `LEVEL 7` (`M15`) spindle start (`OUT1` + `OUT4` verified in `ST50[49]`) + warmup dwell.
    SpindleStart {
        event_index: usize,
        source_line: usize,
    },
    /// `LEVEL 7` (`M15`) spindle stop (`OUT1`/`OUT4` cleared to `0x00` and verified in `ST50[49]`).
    SpindleStop {
        event_index: usize,
        source_line: usize,
    },
    /// Preparatory guided-recovery re-entry move (`SafeZ`, `XY`, or `Z`) that NEVER advances
    /// the `.sbp` event confirmation cursor (`AUD-005`).
    ReentryMove {
        stage: String,
        target_steps: [i32; 3],
        feed_mm_s: f64,
    },
}

/// Complete `LEVEL 6` (or `LEVEL 7` when `allow_spindle_outputs == true`) job payload dispatched to the live V2xx worker thread.
#[derive(Debug, Clone, PartialEq)]
pub struct LiveDryRunJob {
    pub run_id: u64,
    pub source_file: String,
    pub plan_sha256: String,
    pub total_plan_events: usize,
    /// Number of `.sbp` events already physically confirmed prior to this run (`0` for fresh runs;
    /// `recovery.resume_from_event_index` for guided recovery runs, `AUD-005`).
    pub initial_confirmed_events: usize,
    pub planned_duration_s: f64,
    pub safe_z_machine_steps: i32,
    /// Effective profile XY velocity ceiling (`mm/s`), strictly enforced AFTER feed override (`AUD-108`).
    pub max_xy_mm_s: f64,
    /// Effective profile Z velocity ceiling (`mm/s`), strictly enforced AFTER feed override & on `SafeZ` retract (`AUD-108`).
    pub max_z_mm_s: f64,
    /// Active contour mode & tolerances shared with preview and journal (`R-034`).
    pub contour_config: ContourConfig,
    /// Active per-axis velocity/acceleration dynamics resolved from machine profile (`R-035`).
    pub axis_dynamics: AxisDynamics,
    /// Explicitly `false` in `LEVEL 6` (`OUT == 0x00` enforced); `true` ONLY when `LEVEL 7` (`M15`) is explicitly unlocked.
    pub allow_spindle_outputs: bool,
    /// Qualified output bitmask permitted during motion (`0x00` in `LEVEL 6`; `OUT1|OUT4` in `LEVEL 7`, `AUD-001`).
    pub allowed_outputs_mask: u8,
    /// Spindle spin-up dwell in seconds after `OUT1` activation (`M15`).
    pub spindle_warmup_s: u8,
    /// Minimum safe spindle RPM from active `MachineProfile`.
    pub min_spindle_rpm: u16,
    /// Maximum safe spindle RPM from active `MachineProfile`.
    pub max_spindle_rpm: u16,
    pub steps: Vec<LiveDryRunStep>,
}

impl LiveDryRunJob {
    /// Returns the strictly enforced output bitmask allowed during motion streams (`AUD-001`).
    ///
    /// Structurally guarantees `0x00` for any `LEVEL 6` dry-run job, and caps `LEVEL 7` strictly
    /// to qualified `LEVEL7_SPINDLE_OUTPUT_MASK`.
    #[must_use]
    pub const fn effective_allowed_outputs_mask(&self) -> u8 {
        if self.allow_spindle_outputs {
            self.allowed_outputs_mask & LEVEL7_SPINDLE_OUTPUT_MASK
        } else {
            0
        }
    }
}

/// Returns `true` when `job` requires the unified contour/dynamics motion planner (`R-034`, `R-035`)
/// instead of the historical legacy encoder.
#[must_use]
pub fn live_job_uses_unified_planner(job: &LiveDryRunJob) -> bool {
    !uses_historical_encoder(&job.axis_dynamics, &job.contour_config)
}

pub(crate) fn cutting_run_len(steps: &[LiveDryRunStep]) -> usize {
    steps
        .iter()
        .take_while(|step| {
            matches!(
                step,
                LiveDryRunStep::Linear {
                    is_rapid: false,
                    ..
                } | LiveDryRunStep::Arc { .. }
            )
        })
        .count()
}

/// Returns separate streams at the same rapid, pause and inhibited-output barriers as the worker.
pub fn encode_live_dry_run_job_offline(
    start_steps: [i32; 3],
    job: &LiveDryRunJob,
    override_pct: u16,
) -> Result<Vec<OfflineEncodedChunk>, ProtocolError> {
    if !live_job_uses_unified_planner(job) {
        return encode_dry_run_steps_offline(
            start_steps,
            &job.steps,
            override_pct,
            job.max_xy_mm_s.min(job.axis_dynamics.max_speed_mm_s[0]),
            job.max_z_mm_s.min(job.axis_dynamics.max_speed_mm_s[2]),
        );
    }
    let mut chunks = Vec::new();
    let mut cur = start_steps;
    let mut rest = job.steps.as_slice();
    while !rest.is_empty() {
        let n = cutting_run_len(rest);
        if n == 0 {
            let next = encode_dry_run_steps_offline(
                cur,
                &rest[..1],
                override_pct,
                job.max_xy_mm_s,
                job.max_z_mm_s,
            )?;
            if let Some(chunk) = next.last() {
                cur = chunk.end_steps;
            }
            chunks.extend(next);
        } else {
            let plan = plan_motion_steps(
                steps_to_mm(cur),
                &rest[..n],
                override_pct,
                &job.axis_dynamics,
                &job.contour_config,
            );
            let encoded = encode_cut_segments(cur, &plan.segments, &job.axis_dynamics, false)?;
            if !encoded.blocks.is_empty() {
                let end_steps =
                    mm_to_steps(plan.segments.last().expect("nonempty encoded cut").end_mm);
                let block_event_indices = encoded.block_events(&plan.segments);
                chunks.push(OfflineEncodedChunk {
                    event_indices: plan.segments.iter().map(|s| s.event_index).collect(),
                    source_lines: plan.segments.iter().map(|s| s.source_line).collect(),
                    start_steps: cur,
                    end_steps,
                    blocks: encoded.blocks,
                    block_event_indices,
                });
                cur = end_steps;
            }
        }
        rest = &rest[n.max(1)..];
    }
    Ok(chunks)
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
    let end_steps = mm_to_steps(end_machine_mm);
    let ramps = arc_ramps(
        start_steps,
        end_machine_mm,
        center_offset_xy_mm,
        clockwise,
        feed_mm_s,
        arc_chord_tol_mm,
        boundary_speeds_mm_s,
    );
    if ramps.is_empty() {
        return Ok(Vec::new());
    }
    let mut raw_stream = vec![0x74, 0x00];
    let mut has_header = false;
    let mut last_dir = 0;
    let mut last_reload = 0;
    for ramp in ramps {
        push_interpolated_segment_steps(
            &mut raw_stream,
            ramp.delta,
            ramp.entry,
            ramp.cruise,
            ramp.exit,
            ramp.accel,
            &mut has_header,
            &mut last_dir,
            &mut last_reload,
        );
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

#[derive(Clone, Copy)]
pub(crate) struct MotionRamp {
    pub delta: [i32; 3],
    pub entry: f64,
    pub cruise: f64,
    pub exit: f64,
    pub accel: f64,
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
pub(crate) fn arc_ramps(
    start_steps: [i32; 3],
    end_machine_mm: Point3Mm,
    center_offset_xy_mm: (f64, f64),
    clockwise: bool,
    feed_mm_s: f64,
    arc_chord_tol_mm: Option<f64>,
    boundary_speeds_mm_s: Option<(f64, f64)>,
) -> Vec<MotionRamp> {
    let start_mm = steps_to_mm(start_steps);
    let end_steps = mm_to_steps(end_machine_mm);

    let cx = start_mm.x + center_offset_xy_mm.0;
    let cy = start_mm.y + center_offset_xy_mm.1;
    let radius = center_offset_xy_mm.0.hypot(center_offset_xy_mm.1);
    if radius < 1e-4 {
        if start_steps == end_steps {
            return Vec::new();
        }
        let delta = std::array::from_fn(|axis| end_steps[axis] - start_steps[axis]);
        return vec![crate::live_manual::linear_ramp(delta, feed_mm_s)];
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

    let speed_at = |distance: f64| {
        let from_start = v_start_in
            .mul_add(v_start_in, 2.0 * CHAIN_ACCEL_MM_S2 * distance)
            .sqrt();
        let to_end = v_end_out
            .mul_add(
                v_end_out,
                2.0 * CHAIN_ACCEL_MM_S2 * (arc_len - distance).max(0.0),
            )
            .sqrt();
        speed.min(from_start).min(to_end)
    };
    let mut ramps = Vec::with_capacity(segments);
    let mut cur_steps = start_steps;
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
        ramps.push(MotionRamp {
            delta,
            entry: speed_at(s_traveled),
            cruise: speed,
            exit: speed_at(s_next),
            accel: CHAIN_ACCEL_MM_S2,
        });
        s_traveled = s_next;
        cur_steps = next_steps;
    }

    ramps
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
                let chain = historical_chain(
                    cur,
                    &steps[step_idx..],
                    override_pct,
                    max_xy_mm_s,
                    max_z_mm_s,
                );
                let chain_end = step_idx + chain.len();
                let prev_pos = chain.last().expect("cutting linear step").target_steps;
                let encoded = encode_continuous_polyline(cur, &chain)?;
                if !encoded.blocks.is_empty() {
                    chunks.push(OfflineEncodedChunk {
                        event_indices: chain.iter().map(|s| s.event_index).collect(),
                        source_lines: steps[step_idx..chain_end]
                            .iter()
                            .filter_map(|s| match s {
                                LiveDryRunStep::Linear { source_line, .. } => Some(*source_line),
                                _ => None,
                            })
                            .collect(),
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
            LiveDryRunStep::ReentryMove {
                target_steps,
                feed_mm_s,
                ..
            } => {
                let delta = [
                    target_steps[0] - cur[0],
                    target_steps[1] - cur[1],
                    target_steps[2] - cur[2],
                ];
                if delta != [0, 0, 0] {
                    let blocks = encode_ramped_linear_steps(delta, *feed_mm_s)?;
                    let blk_evs = vec![0; blocks.len()];
                    chunks.push(OfflineEncodedChunk {
                        event_indices: Vec::new(),
                        source_lines: Vec::new(),
                        start_steps: cur,
                        end_steps: *target_steps,
                        blocks,
                        block_event_indices: blk_evs,
                    });
                }
                cur = *target_steps;
                step_idx += 1;
            }
            LiveDryRunStep::Dwell { .. }
            | LiveDryRunStep::OperatorPause { .. }
            | LiveDryRunStep::InhibitedOutput { .. }
            | LiveDryRunStep::SpindleSetSpeed { .. }
            | LiveDryRunStep::SpindleStart { .. }
            | LiveDryRunStep::SpindleStop { .. } => {
                step_idx += 1;
            }
        }
    }

    Ok(chunks)
}

/// Shared runtime controls for a `LEVEL 6` / `LEVEL 7` automated `.sbp` job.
pub struct DryRunControls<'a> {
    pub stop_flag: &'a Arc<AtomicBool>,
    pub abort_retract_stop_flag: &'a Arc<AtomicBool>,
    pub spindle_outputs_allowed: &'a Arc<AtomicBool>,
    pub pause_flag: &'a Arc<AtomicBool>,
    pub resume_flag: &'a Arc<AtomicBool>,
    pub feed_override_pct: &'a Arc<AtomicU16>,
    pub pause_actions: &'a Arc<Mutex<VecDeque<PauseAction>>>,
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
    Paused {
        consumed_bytes: usize,
        expected: [i32; 3],
    },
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

pub(crate) fn historical_chain(
    mut pos: [i32; 3],
    steps: &[LiveDryRunStep],
    override_pct: u16,
    max_xy: f64,
    max_z: f64,
) -> Vec<PolylineSegment> {
    let mut chain = Vec::new();
    let mut previous = None;
    for step in steps {
        let LiveDryRunStep::Linear {
            event_index,
            target_steps,
            feed_mm_s,
            is_rapid: false,
            ..
        } = *step
        else {
            break;
        };
        let delta = std::array::from_fn(|axis| target_steps[axis] - pos[axis]);
        if delta != [0; 3] {
            if previous.is_some_and(|prev| !segments_are_smoothly_chainable(prev, delta)) {
                break;
            }
            previous = Some(delta);
        }
        let cap = if delta[0] == 0 && delta[1] == 0 && delta[2] != 0 {
            max_z
        } else {
            max_xy
        };
        chain.push(PolylineSegment {
            event_index,
            target_steps,
            feed_mm_s: effective_live_feed_mm_s(feed_mm_s, override_pct, cap),
        });
        pos = target_steps;
    }
    chain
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
    let ramps = polyline_ramps(start_steps, segments);
    if ramps.is_empty() {
        return Ok(EncodedPolylineStream {
            blocks: Vec::new(),
            block_cum_steps: Vec::new(),
            block_event_indices: Vec::new(),
        });
    }
    let cur = segments
        .last()
        .expect("nonempty encoded polyline")
        .target_steps;
    let total_steps_est: usize = ramps
        .iter()
        .map(|(_, g)| {
            g.delta[0]
                .unsigned_abs()
                .max(g.delta[1].unsigned_abs())
                .max(g.delta[2].unsigned_abs()) as usize
        })
        .sum();
    let mut raw_stream = Vec::with_capacity(total_steps_est + ramps.len() * 16 + 64);
    raw_stream.extend_from_slice(&[0x74, 0x00]);

    let mut has_header = false;
    let mut last_dir = 0_u8;
    let mut last_reload = 0_u16;
    let mut seg_byte_marks: Vec<(usize, usize)> = Vec::with_capacity(ramps.len());

    for (ev, ramp) in &ramps {
        push_interpolated_segment_steps(
            &mut raw_stream,
            ramp.delta,
            ramp.entry,
            ramp.cruise,
            ramp.exit,
            ramp.accel,
            &mut has_header,
            &mut last_dir,
            &mut last_reload,
        );
        seg_byte_marks.push((raw_stream.len(), *ev));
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

pub(crate) fn polyline_ramps(
    start_steps: [i32; 3],
    segments: &[PolylineSegment],
) -> Vec<(usize, MotionRamp)> {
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
        return Vec::new();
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

    geoms
        .into_iter()
        .enumerate()
        .map(|(i, g)| {
            (
                g.event_index,
                MotionRamp {
                    delta: g.delta,
                    entry: v_junc[i],
                    cruise: g.v_max,
                    exit: v_junc[i + 1],
                    accel: CHAIN_ACCEL_MM_S2,
                },
            )
        })
        .collect()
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

fn check_contour_position(
    telemetry: &Mutex<LiveV2xxTelemetry>,
    expected: [i32; 3],
    allowed_outputs_mask: u8,
    required_outputs_mask: u8,
) -> Result<(), ProtocolError> {
    if telemetry.lock().is_ok_and(|tel| {
        tel.position_provenance == PositionProvenance::ControllerSt50
            && tel.axis_steps == expected
            && !tel.in4_stop
            && (tel.outputs_low & !allowed_outputs_mask) == 0
            && (tel.outputs_low & required_outputs_mask) == required_outputs_mask
    }) {
        return Ok(());
    }
    Err(ProtocolError::PreFlightSafetyBlocked(format!(
        "reprise du contour refusée : position ST50 attendue {expected:?} ou sorties broche non confirmées"
    )))
}

// A timer, direction header or interpolated step may straddle a 191-byte payload.
// Track only the bytes needed to finish it, so Pause and Stop cost at most one packet.
fn trailing_opcode_bytes(payload: &[u8], mut offset: usize) -> usize {
    while offset < payload.len() {
        let op = payload[offset];
        offset += match op {
            0x40 => 8,
            0x74 | 0x60..=0x6f => 2,
            0x01..=0x3f if op & 1 != 0 => 2,
            0x78 => return 0,
            _ => 1,
        };
    }
    offset - payload.len()
}

fn interrupt_end_block(next_block: &[u8], continuation: usize) -> Result<Vec<u8>, ProtocolError> {
    let mut tail = verify_motion_block(next_block)?[..continuation].to_vec();
    tail.push(0x78);
    frame_motion_block(&tail, V2XX_CUT_BLOCK_LEN)
}

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
fn stream_blocks_interruptible<L: V2xxByteLink>(
    link: &mut L,
    start_steps: [i32; 3],
    blocks: &[Vec<u8>],
    cum_steps: &[[i32; 3]],
    block_event_indices: Option<&[usize]>,
    allowed_outputs_mask: u8,
    required_outputs_mask: u8,
    job_start: Instant,
    paused_total_s: f64,
    controls: &DryRunControls<'_>,
    telemetry: &Arc<Mutex<LiveV2xxTelemetry>>,
) -> Result<StreamOutcome, ProtocolError> {
    if blocks.is_empty() {
        return Ok(StreamOutcome::Finished);
    }

    let _ = prepare_stream_192(link, allowed_outputs_mask, required_outputs_mask)?;
    let total = blocks.len();
    let mut outcome = StreamOutcome::Finished;
    let mut continuation = 0;

    for (idx, block) in blocks.iter().enumerate() {
        let l7_revoked =
            allowed_outputs_mask != 0 && !controls.spindle_outputs_allowed.load(Ordering::SeqCst);
        let stop = controls.stop_flag.load(Ordering::SeqCst) || l7_revoked;
        if idx > 0 && (stop || controls.pause_flag.load(Ordering::SeqCst)) {
            let end_blk = interrupt_end_block(block, continuation)?;
            let expected = cum_steps[idx - 1];
            let consumed_bytes = idx * (V2XX_CUT_BLOCK_LEN - 1) + continuation;
            link.bulk_write(&end_blk)?;
            let ack_raw = link.bulk_read_exact(6, IO_TIMEOUT)?;
            let ack = V2xxMotionAck6::decode(&ack_raw)?;
            outcome = if ack.inputs_low & input_bits::IN4_STOP != 0 {
                StreamOutcome::In4Fault
            } else if stop {
                StreamOutcome::Aborted
            } else {
                StreamOutcome::Paused {
                    consumed_bytes,
                    expected,
                }
            };
            break;
        }

        continuation = trailing_opcode_bytes(verify_motion_block(block)?, continuation);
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
            guard.record_ack6_buffer(ack.free_slots);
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
                let end_blk = interrupt_end_block(&blocks[idx + 1], continuation)?;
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
    if (st_complete.outputs_low & !allowed_outputs_mask) != 0 {
        return Err(ProtocolError::PreFlightSafetyBlocked(format!(
            "alerte sécurité sorties non autorisées pendant l'exécution : OUT=0x{:02X} (masque autorisé 0x{allowed_outputs_mask:02X})",
            st_complete.outputs_low
        )));
    }
    if st_complete.in4_stop_triggered() || telemetry.lock().is_ok_and(|tel| tel.in4_stop) {
        controls.stop_flag.store(true, Ordering::SeqCst);
        return Ok(StreamOutcome::In4Fault);
    }
    if matches!(outcome, StreamOutcome::Finished)
        && (st_complete.outputs_low & required_outputs_mask) != required_outputs_mask
    {
        return Err(ProtocolError::PreFlightSafetyBlocked(format!(
            "perte des sorties broche pendant l'exécution : attendu 0x{required_outputs_mask:02X}, ST50[49]=0x{:02X}",
            st_complete.outputs_low
        )));
    }
    if let Ok(mut guard) = telemetry.lock() {
        guard.blocks_confirmed_total = guard.blocks_confirmed_total.saturating_add(1);
    }
    Ok(outcome)
}

fn safe_retract_z<L: V2xxByteLink>(
    link: &mut L,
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

fn set_spindle_outputs_checked<L: V2xxByteLink>(
    link: &mut L,
    low: u8,
    telemetry: &Arc<Mutex<LiveV2xxTelemetry>>,
) -> Result<(), ProtocolError> {
    if let Ok(mut guard) = telemetry.lock() {
        // Before any non-zero `0xF0`, mark state uncertain until a fresh `ST50` confirms (`Point 1`).
        guard.outputs_disarm_state = if low == 0 {
            OutputsDisarmState::Disarming
        } else {
            OutputsDisarmState::UnconfirmedUnknown
        };
    }
    let st = match exchange_st50(link, &V2xxControlCommand::SetOutputs { low, high: 0 }) {
        Ok(st) => st,
        Err(err) => {
            if let Ok(mut guard) = telemetry.lock() {
                guard.outputs_disarm_state = OutputsDisarmState::UnconfirmedUnknown;
            }
            return Err(err);
        }
    };
    if let Ok(mut guard) = telemetry.lock() {
        guard.apply_st50(&st);
        if low == 0 && st.outputs_low != 0 {
            guard.outputs_disarm_state = OutputsDisarmState::UnconfirmedUnknown;
        }
    }
    if st.outputs_low != low {
        return Err(ProtocolError::PreFlightSafetyBlocked(format!(
            "miroir sorties ST50[49] incohérent : commandé 0x{low:02X}, relu 0x{:02X}",
            st.outputs_low
        )));
    }
    Ok(())
}

enum SpindleWarmupOutcome {
    Ready,
    Paused,
    Stopped,
}

#[allow(clippy::too_many_lines)]
fn start_spindle_and_warmup<L: V2xxByteLink, S: SpindleRpmPort>(
    link: &mut L,
    spindle: &mut S,
    job: &LiveDryRunJob,
    controls: &DryRunControls<'_>,
    telemetry: &Arc<Mutex<LiveV2xxTelemetry>>,
) -> Result<SpindleWarmupOutcome, ProtocolError> {
    let mask = job.effective_allowed_outputs_mask();
    if !job.allow_spindle_outputs || mask == 0 {
        return Err(ProtocolError::AuthorityDenied {
            active: HardwareAuthorityLevel::Level6AutomatedNonCuttingJob,
            required: HardwareAuthorityLevel::Level7SpindleOutputControl,
        });
    }
    if !controls.spindle_outputs_allowed.load(Ordering::SeqCst) {
        return Err(ProtocolError::PreFlightSafetyBlocked(
            "LEVEL 7 reverrouillé — démarrage broche refusé".to_owned(),
        ));
    }
    if controls.stop_flag.load(Ordering::SeqCst) {
        return Ok(SpindleWarmupOutcome::Stopped);
    }
    if controls.pause_flag.load(Ordering::SeqCst) {
        return Ok(SpindleWarmupOutcome::Paused);
    }
    let confirmed_rpm = spindle.read_and_verify_rpm(
        HardwareAuthorityLevel::Level7SpindleOutputControl,
        job.min_spindle_rpm,
        job.max_spindle_rpm,
    )?;
    // CRITICAL (`Action 1` / `Action 6`): re-check Stop, Pause, L7 gate, and hardware IN4
    // AFTER `COM7` returns and BEFORE emitting ANY `0xF0` ON frame!
    if controls.stop_flag.load(Ordering::SeqCst) {
        return Ok(SpindleWarmupOutcome::Stopped);
    }
    if controls.pause_flag.load(Ordering::SeqCst) {
        return Ok(SpindleWarmupOutcome::Paused);
    }
    if !controls.spindle_outputs_allowed.load(Ordering::SeqCst) {
        return Err(ProtocolError::PreFlightSafetyBlocked(
            "LEVEL 7 reverrouillé pendant la lecture COM7 — démarrage broche annulé".to_owned(),
        ));
    }
    let st_pre_on = exchange_st50(link, &V2xxControlCommand::PollStatus)?;
    if let Ok(mut guard) = telemetry.lock() {
        guard.apply_st50(&st_pre_on);
        guard.spindle_rpm_confirmed = Some(confirmed_rpm);
        guard.spindle_rpm_observed_epoch_ms = Some(crate::live_manual::now_epoch_ms());
    }
    if st_pre_on.in4_stop_triggered() {
        controls.stop_flag.store(true, Ordering::SeqCst);
        return Ok(SpindleWarmupOutcome::Stopped);
    }
    if controls.stop_flag.load(Ordering::SeqCst) {
        return Ok(SpindleWarmupOutcome::Stopped);
    }
    if controls.pause_flag.load(Ordering::SeqCst) {
        return Ok(SpindleWarmupOutcome::Paused);
    }
    // CRITICAL (`Point 3`): re-verify L7 permission AFTER the final `ST50` poll and RIGHT BEFORE `0xF0` ON!
    if !controls.spindle_outputs_allowed.load(Ordering::SeqCst) {
        return Err(ProtocolError::PreFlightSafetyBlocked(
            "LEVEL 7 reverrouillé juste avant l’activation broche — démarrage annulé".to_owned(),
        ));
    }

    set_spindle_outputs_checked(link, mask, telemetry)?;
    set_active_op(
        telemetry,
        Some(&format!(
            "Montée en régime broche ({confirmed_rpm} tr/min, {} s)...",
            job.spindle_warmup_s
        )),
    );
    let end_at = Instant::now() + Duration::from_secs(u64::from(job.spindle_warmup_s));
    let mut last_poll = Instant::now();
    while Instant::now() < end_at {
        if !controls.spindle_outputs_allowed.load(Ordering::SeqCst) {
            if let Err(err) = set_spindle_outputs_checked(link, 0, telemetry) {
                return Err(ProtocolError::PreFlightSafetyBlocked(format!(
                    "LEVEL 7 reverrouillé pendant montée broche — coupure sorties non confirmée : {err}"
                )));
            }
            return Err(ProtocolError::PreFlightSafetyBlocked(
                "LEVEL 7 reverrouillé pendant la montée en régime broche — programme interrompu"
                    .to_owned(),
            ));
        }
        if controls.stop_flag.load(Ordering::SeqCst) {
            if let Err(err) = set_spindle_outputs_checked(link, 0, telemetry) {
                return Err(ProtocolError::PreFlightSafetyBlocked(format!(
                    "Stop pendant montée broche — coupure sorties non confirmée : {err}"
                )));
            }
            return Ok(SpindleWarmupOutcome::Stopped);
        }
        // Immediately cut outputs and enter Pause during spindle warmup (`Action 6`).
        if controls.pause_flag.load(Ordering::SeqCst) {
            set_spindle_outputs_checked(link, 0, telemetry)?;
            return Ok(SpindleWarmupOutcome::Paused);
        }
        if last_poll.elapsed() >= Duration::from_millis(80) {
            let st = exchange_st50(link, &V2xxControlCommand::PollStatus)?;
            if let Ok(mut guard) = telemetry.lock() {
                guard.apply_st50(&st);
            }
            if st.in4_stop_triggered() {
                controls.stop_flag.store(true, Ordering::SeqCst);
                if let Err(err) = set_spindle_outputs_checked(link, 0, telemetry) {
                    return Err(ProtocolError::PreFlightSafetyBlocked(format!(
                        "IN4 Stop pendant montée broche — coupure sorties non confirmée : {err}"
                    )));
                }
                return Ok(SpindleWarmupOutcome::Stopped);
            }
            if (st.outputs_low & mask) != mask {
                return Err(ProtocolError::PreFlightSafetyBlocked(format!(
                    "perte des sorties broche pendant la montée en régime : attendu 0x{mask:02X}, ST50[49]=0x{:02X}",
                    st.outputs_low
                )));
            }
            last_poll = Instant::now();
        }
        thread::sleep(Duration::from_millis(25));
    }
    Ok(SpindleWarmupOutcome::Ready)
}

#[allow(clippy::too_many_lines)]
fn wait_while_paused<L: V2xxByteLink, S: SpindleRpmPort>(
    link: &mut L,
    spindle: &mut S,
    job: &LiveDryRunJob,
    paused_steps: [i32; 3],
    pause_label: Option<&str>,
    controls: &DryRunControls<'_>,
    telemetry: &Arc<Mutex<LiveV2xxTelemetry>>,
) -> Result<PauseWaitOutcome, ProtocolError> {
    let run_id = job.run_id;
    let was_spindle_on = job.allow_spindle_outputs
        && telemetry
            .lock()
            .is_ok_and(|g| (g.outputs_low & output_bits::OUT1_SPINDLE) != 0);
    if was_spindle_on {
        set_active_op(telemetry, Some("Pause — coupure broche (OUT = 0x00)..."));
        set_spindle_outputs_checked(link, 0, telemetry)?;
    }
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
    if let Ok(mut queue) = controls.pause_actions.lock() {
        queue.clear();
    }
    let op_text = pause_label.map_or_else(
        || "En pause (LEVEL 6) — Reprendre, Jog manuel ou Stop".to_owned(),
        ToOwned::to_owned,
    );
    let mut manual_jog_occurred = false;
    let mut reentry_verified = false;
    if let Ok(mut guard) = telemetry.lock() {
        guard.moving = false;
        guard.job_phase = LiveJobPhase::Paused;
        guard.pause_manual_jog_occurred = false;
        guard.pause_reentry_verified = false;
        guard.paused_pose_steps = Some(paused_steps);
        guard.active_operation = Some(op_text);
    }
    emit_job_event(controls, LiveJobEvent::PauseConfirmed { run_id });

    let xy_reentry_speed =
        bounded_auxiliary_speed_mm_s(25.0, job.max_xy_mm_s.min(MANUAL_MAX_SPEED_XY_MM_S));
    let z_reentry_speed =
        bounded_auxiliary_speed_mm_s(12.0, job.max_z_mm_s.min(MANUAL_MAX_SPEED_Z_MM_S));

    // Idle poll 0xE0 at ~10 Hz until Resume, Stop, or a bounded pause-intervention action (`M14`).
    loop {
        if controls.stop_flag.load(Ordering::SeqCst) {
            return Ok(PauseWaitOutcome::Aborted);
        }

        let next_action = controls
            .pause_actions
            .lock()
            .ok()
            .and_then(|mut q| q.pop_front());
        if let Some(action) = next_action {
            match action {
                PauseAction::ManualJog {
                    delta_steps,
                    cruise_speed_mm_s,
                } => {
                    manual_jog_occurred = true;
                    reentry_verified = false;
                    let delta_mm = steps_to_mm(delta_steps);
                    if let Ok(mut guard) = telemetry.lock() {
                        guard.moving = true;
                        guard.pause_manual_jog_occurred = true;
                        guard.pause_reentry_verified = false;
                        guard.active_operation = Some("Pause — jog manuel en cours...".to_owned());
                    }
                    emit_job_event(
                        controls,
                        LiveJobEvent::ManualJogDuringPause { run_id, delta_mm },
                    );
                    execute_move_segments(
                        link,
                        &[ManualMoveSegment {
                            delta_steps,
                            cruise_speed_mm_s,
                        }],
                        controls.stop_flag,
                        telemetry,
                    )?;
                    if telemetry.lock().is_ok_and(|g| g.in4_stop) {
                        return Ok(PauseWaitOutcome::In4Fault);
                    }
                    if controls.stop_flag.load(Ordering::SeqCst) {
                        return Ok(PauseWaitOutcome::Aborted);
                    }
                    if let Ok(mut guard) = telemetry.lock() {
                        guard.moving = false;
                        guard.active_operation = Some(
                            "Pause — outil déplacé (préparer la ré-entrée SafeZ → XY avant reprise)"
                                .to_owned(),
                        );
                    }
                }
                PauseAction::PrepareReentry => {
                    if let Ok(mut guard) = telemetry.lock() {
                        guard.moving = true;
                        guard.active_operation =
                            Some("Pause — préparation ré-entrée (SafeZ → XY)...".to_owned());
                    }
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
                    let cur = telemetry.lock().map_or(paused_steps, |g| g.axis_steps);
                    let dx = paused_steps[0] - cur[0];
                    let dy = paused_steps[1] - cur[1];
                    if dx != 0 || dy != 0 {
                        execute_move_segments(
                            link,
                            &[ManualMoveSegment {
                                delta_steps: [dx, dy, 0],
                                cruise_speed_mm_s: xy_reentry_speed,
                            }],
                            controls.stop_flag,
                            telemetry,
                        )?;
                    }
                    if telemetry.lock().is_ok_and(|g| g.in4_stop) {
                        return Ok(PauseWaitOutcome::In4Fault);
                    }
                    if controls.stop_flag.load(Ordering::SeqCst) {
                        return Ok(PauseWaitOutcome::Aborted);
                    }
                    let st_check = exchange_st50(link, &V2xxControlCommand::PollStatus)?;
                    if st_check.outputs_low != 0 {
                        return Err(ProtocolError::PreFlightSafetyBlocked(format!(
                            "sorties non nulles après préparation ré-entrée : OUT=0x{:02X}",
                            st_check.outputs_low
                        )));
                    }
                    if st_check.axis_steps[0] != paused_steps[0]
                        || st_check.axis_steps[1] != paused_steps[1]
                    {
                        return Err(ProtocolError::PreFlightSafetyBlocked(format!(
                            "ré-entrée XY non confirmée par ST50 : attendu ({}, {}), observé ({}, {})",
                            paused_steps[0],
                            paused_steps[1],
                            st_check.axis_steps[0],
                            st_check.axis_steps[1]
                        )));
                    }
                    reentry_verified = true;
                    if let Ok(mut guard) = telemetry.lock() {
                        guard.moving = false;
                        guard.inputs_low = st_check.inputs_low;
                        guard.inputs_high = st_check.inputs_high;
                        guard.outputs_low = st_check.outputs_low;
                        guard.in4_stop = st_check.in4_stop_triggered();
                        guard.axis_steps = st_check.axis_steps;
                        guard.last_st50_axis_steps = st_check.axis_steps;
                        guard.position_mm = steps_to_mm(st_check.axis_steps);
                        guard.position_provenance = PositionProvenance::ControllerSt50;
                        guard.pause_reentry_verified = true;
                        guard.active_operation = Some(
                            "Pause — ré-entrée prête (XY vérifié à SafeZ, prêt à reprendre)"
                                .to_owned(),
                        );
                    }
                    emit_job_event(controls, LiveJobEvent::ReentryPrepared { run_id });
                }
            }
            continue;
        }

        if controls.resume_flag.load(Ordering::SeqCst) {
            controls.resume_flag.store(false, Ordering::SeqCst);
            if manual_jog_occurred && !reentry_verified {
                continue;
            }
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
        guard.pause_manual_jog_occurred = false;
        guard.pause_reentry_verified = false;
        guard.paused_pose_steps = None;
        guard.active_operation = Some("Reprise — retour à la position de pause...".to_owned());
    }
    emit_job_event(controls, LiveJobEvent::Resumed { run_id });
    let cur = telemetry.lock().map_or(paused_steps, |g| g.axis_steps);
    let mut reentry = Vec::new();
    let dx = paused_steps[0] - cur[0];
    let dy = paused_steps[1] - cur[1];
    if dx != 0 || dy != 0 {
        reentry.push(ManualMoveSegment {
            delta_steps: [dx, dy, 0],
            cruise_speed_mm_s: xy_reentry_speed,
        });
    }
    if !reentry.is_empty() {
        execute_move_segments(link, &reentry, controls.stop_flag, telemetry)?;
    }
    if telemetry.lock().is_ok_and(|g| g.in4_stop) {
        return Ok(PauseWaitOutcome::In4Fault);
    }
    if controls.stop_flag.load(Ordering::SeqCst) {
        return Ok(PauseWaitOutcome::Aborted);
    }
    if was_spindle_on {
        loop {
            match start_spindle_and_warmup(link, spindle, job, controls, telemetry)? {
                SpindleWarmupOutcome::Ready => break,
                SpindleWarmupOutcome::Stopped => {
                    return if telemetry.lock().is_ok_and(|g| g.in4_stop) {
                        Ok(PauseWaitOutcome::In4Fault)
                    } else {
                        Ok(PauseWaitOutcome::Aborted)
                    };
                }
                SpindleWarmupOutcome::Paused => {
                    // Pause pressed during post-resume spindle warmup (`Action 6`):
                    // outputs are already `0x00`, wait cleanly for next Resume or Stop!
                    controls.pause_flag.store(false, Ordering::SeqCst);
                    controls.resume_flag.store(false, Ordering::SeqCst);
                    if let Ok(mut guard) = telemetry.lock() {
                        guard.moving = false;
                        guard.job_phase = LiveJobPhase::Paused;
                        guard.active_operation = Some(
                            "Pause (montée broche interrompue) — Reprendre ou Stop".to_owned(),
                        );
                    }
                    emit_job_event(controls, LiveJobEvent::PauseConfirmed { run_id });
                    loop {
                        if controls.stop_flag.load(Ordering::SeqCst) {
                            return Ok(PauseWaitOutcome::Aborted);
                        }
                        if controls.resume_flag.load(Ordering::SeqCst) {
                            controls.resume_flag.store(false, Ordering::SeqCst);
                            if let Ok(mut guard) = telemetry.lock() {
                                guard.moving = true;
                                guard.job_phase = LiveJobPhase::Running;
                            }
                            emit_job_event(controls, LiveJobEvent::Resumed { run_id });
                            break;
                        }
                        let st = exchange_st50(link, &V2xxControlCommand::PollStatus)?;
                        if let Ok(mut guard) = telemetry.lock() {
                            guard.apply_st50(&st);
                            guard.poll_count = guard.poll_count.saturating_add(1);
                        }
                        if st.in4_stop_triggered() {
                            controls.stop_flag.store(true, Ordering::SeqCst);
                            return Ok(PauseWaitOutcome::In4Fault);
                        }
                        thread::sleep(Duration::from_millis(50));
                    }
                }
            }
        }
    }
    let cur_z = telemetry
        .lock()
        .map_or(paused_steps[2], |g| g.axis_steps[2]);
    let dz = paused_steps[2] - cur_z;
    if dz != 0 {
        let z_plunge_mask = if was_spindle_on {
            job.effective_allowed_outputs_mask()
        } else {
            0
        };
        execute_move_segments_with_outputs(
            link,
            &[ManualMoveSegment {
                delta_steps: [0, 0, dz],
                cruise_speed_mm_s: z_reentry_speed,
            }],
            z_plunge_mask,
            z_plunge_mask,
            controls.stop_flag,
            telemetry,
        )?;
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
fn clean_abort_disarm<L: V2xxByteLink>(
    link: &mut L,
    job: &LiveDryRunJob,
    in4_fault: bool,
    controls: &DryRunControls<'_>,
    telemetry: &Arc<Mutex<LiveV2xxTelemetry>>,
) -> Result<(), ProtocolError> {
    let run_id = job.run_id;
    let output_cut_err = set_spindle_outputs_checked(link, 0, telemetry).err();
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

    let confirmed_outputs_off = outcome
        .final_status
        .as_ref()
        .is_some_and(|st| st.outputs_low == 0);
    let mut final_errors: Vec<String> = Vec::new();
    if let Some(ref err) = output_cut_err {
        if !confirmed_outputs_off {
            final_errors.push(format!("coupure sorties non confirmée : {err}"));
        }
    }
    if let Some(ref detail) = outcome.error_detail {
        final_errors.push(detail.clone());
    }
    let final_error_detail = if final_errors.is_empty() {
        None
    } else {
        Some(final_errors.join(" ; "))
    };
    let final_phase = if confirmed_outputs_off && final_error_detail.is_none() {
        outcome.phase
    } else {
        LiveJobPhase::Faulted
    };

    if let Ok(mut guard) = telemetry.lock() {
        guard.moving = false;
        guard.active_operation = None;
        guard.job_phase = final_phase;
        if let Some(ref st) = outcome.final_status {
            guard.apply_st50(st);
            if st.outputs_low != 0 {
                guard.outputs_disarm_state = OutputsDisarmState::UnconfirmedUnknown;
            }
        } else {
            guard.outputs_disarm_state = OutputsDisarmState::UnconfirmedUnknown;
        }
        if let Some(ref detail) = final_error_detail {
            guard.last_error = Some(detail.clone());
        }
    }

    match final_phase {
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
                detail: final_error_detail.unwrap_or_else(|| {
                    "abandon incomplet (erreur dégagement/désarmement)".to_owned()
                }),
            },
        ),
    }
    Ok(())
}

/// Executes a full compiled `.sbp` plan in `LEVEL 6` dry-run (`OUT == 0x00`) or `LEVEL 7` (`M15`) mode.
#[allow(clippy::too_many_lines)]
pub(crate) fn execute_dry_run_job<L: V2xxByteLink, S: SpindleRpmPort>(
    link: &mut L,
    spindle: &mut S,
    job: &LiveDryRunJob,
    controls: &DryRunControls<'_>,
    telemetry: &Arc<Mutex<LiveV2xxTelemetry>>,
) -> Result<(), ProtocolError> {
    let allowed_mask = job.effective_allowed_outputs_mask();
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
            "sorties non nulles avant démarrage du job : OUT=0x{:02X}",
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
        guard.job_projected_events = job.initial_confirmed_events;
        guard.job_confirmed_events = job.initial_confirmed_events;
        guard.job_total_events = job.total_plan_events;
        guard.job_planned_duration_s = job.planned_duration_s;
        guard.job_elapsed_active_s = 0.0;
        guard.job_paused_s = 0.0;
        guard.inhibited_outputs_count = 0;
        guard.last_error = None;
        guard.active_operation = Some(if job.allow_spindle_outputs {
            format!("Broche active (L7) : {}", job.source_file)
        } else {
            format!("À vide (L6) : {}", job.source_file)
        });
    }
    emit_job_event(controls, LiveJobEvent::Started { run_id: job.run_id });

    let mut step_idx = 0_usize;
    let mut spindle_commanded_active = false;
    while step_idx < job.steps.len() {
        let required_mask = if spindle_commanded_active {
            allowed_mask
        } else {
            0
        };
        if controls.stop_flag.load(Ordering::SeqCst) {
            return clean_abort_disarm(link, job, false, controls, telemetry);
        }
        if job.allow_spindle_outputs && !controls.spindle_outputs_allowed.load(Ordering::SeqCst) {
            return Err(ProtocolError::PreFlightSafetyBlocked(
                "LEVEL 7 reverrouillé — arrêt immédiat du programme broche".to_owned(),
            ));
        }

        if controls.pause_flag.load(Ordering::SeqCst) {
            let cur = telemetry.lock().map_or([0, 0, 0], |g| g.axis_steps);
            let p0 = Instant::now();
            let pause_res = wait_while_paused(link, spindle, job, cur, None, controls, telemetry)?;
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
        if live_job_uses_unified_planner(job) {
            let n = cutting_run_len(&job.steps[step_idx..]);
            if n > 0 {
                let cur = telemetry
                    .lock()
                    .map_err(|_| {
                        ProtocolError::PreFlightSafetyBlocked("télémétrie indisponible".into())
                    })?
                    .axis_steps;
                let run_steps = &job.steps[step_idx..step_idx + n];
                let plan_at = |pct| {
                    plan_motion_steps(
                        steps_to_mm(cur),
                        run_steps,
                        pct,
                        &job.axis_dynamics,
                        &job.contour_config,
                    )
                };
                let mut pct = override_pct;
                let mut planned = plan_at(pct);
                let mut next_segment = 0;
                let mut start = cur;
                let mut from_hold = false;
                set_active_op(
                    telemetry,
                    Some(&format!(
                        "Contour {} (avance {}%)",
                        job.contour_config.mode.journal_tag(),
                        override_pct
                    )),
                );
                loop {
                    let remaining = &planned.segments[next_segment..];
                    let encoded =
                        encode_cut_segments(start, remaining, &job.axis_dynamics, from_hold)?;
                    let cumulative = compute_cumulative_block_steps(start, &encoded.blocks);
                    let block_events = encoded.block_events(remaining);
                    match stream_blocks_interruptible(
                        link,
                        start,
                        &encoded.blocks,
                        &cumulative,
                        Some(&block_events),
                        allowed_mask,
                        required_mask,
                        job_start,
                        paused_total_s,
                        controls,
                        telemetry,
                    )? {
                        StreamOutcome::Finished => {
                            if let Some(end) = cumulative.last() {
                                check_contour_position(
                                    telemetry,
                                    *end,
                                    allowed_mask,
                                    required_mask,
                                )?;
                            }
                            break;
                        }
                        StreamOutcome::Aborted => {
                            return clean_abort_disarm(link, job, false, controls, telemetry)
                        }
                        StreamOutcome::In4Fault => {
                            return clean_abort_disarm(link, job, true, controls, telemetry)
                        }
                        StreamOutcome::Paused {
                            consumed_bytes,
                            expected,
                        } => {
                            let hold = Instant::now();
                            check_contour_position(
                                telemetry,
                                expected,
                                allowed_mask,
                                required_mask,
                            )?;
                            match wait_while_paused(
                                link, spindle, job, expected, None, controls, telemetry,
                            )? {
                                PauseWaitOutcome::Aborted => {
                                    return clean_abort_disarm(
                                        link, job, false, controls, telemetry,
                                    )
                                }
                                PauseWaitOutcome::In4Fault => {
                                    return clean_abort_disarm(link, job, true, controls, telemetry)
                                }
                                PauseWaitOutcome::Resumed => {}
                            }
                            check_contour_position(
                                telemetry,
                                expected,
                                allowed_mask,
                                required_mask,
                            )?;
                            next_segment += encoded.next_segment(consumed_bytes);
                            let requested = controls
                                .feed_override_pct
                                .load(Ordering::Relaxed)
                                .clamp(25, 150);
                            if requested != pct {
                                // Feed affects timing only. Keep the original geometry and ordinal cursor.
                                let updated = plan_at(requested);
                                if updated.segments.len() != planned.segments.len()
                                    || updated.segments.iter().zip(&planned.segments).any(
                                        |(a, b)| {
                                            a.end_mm != b.end_mm || a.event_index != b.event_index
                                        },
                                    )
                                {
                                    return Err(ProtocolError::PreFlightSafetyBlocked(
                                        "trajectoire modifiée pendant la pause".into(),
                                    ));
                                }
                                planned = updated;
                                pct = requested;
                            }
                            start = expected;
                            from_hold = true;
                            paused_total_s += hold.elapsed().as_secs_f64();
                        }
                    }
                }
                let confirmed = match run_steps[n - 1] {
                    LiveDryRunStep::Linear { event_index, .. }
                    | LiveDryRunStep::Arc { event_index, .. } => event_index + 1,
                    _ => unreachable!("cutting run"),
                };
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
                step_idx += n;
                continue;
            }
        }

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
            LiveDryRunStep::SpindleSetSpeed {
                event_index, rpm, ..
            } => {
                if !job.allow_spindle_outputs {
                    return Err(ProtocolError::AuthorityDenied {
                        active: HardwareAuthorityLevel::Level6AutomatedNonCuttingJob,
                        required: HardwareAuthorityLevel::Level7SpindleOutputControl,
                    });
                }
                if !controls.spindle_outputs_allowed.load(Ordering::SeqCst) {
                    return Err(ProtocolError::PreFlightSafetyBlocked(
                        "LEVEL 7 reverrouillé — consigne broche COM7 refusée".to_owned(),
                    ));
                }
                set_active_op(
                    telemetry,
                    Some(&format!("Consigne broche COM7 : {rpm} tr/min...")),
                );
                let confirmed_rpm = spindle.set_and_verify_rpm(
                    HardwareAuthorityLevel::Level7SpindleOutputControl,
                    *rpm,
                    job.min_spindle_rpm,
                    job.max_spindle_rpm,
                )?;
                let confirmed = *event_index + 1;
                if let Ok(mut guard) = telemetry.lock() {
                    guard.spindle_rpm_confirmed = Some(confirmed_rpm);
                    guard.spindle_rpm_observed_epoch_ms = Some(crate::live_manual::now_epoch_ms());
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
            }
            LiveDryRunStep::SpindleStart { event_index, .. } => {
                match start_spindle_and_warmup(link, spindle, job, controls, telemetry)? {
                    SpindleWarmupOutcome::Ready => {
                        spindle_commanded_active = true;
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
                    }
                    SpindleWarmupOutcome::Stopped => {
                        let in4 = telemetry.lock().is_ok_and(|g| g.in4_stop);
                        return clean_abort_disarm(link, job, in4, controls, telemetry);
                    }
                    SpindleWarmupOutcome::Paused => {
                        // Pause requested during spindle warmup (`Action 6`): outputs are already
                        // cut to `0x00`; wait cleanly and re-execute `SpindleStart` on Resume.
                        let cur = telemetry.lock().map_or([0, 0, 0], |g| g.axis_steps);
                        let p0 = Instant::now();
                        let pause_res = wait_while_paused(
                            link,
                            spindle,
                            job,
                            cur,
                            Some("Pause (montée broche interrompue) — Reprendre ou Stop"),
                            controls,
                            telemetry,
                        )?;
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
                }
            }
            LiveDryRunStep::SpindleStop { event_index, .. } => {
                set_active_op(telemetry, Some("Arrêt broche (OUT = 0x00)..."));
                set_spindle_outputs_checked(link, 0, telemetry)?;
                spindle_commanded_active = false;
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
            }
            LiveDryRunStep::ReentryMove {
                stage,
                target_steps,
                feed_mm_s,
            } => {
                let cur = telemetry.lock().map_or([0, 0, 0], |g| g.axis_steps);
                let delta = [
                    target_steps[0] - cur[0],
                    target_steps[1] - cur[1],
                    target_steps[2] - cur[2],
                ];
                if delta == [0, 0, 0] {
                    emit_job_event(
                        controls,
                        LiveJobEvent::RecoveryReentryStepCompleted {
                            run_id: job.run_id,
                            stage: stage.clone(),
                        },
                    );
                    step_idx += 1;
                    continue;
                }
                set_active_op(telemetry, Some(&format!("Ré-entrée reprise : {stage}...")));
                let blocks = encode_ramped_linear_steps(delta, *feed_mm_s)?;
                let cum_steps = compute_cumulative_block_steps(cur, &blocks);
                match stream_blocks_interruptible(
                    link,
                    cur,
                    &blocks,
                    &cum_steps,
                    None,
                    0,
                    0,
                    job_start,
                    paused_total_s,
                    controls,
                    telemetry,
                )? {
                    StreamOutcome::Finished => {
                        // NEVER advances `job_confirmed_events` or emits `EventConfirmed` (`AUD-005`)!
                        emit_job_event(
                            controls,
                            LiveJobEvent::RecoveryReentryStepCompleted {
                                run_id: job.run_id,
                                stage: stage.clone(),
                            },
                        );
                        step_idx += 1;
                    }
                    StreamOutcome::Paused { .. } => {
                        let paused_at = telemetry.lock().map_or(cur, |g| g.axis_steps);
                        let p0 = Instant::now();
                        let pause_res = wait_while_paused(
                            link, spindle, job, paused_at, None, controls, telemetry,
                        )?;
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
                    StreamOutcome::Aborted => {
                        return clean_abort_disarm(link, job, false, controls, telemetry);
                    }
                    StreamOutcome::In4Fault => {
                        return clean_abort_disarm(link, job, true, controls, telemetry);
                    }
                }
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
                let mut last_poll = Instant::now()
                    .checked_sub(Duration::from_millis(100))
                    .unwrap_or_else(Instant::now);
                while Instant::now() < end_at {
                    if controls.stop_flag.load(Ordering::SeqCst) {
                        return clean_abort_disarm(link, job, false, controls, telemetry);
                    }
                    if controls.pause_flag.load(Ordering::SeqCst) {
                        let cur = telemetry.lock().map_or([0, 0, 0], |g| g.axis_steps);
                        let p0 = Instant::now();
                        let pause_res =
                            wait_while_paused(link, spindle, job, cur, None, controls, telemetry)?;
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
                    // Poll hardware `IN4` Stop at ~10 Hz during timed dwells (`AUD-002`).
                    if last_poll.elapsed() >= Duration::from_millis(100) {
                        let st = exchange_st50(link, &V2xxControlCommand::PollStatus)?;
                        if let Ok(mut guard) = telemetry.lock() {
                            guard.apply_st50(&st);
                            guard.poll_count = guard.poll_count.saturating_add(1);
                        }
                        if st.in4_stop_triggered() {
                            controls.stop_flag.store(true, Ordering::SeqCst);
                            return clean_abort_disarm(link, job, true, controls, telemetry);
                        }
                        last_poll = Instant::now();
                    }
                    thread::sleep(Duration::from_millis(25));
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
                    wait_while_paused(link, spindle, job, cur, Some(&label), controls, telemetry)?;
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
                        allowed_mask,
                        required_mask,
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
                        StreamOutcome::Paused { .. } => {
                            let paused_at = telemetry.lock().map_or(cur, |g| g.axis_steps);
                            let p0 = Instant::now();
                            let pause_res = wait_while_paused(
                                link, spindle, job, paused_at, None, controls, telemetry,
                            )?;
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
                    let chain = historical_chain(
                        cur,
                        &job.steps[step_idx..],
                        override_pct,
                        job.max_xy_mm_s.min(job.axis_dynamics.max_speed_mm_s[0]),
                        job.max_z_mm_s.min(job.axis_dynamics.max_speed_mm_s[2]),
                    );
                    let chain_end = step_idx + chain.len();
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
                        allowed_mask,
                        required_mask,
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
                        StreamOutcome::Paused { .. } => {
                            let paused_at = telemetry.lock().map_or(cur, |g| g.axis_steps);
                            let resume_offset = find_nearest_segment_index(cur, &chain, paused_at);
                            let p0 = Instant::now();
                            let pause_res = wait_while_paused(
                                link, spindle, job, paused_at, None, controls, telemetry,
                            )?;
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
                    let eff_speed = effective_live_feed_mm_s(
                        *feed_mm_s,
                        ov_now,
                        job.max_xy_mm_s.min(job.axis_dynamics.max_speed_mm_s[0]),
                    );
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
                        allowed_mask,
                        required_mask,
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
                        StreamOutcome::Paused { .. } => {
                            let paused_at = telemetry.lock().map_or(arc_start, |g| g.axis_steps);
                            let p0 = Instant::now();
                            let pause_res = wait_while_paused(
                                link, spindle, job, paused_at, None, controls, telemetry,
                            )?;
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

    // Guarantee all outputs are cleared at job completion (`M15`), then verify `OUT == 0x00` in `ST50`.
    if job.allow_spindle_outputs {
        set_spindle_outputs_checked(link, 0, telemetry)?;
    }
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

#[cfg(test)]
mod contour_hold_tests {
    use super::*;
    use crate::motion_planner::ContourMode;

    #[test]
    fn only_a_confirmed_hold_can_signal_resume() {
        let signal = AtomicBool::new(false);
        for phase in [
            LiveJobPhase::Running,
            LiveJobPhase::Idle,
            LiveJobPhase::Completed,
            LiveJobPhase::Aborted,
            LiveJobPhase::Faulted,
        ] {
            assert!(phase.request_resume(&signal).is_err());
            assert!(!signal.load(Ordering::SeqCst));
        }
        // Manual jog during confirmed pause locks direct resume until re-entry is verified (`M14`).
        assert!(LiveJobPhase::Paused
            .request_resume_checked(true, false, &signal)
            .is_err());
        assert!(!signal.load(Ordering::SeqCst));
        LiveJobPhase::Paused
            .request_resume_checked(true, true, &signal)
            .unwrap();
        assert!(signal.load(Ordering::SeqCst));
        signal.store(false, Ordering::SeqCst);
        LiveJobPhase::Paused.request_resume(&signal).unwrap();
        assert!(signal.load(Ordering::SeqCst));
    }

    #[test]
    fn interruption_completes_each_kind_of_split_instruction_before_end() {
        let cap = V2XX_CUT_BLOCK_LEN - 1;
        for opcode in [
            &[0x40, 7, 0, 0, 0, 0, 0xfa, 0x78][..],
            &[0x63, 0x78],
            &[0x03, 0x78],
            &[0x74, 0],
        ] {
            for split in 1..opcode.len() {
                let mut raw = vec![0x02; cap - split];
                raw.extend_from_slice(opcode);
                let mut reference = raw.clone();
                reference.push(0x78);
                raw.extend_from_slice(&[0x04, 0x78]);
                let blocks = pack_stream_192(&raw).unwrap();
                let first = verify_motion_block(&blocks[0]).unwrap();
                let tail = trailing_opcode_bytes(first, 0);
                assert_eq!(tail, opcode.len() - split);
                let stop = interrupt_end_block(&blocks[1], tail).unwrap();
                let interrupted = [first, verify_motion_block(&stop).unwrap()].concat();
                assert_eq!(
                    decode_step_stream(&interrupted).unwrap(),
                    decode_step_stream(&reference).unwrap()
                );
            }
        }
    }

    #[test]
    fn two_holds_inside_coincident_circles_resume_only_unfinished_chords() {
        let start = [0; 3];
        let circles = [0, 1].map(|event_index| LiveDryRunStep::Arc {
            event_index,
            source_line: event_index + 1,
            target_machine_mm: steps_to_mm(start),
            center_offset_xy_mm: (4.0, 0.0),
            clockwise: true,
            feed_mm_s: 25.0,
        });
        let dynamics = AxisDynamics::default();
        let config = ContourConfig {
            mode: ContourMode::Blended {
                max_deviation_mm: 0.05,
            },
            ..ContourConfig::default()
        };
        let plan = plan_motion_steps(steps_to_mm(start), &circles, 100, &dynamics, &config);
        let mut segments = plan.segments.as_slice();
        let mut position = start;
        let mut consumed_events = 0;
        let mut original_events = 0;
        for hold in 0..2 {
            let encoded = encode_cut_segments(position, segments, &dynamics, hold != 0).unwrap();
            let block_events = encoded.block_events(segments);
            if hold == 0 {
                original_events = reconstruct_trajectory_from_blocks(start, &encoded.blocks)
                    .unwrap()
                    .total_step_events;
            }
            let submitted = if hold == 0 {
                block_events.iter().position(|ev| *ev == 1).unwrap() + 2
            } else {
                encoded.blocks.len() / 2
            };
            let mut continuation = 0;
            let mut prefix = encoded.blocks[..submitted].to_vec();
            for block in &prefix {
                continuation =
                    trailing_opcode_bytes(verify_motion_block(block).unwrap(), continuation);
            }
            prefix.push(interrupt_end_block(&encoded.blocks[submitted], continuation).unwrap());
            let actual = reconstruct_trajectory_from_blocks(position, &prefix).unwrap();
            let expected = compute_cumulative_block_steps(position, &encoded.blocks)[submitted - 1];
            assert_eq!(actual.samples.last().unwrap().steps, expected);
            consumed_events += actual.total_step_events;
            position = expected;
            segments = &segments
                [encoded.next_segment(submitted * (V2XX_CUT_BLOCK_LEN - 1) + continuation)..];
            assert_eq!(segments.first().unwrap().event_index, 1);
        }
        let suffix = encode_cut_segments(position, segments, &dynamics, true).unwrap();
        let actual = reconstruct_trajectory_from_blocks(position, &suffix.blocks).unwrap();
        assert_eq!(actual.samples.last().unwrap().steps, start);
        assert_eq!(consumed_events + actual.total_step_events, original_events);
    }
}
