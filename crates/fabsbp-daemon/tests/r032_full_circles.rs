//! Offline end-to-end verification suite for `R-032` — Full OpenSBP circles in the V2xx stream.
//!
//! Traces OpenSBP source -> `fabsbp-sbp` `ExecutionPlan` -> `compile_plan_to_dry_run_steps`
//! -> `encode_dry_run_steps_offline` (`192 B` V2xx blocks) -> `reconstruct_trajectory_from_blocks`.

use fabsbp_core::Point3Mm;
use fabsbp_daemon::live_bridge::compile_plan_to_dry_run_steps;
use fabsbp_protocol::live_dry_run::{
    encode_arc_remainder_after_pause, encode_dry_run_steps_offline,
    reconstruct_trajectory_from_blocks, DecodedTrajectory,
};
use fabsbp_protocol::stepgen::{mm_to_steps, STEPS_PER_MM_XY};
use fabsbp_sbp::compile_sbp;
use std::f64::consts::{PI, TAU};
use std::fmt::Write as _;

const CENTER_X: f64 = 50.0;
const CENTER_Y: f64 = 50.0;
const RADIUS: f64 = 10.0;
const START_X: f64 = CENTER_X + RADIUS; // (60, 50), angle = 0
const START_Y: f64 = CENTER_Y;

fn quadrant_of(x: f64, y: f64, cx: f64, cy: f64) -> Option<u8> {
    let dx = x - cx;
    let dy = y - cy;
    // Ignore points very close to axes to avoid noisy transitions at 0/90/180/270 deg.
    if dx.abs() < 0.5 || dy.abs() < 0.5 {
        return None;
    }
    match (dx > 0.0, dy > 0.0) {
        (true, true) => Some(1),
        (false, true) => Some(2),
        (false, false) => Some(3),
        (true, false) => Some(4),
    }
}

fn quadrant_sequence(traj: &DecodedTrajectory, cx: f64, cy: f64) -> Vec<u8> {
    let mut seq = Vec::new();
    for s in &traj.samples {
        if let Some(q) = quadrant_of(s.position_mm.x, s.position_mm.y, cx, cy) {
            if seq.last() != Some(&q) {
                seq.push(q);
            }
        }
    }
    seq
}

fn signed_winding_rad(traj: &DecodedTrajectory, cx: f64, cy: f64) -> f64 {
    let mut total = 0.0_f64;
    let mut prev_angle: Option<f64> = None;
    for s in &traj.samples {
        let dx = s.position_mm.x - cx;
        let dy = s.position_mm.y - cy;
        if dx.hypot(dy) < 1e-3 {
            continue;
        }
        let ang = dy.atan2(dx);
        if let Some(pa) = prev_angle {
            let mut da = ang - pa;
            while da > PI {
                da -= TAU;
            }
            while da < -PI {
                da += TAU;
            }
            total += da;
        }
        prev_angle = Some(ang);
    }
    total
}

fn verify_decoded_circle(
    traj: &DecodedTrajectory,
    cx: f64,
    cy: f64,
    radius: f64,
    clockwise: bool,
    expected_turns: usize,
    max_radial_err_mm: f64,
) -> Result<(), String> {
    if !traj.ended_cleanly {
        return Err("stream did not terminate cleanly with 0x78".to_owned());
    }
    if traj.total_step_events == 0 {
        return Err("empty step stream for non-zero radius circle".to_owned());
    }
    let first = traj.samples.first().ok_or("no samples")?;
    let last = traj.samples.last().ok_or("no samples")?;
    let end_err_steps = (last.steps[0] - first.steps[0])
        .abs()
        .max((last.steps[1] - first.steps[1]).abs());
    if end_err_steps > 1 {
        return Err(format!(
            "circle did not close within 1 XY step: start={:?}, end={:?}",
            first.steps, last.steps
        ));
    }

    let step_mm = 1.0 / STEPS_PER_MM_XY;
    let bound_tol = max_radial_err_mm + 2.0 * step_mm;
    if (traj.bounds_min_mm.x - (cx - radius)).abs() > bound_tol
        || (traj.bounds_max_mm.x - (cx + radius)).abs() > bound_tol
        || (traj.bounds_min_mm.y - (cy - radius)).abs() > bound_tol
        || (traj.bounds_max_mm.y - (cy + radius)).abs() > bound_tol
    {
        return Err(format!(
            "bounds mismatch: min={:?}, max={:?}",
            traj.bounds_min_mm, traj.bounds_max_mm
        ));
    }

    let max_rad_err = traj
        .samples
        .iter()
        .map(|s| ((s.position_mm.x - cx).hypot(s.position_mm.y - cy) - radius).abs())
        .fold(0.0_f64, f64::max);
    if max_rad_err > max_radial_err_mm {
        return Err(format!(
            "radial error {max_rad_err:.4} mm exceeded {max_radial_err_mm:.4} mm"
        ));
    }

    let quads = quadrant_sequence(traj, cx, cy);
    let one_turn: &[u8] = if clockwise {
        &[4, 3, 2, 1]
    } else {
        &[1, 2, 3, 4]
    };
    let expected_quads: Vec<u8> = one_turn
        .iter()
        .copied()
        .cycle()
        .take(4 * expected_turns)
        .collect();
    if quads != expected_quads {
        return Err(format!(
            "quadrant order mismatch: got {quads:?}, expected {expected_quads:?}"
        ));
    }

    let winding = signed_winding_rad(traj, cx, cy);
    let turns_f = f64::from(u32::try_from(expected_turns).expect("turns fit u32"));
    let expected_winding = if clockwise {
        -turns_f * TAU
    } else {
        turns_f * TAU
    };
    if (winding - expected_winding).abs() > 0.08 {
        return Err(format!(
            "winding mismatch: got {winding:.3} rad, expected {expected_winding:.3} rad"
        ));
    }
    Ok(())
}

fn compile_and_decode_circle_sbp(src: &str) -> DecodedTrajectory {
    let plan = compile_sbp("r032.sbp", src).expect("valid OpenSBP circle");
    let origin = Point3Mm {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    let steps = compile_plan_to_dry_run_steps(&plan, origin, Point3Mm::default(), 80.0, 30.0);
    let chunks = encode_dry_run_steps_offline([0, 0, 0], &steps, 100, 80.0, 30.0)
        .expect("encode offline chunks");

    // Skip the initial rapid positioning to (START_X, START_Y); reconstruct the cutting circle blocks.
    let circle_start = mm_to_steps(Point3Mm {
        x: START_X,
        y: START_Y,
        z: 0.0,
    });
    let mut all_samples = Vec::new();
    let mut total_step_events = 0_u32;
    let mut total_distance_mm = 0.0_f64;
    let mut total_duration_s = 0.0_f64;
    let mut bounds_min = Point3Mm {
        x: f64::INFINITY,
        y: f64::INFINITY,
        z: f64::INFINITY,
    };
    let mut bounds_max = Point3Mm {
        x: f64::NEG_INFINITY,
        y: f64::NEG_INFINITY,
        z: f64::NEG_INFINITY,
    };
    let mut ended_cleanly = true;

    for chunk in chunks.iter().skip(1) {
        let sub = reconstruct_trajectory_from_blocks(chunk.start_steps, &chunk.blocks)
            .expect("decode chunk");
        ended_cleanly &= sub.ended_cleanly;
        total_step_events += sub.total_step_events;
        total_distance_mm += sub.total_distance_mm;
        total_duration_s += sub.total_duration_s;
        bounds_min.x = bounds_min.x.min(sub.bounds_min_mm.x);
        bounds_min.y = bounds_min.y.min(sub.bounds_min_mm.y);
        bounds_min.z = bounds_min.z.min(sub.bounds_min_mm.z);
        bounds_max.x = bounds_max.x.max(sub.bounds_max_mm.x);
        bounds_max.y = bounds_max.y.max(sub.bounds_max_mm.y);
        bounds_max.z = bounds_max.z.max(sub.bounds_max_mm.z);
        if all_samples.is_empty() {
            all_samples.extend(sub.samples);
        } else {
            all_samples.extend(sub.samples.into_iter().skip(1));
        }
    }

    if all_samples.is_empty() {
        return reconstruct_trajectory_from_blocks(circle_start, &[]).expect("empty");
    }

    DecodedTrajectory {
        samples: all_samples,
        total_step_events,
        total_distance_mm,
        total_duration_s,
        bounds_min_mm: bounds_min,
        bounds_max_mm: bounds_max,
        ended_cleanly,
    }
}

fn sbp_single_cg(clockwise: bool) -> String {
    let dir = if clockwise { 1 } else { -1 };
    format!(
        "VD, , , 1\nSA\nMS,20,10\nJ2,{START_X:.3},{START_Y:.3}\nCG,,{START_X:.3},{START_Y:.3},{:.3},0,T,{dir}\n",
        -RADIUS
    )
}

fn sbp_two_half_arcs(clockwise: bool) -> String {
    let dir = if clockwise { 1 } else { -1 };
    let opp_x = CENTER_X - RADIUS;
    format!(
        "VD, , , 1\nSA\nMS,20,10\nJ2,{START_X:.3},{START_Y:.3}\n\
         CG,,{opp_x:.3},{START_Y:.3},{:.3},0,T,{dir}\n\
         CG,,{START_X:.3},{START_Y:.3},{RADIUS:.3},0,T,{dir}\n",
        -RADIUS
    )
}

fn sbp_60_chords(clockwise: bool) -> String {
    let mut s = format!("VD, , , 1\nSA\nMS,20,10\nJ2,{START_X:.3},{START_Y:.3}\n");
    for i in 1..=60 {
        let frac = f64::from(i) / 60.0;
        let angle = if clockwise { -TAU * frac } else { TAU * frac };
        let x = CENTER_X + RADIUS * angle.cos();
        let y = CENTER_Y + RADIUS * angle.sin();
        let _ = writeln!(s, "M2,{x:.4},{y:.4}");
    }
    s
}

#[test]
fn r032_compares_three_circle_encodings_in_both_directions() {
    // Sagitta of 60 chords on R=10 mm is R*(1 - cos(pi/60)) ≈ 0.0137 mm; plus ~1.5 XY step (~0.02 mm).
    let max_err_cg = 0.06;
    let max_err_chords = 0.06;

    for clockwise in [true, false] {
        let traj_cg = compile_and_decode_circle_sbp(&sbp_single_cg(clockwise));
        verify_decoded_circle(
            &traj_cg, CENTER_X, CENTER_Y, RADIUS, clockwise, 1, max_err_cg,
        )
        .unwrap_or_else(|e| panic!("single CG (cw={clockwise}) failed: {e}"));

        let traj_halves = compile_and_decode_circle_sbp(&sbp_two_half_arcs(clockwise));
        verify_decoded_circle(
            &traj_halves,
            CENTER_X,
            CENTER_Y,
            RADIUS,
            clockwise,
            1,
            max_err_cg,
        )
        .unwrap_or_else(|e| panic!("two half-arcs (cw={clockwise}) failed: {e}"));

        let traj_chords = compile_and_decode_circle_sbp(&sbp_60_chords(clockwise));
        verify_decoded_circle(
            &traj_chords,
            CENTER_X,
            CENTER_Y,
            RADIUS,
            clockwise,
            1,
            max_err_chords,
        )
        .unwrap_or_else(|e| panic!("60 chords (cw={clockwise}) failed: {e}"));
    }
}

#[test]
fn r032_zero_linear_move_emits_zero_displacement_and_empty_circle_fails() {
    let src = "VD, , , 1\nSA\nMS,20,10\nJ2,50,50\nM2,50,50\n";
    let plan = compile_sbp("zero-linear.sbp", src).expect("valid");
    let steps =
        compile_plan_to_dry_run_steps(&plan, Point3Mm::default(), Point3Mm::default(), 80.0, 30.0);
    let chunks = encode_dry_run_steps_offline([0, 0, 0], &steps, 100, 80.0, 30.0).expect("encode");
    // Only the initial J2 produces motion blocks; the zero-delta M2 produces zero blocks.
    assert_eq!(
        chunks.len(),
        1,
        "zero-length M2 must emit zero motion blocks"
    );

    // Negative check: an empty stream for a 10 mm circle MUST fail verification even though start == end.
    let start = mm_to_steps(Point3Mm {
        x: START_X,
        y: START_Y,
        z: 0.0,
    });
    let empty_traj = reconstruct_trajectory_from_blocks(start, &[]).expect("decode empty");
    let err = verify_decoded_circle(&empty_traj, CENTER_X, CENTER_Y, RADIUS, true, 1, 0.08)
        .expect_err("empty stream for R=10mm circle must fail verification");
    assert!(err.contains("empty step stream"));
}

#[test]
fn r032_two_successive_circles_and_mid_second_circle_pause_resume() {
    let src = format!(
        "VD, , , 1\nSA\nMS,20,10\nJ2,{START_X:.3},{START_Y:.3}\n\
         CG,,{START_X:.3},{START_Y:.3},{:.3},0,T,1\n\
         CG,,{START_X:.3},{START_Y:.3},{:.3},0,T,1\n",
        -RADIUS, -RADIUS
    );
    let plan = compile_sbp("two-circles.sbp", &src).expect("valid");
    let steps =
        compile_plan_to_dry_run_steps(&plan, Point3Mm::default(), Point3Mm::default(), 80.0, 30.0);
    let chunks = encode_dry_run_steps_offline([0, 0, 0], &steps, 100, 80.0, 30.0).expect("encode");

    // Chunk 0 = rapid J2, Chunk 1 = circle 1, Chunk 2 = circle 2 (distinct event_indices!).
    assert_eq!(chunks.len(), 3);
    assert_ne!(chunks[1].event_indices, chunks[2].event_indices);

    // Full two-turn trajectory check.
    let combined = compile_and_decode_circle_sbp(&src);
    verify_decoded_circle(&combined, CENTER_X, CENTER_Y, RADIUS, true, 2, 0.06)
        .expect("two successive circles must produce two distinct CW revolutions");

    // Simulate a pause midway through the second circle (~180° -> near (40, 50)).
    let second_chunk = &chunks[2];
    let second_traj =
        reconstruct_trajectory_from_blocks(second_chunk.start_steps, &second_chunk.blocks)
            .expect("decode circle 2");
    let mid_idx = second_traj.samples.len() / 2;
    let paused_sample = second_traj.samples[mid_idx];

    // Confirm event provenance on the paused block inside circle 2.
    let paused_block_idx = second_chunk.blocks.len() / 2;
    assert_eq!(
        second_chunk.block_event_indices[paused_block_idx], second_chunk.event_indices[0],
        "event_index of the second circle must be preserved at interruption"
    );

    // Compute angle covered before pause.
    let mid_u32 = u32::try_from(mid_idx).expect("mid_idx fits u32");
    let first_half = DecodedTrajectory {
        samples: second_traj.samples[..=mid_idx].to_vec(),
        total_step_events: mid_u32,
        total_distance_mm: 0.0,
        total_duration_s: 0.0,
        bounds_min_mm: second_traj.bounds_min_mm,
        bounds_max_mm: second_traj.bounds_max_mm,
        ended_cleanly: true,
    };
    let angle_before = signed_winding_rad(&first_half, CENTER_X, CENTER_Y);

    // Resume from paused_sample to finish circle 2 once and only once.
    let remainder_blocks = encode_arc_remainder_after_pause(
        paused_sample.steps,
        Point3Mm {
            x: START_X,
            y: START_Y,
            z: 0.0,
        },
        (CENTER_X, CENTER_Y),
        true,
        20.0,
        mid_u32,
    )
    .expect("encode remainder");
    assert!(!remainder_blocks.is_empty());

    let remainder_traj = reconstruct_trajectory_from_blocks(paused_sample.steps, &remainder_blocks)
        .expect("decode remainder");
    let angle_after = signed_winding_rad(&remainder_traj, CENTER_X, CENTER_Y);

    // Both halves sweep clockwise (negative) and together sum to exactly one revolution (-2π).
    assert!(
        angle_before < -2.5 && angle_before > -3.8,
        "before={angle_before}"
    );
    assert!(
        angle_after < -2.5 && angle_after > -3.8,
        "after={angle_after}"
    );
    assert!(
        ((angle_before + angle_after) - (-TAU)).abs() < 0.08,
        "combined sweep must cover the second circle once: before={angle_before}, after={angle_after}"
    );
    let end_steps = mm_to_steps(Point3Mm {
        x: START_X,
        y: START_Y,
        z: 0.0,
    });
    assert_eq!(remainder_traj.samples.last().unwrap().steps, end_steps);

    // Calling remainder again once already back at endpoint must emit zero blocks (no spurious 3rd turn).
    let after_done = encode_arc_remainder_after_pause(
        end_steps,
        Point3Mm {
            x: START_X,
            y: START_Y,
            z: 0.0,
        },
        (CENTER_X, CENTER_Y),
        true,
        20.0,
        second_traj.total_step_events,
    )
    .expect("completed arc remainder");
    assert!(after_done.is_empty(), "completed circle must not re-run");
}
