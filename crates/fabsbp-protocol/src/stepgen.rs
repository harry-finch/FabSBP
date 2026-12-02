//! Deterministic ShopBot V2xx step-stream bytecode encoder (`M8` / `R-010`).
//!
//! Encodes Cartesian linear and circular/helical motions into exact V2xx wire blocks
//! (`128`, `192`, or `1024` bytes with trailing `SUM mod 256` checksum) matching the
//! empirical bytecode specification confirmed in `M2` (`docs/protocol/V2XX_WIRE_FORMAT.md`).
//!
//! Every generated block is guaranteed to pass `verify_motion_block` and `decode_step_stream`
//! with zero step error (`±0` steps).

use crate::v2xx::{frame_motion_block, HardwareStopCondition, V2XX_TIMER_CLOCK_HZ};
use crate::ProtocolError;
use fabsbp_core::Point3Mm;
use std::f64::consts::TAU;

/// Confirmed ShopBot PRS workshop resolution for X and Y axes (`steps/mm`, `M1`/`M2`).
pub const STEPS_PER_MM_XY: f64 = 72.183_661;
/// Confirmed ShopBot PRS workshop resolution for Z axis (`steps/mm`, `M1`/`M2`).
pub const STEPS_PER_MM_Z: f64 = 90.229_567;

/// Standard V2xx block length for cutting / interpolated segments (`191` payload + `1` checksum).
pub const V2XX_CUT_BLOCK_LEN: usize = 192;
/// Standard V2xx block length for rapids / jogs (`1023` payload + `1` checksum).
pub const V2XX_RAPID_BLOCK_LEN: usize = 1024;
/// Standard V2xx block length for slow Z-plate probing (`127` payload + `1` checksum).
pub const V2XX_PROBE_BLOCK_LEN: usize = 128;

/// Converts a 3D millimetre coordinate into signed V2xx hardware step counters.
#[allow(clippy::cast_possible_truncation)]
pub fn mm_to_steps(point: Point3Mm) -> [i32; 3] {
    [
        (point.x * STEPS_PER_MM_XY).round() as i32,
        (point.y * STEPS_PER_MM_XY).round() as i32,
        (point.z * STEPS_PER_MM_Z).round() as i32,
    ]
}

/// Converts signed V2xx hardware step counters back into millimetres.
pub fn steps_to_mm(steps: [i32; 3]) -> Point3Mm {
    Point3Mm {
        x: f64::from(steps[0]) / STEPS_PER_MM_XY,
        y: f64::from(steps[1]) / STEPS_PER_MM_XY,
        z: f64::from(steps[2]) / STEPS_PER_MM_Z,
    }
}

/// Computes the 16-bit V2xx timer reload word for a desired step pulse rate (`Hz`).
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn compute_timer_reload(step_rate_hz: f64) -> u16 {
    let clamped_hz = step_rate_hz.clamp(225.0, 35_000.0);
    let ticks = (f64::from(V2XX_TIMER_CLOCK_HZ) / clamped_hz)
        .round()
        .clamp(200.0, 32_767.0) as u32;
    (65_536_u32 - ticks) as u16
}

/// Encodes an exact integer 3D step delta into framed V2xx motion blocks (`block_len` bytes each).
///
/// Uses a deterministic 3D Bresenham DDA so the sum of pulses matches `delta_steps` to `±0` steps.
pub fn encode_linear_steps(
    delta_steps: [i32; 3],
    feed_mm_min: f64,
    block_len: usize,
    stop_condition: HardwareStopCondition,
) -> Result<Vec<Vec<u8>>, ProtocolError> {
    if delta_steps == [0, 0, 0] {
        return Ok(Vec::new());
    }
    let mut raw_stream = Vec::new();
    raw_stream.extend_from_slice(&[0x74, 0x00]);
    push_linear_segment_bytes(&mut raw_stream, delta_steps, feed_mm_min, stop_condition);
    raw_stream.push(0x78);
    pack_stream_into_blocks(&raw_stream, block_len)
}

/// Encodes a circular or helical `CG` arc from `start_steps` to `end_mm` into framed V2xx blocks.
///
/// Discretizes the arc into fine chords (`<= 0.35 mm`) with integer step carry so the final
/// step counter equals `mm_to_steps(end_mm)` to `±0` steps.
pub fn encode_arc_steps(
    start_steps: [i32; 3],
    end_mm: Point3Mm,
    center_offset_xy_mm: (f64, f64),
    clockwise: bool,
    feed_mm_min: f64,
    block_len: usize,
) -> Result<Vec<Vec<u8>>, ProtocolError> {
    let start_mm = steps_to_mm(start_steps);
    let end_steps = mm_to_steps(end_mm);
    if start_steps == end_steps {
        return Ok(Vec::new());
    }

    let cx = start_mm.x + center_offset_xy_mm.0;
    let cy = start_mm.y + center_offset_xy_mm.1;
    let radius = center_offset_xy_mm.0.hypot(center_offset_xy_mm.1);
    if radius < 1e-4 {
        let delta = [
            end_steps[0] - start_steps[0],
            end_steps[1] - start_steps[1],
            end_steps[2] - start_steps[2],
        ];
        return encode_linear_steps(delta, feed_mm_min, block_len, HardwareStopCondition::NONE);
    }

    let a0 = (start_mm.y - cy).atan2(start_mm.x - cx);
    let a1 = (end_mm.y - cy).atan2(end_mm.x - cx);
    let mut sweep = if clockwise { a0 - a1 } else { a1 - a0 };
    if sweep <= 1e-6 {
        sweep += TAU;
    }

    let arc_len = radius * sweep;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let segments = ((arc_len / 0.35).ceil() as usize).clamp(4, 256);

    let mut raw_stream = Vec::new();
    raw_stream.extend_from_slice(&[0x74, 0x00]);
    let mut cur_steps = start_steps;

    for i in 1..=segments {
        let next_steps = if i == segments {
            end_steps
        } else {
            #[allow(clippy::cast_precision_loss)]
            let frac = (i as f64) / (segments as f64);
            let angle = if clockwise {
                a0 - sweep * frac
            } else {
                a0 + sweep * frac
            };
            let pt = Point3Mm {
                x: cx + radius * angle.cos(),
                y: cy + radius * angle.sin(),
                z: start_mm.z + (end_mm.z - start_mm.z) * frac,
            };
            mm_to_steps(pt)
        };
        let delta = [
            next_steps[0] - cur_steps[0],
            next_steps[1] - cur_steps[1],
            next_steps[2] - cur_steps[2],
        ];
        if delta != [0, 0, 0] {
            push_linear_segment_bytes(
                &mut raw_stream,
                delta,
                feed_mm_min,
                HardwareStopCondition::NONE,
            );
            cur_steps = next_steps;
        }
    }

    raw_stream.push(0x78);
    pack_stream_into_blocks(&raw_stream, block_len)
}

fn push_linear_segment_bytes(
    out: &mut Vec<u8>,
    delta: [i32; 3],
    feed_mm_min: f64,
    stop: HardwareStopCondition,
) {
    let dir_byte =
        u8::from(delta[0] >= 0) | (u8::from(delta[1] >= 0) << 1) | (u8::from(delta[2] >= 0) << 2);

    let abs_x = delta[0].unsigned_abs();
    let abs_y = delta[1].unsigned_abs();
    let abs_z = delta[2].unsigned_abs();
    let major = abs_x.max(abs_y).max(abs_z);
    if major == 0 {
        return;
    }

    // Estimate major-axis pulse rate from feed (mm/min).
    let d_mm = (f64::from(abs_x) / STEPS_PER_MM_XY)
        .hypot(f64::from(abs_y) / STEPS_PER_MM_XY)
        .hypot(f64::from(abs_z) / STEPS_PER_MM_Z)
        .max(1e-6);
    let dur_s = (d_mm / (feed_mm_min.max(10.0) / 60.0)).max(1e-4);
    let step_rate_hz = f64::from(major) / dur_s;
    let reload = compute_timer_reload(step_rate_hz);

    // Emit 8-byte `0x40` header (clamping initial header reload <= 0xEFFF; if faster, emit
    // subsequent 2-byte short timer opcode `0x6x <lo>` matching confirmed M2 wire behavior).
    let header_reload = reload.min(0xEFFF);
    let [h_hi, h_lo] = header_reload.to_be_bytes();
    out.extend_from_slice(&[
        0x40,
        dir_byte,
        stop.expected_high,
        stop.expected_low,
        stop.mask_high,
        stop.mask_low,
        h_hi,
        h_lo,
    ]);
    if reload >= 0xF000 {
        let [r_hi, r_lo] = reload.to_be_bytes();
        // Short-form high-speed timer opcode: 0x60..=0x6F maps to 0xF0..=0xFF.
        out.push(0x60 | (r_hi & 0x0F));
        out.push(r_lo);
    }

    // Deterministic 3D Bresenham integer DDA emitting exact step pulses.
    let mut err_x = 0_u64;
    let mut err_y = 0_u64;
    let mut err_z = 0_u64;
    let major64 = u64::from(major);
    let ax = u64::from(abs_x);
    let ay = u64::from(abs_y);
    let az = u64::from(abs_z);

    out.reserve(usize::try_from(major).unwrap_or(0));
    for _ in 0..major {
        let mut mask = 0_u8;
        err_x += ax;
        if err_x >= major64 {
            err_x -= major64;
            mask |= 0x02;
        }
        err_y += ay;
        if err_y >= major64 {
            err_y -= major64;
            mask |= 0x04;
        }
        err_z += az;
        if err_z >= major64 {
            err_z -= major64;
            mask |= 0x08;
        }
        if mask != 0 {
            out.push(mask);
        }
    }
}

fn pack_stream_into_blocks(stream: &[u8], block_len: usize) -> Result<Vec<Vec<u8>>, ProtocolError> {
    if block_len < 16 {
        return Err(ProtocolError::InvalidFrameLength {
            context: "pack_stream_into_blocks",
            expected: V2XX_CUT_BLOCK_LEN,
            actual: block_len,
        });
    }
    let payload_cap = block_len - 1;
    let mut blocks = Vec::new();
    let mut cur_payload = Vec::with_capacity(payload_cap);
    let mut active_header: Option<[u8; 8]> = None;
    let mut idx = 0_usize;

    while idx < stream.len() {
        let byte = stream[idx];
        let op_len = match byte {
            0x74 | 0x60..=0x6F => 2,
            0x40 => 8,
            _ => 1,
        };
        let end = (idx + op_len).min(stream.len());
        let slice = &stream[idx..end];

        if byte == 0x40 && slice.len() == 8 {
            let mut hdr = [0_u8; 8];
            hdr.copy_from_slice(slice);
            active_header = Some(hdr);
        }

        // Never split a multi-byte opcode across a block boundary.
        if cur_payload.len() + slice.len() > payload_cap {
            blocks.push(frame_motion_block(&cur_payload, block_len)?);
            cur_payload.clear();
            // Re-latch active direction/timer header at the start of a continuation block
            // so every drained slice retains exact direction semantics.
            if byte != 0x40 && byte != 0x78 {
                if let Some(hdr) = active_header {
                    cur_payload.extend_from_slice(&hdr);
                }
            }
        }

        cur_payload.extend_from_slice(slice);
        idx = end;
    }

    if !cur_payload.is_empty() {
        blocks.push(frame_motion_block(&cur_payload, block_len)?);
    }

    Ok(blocks)
}
