//! Offline verification suite for `R-033` (planned feed map & chip load),
//! `R-034` (contour tolerance & corner fidelity), and `R-035` (look-ahead & per-axis dynamics).

use fabsbp_core::{ExecutionLifecycle, Point3Mm, ZEstablishmentMethod, ZReferenceSurface};
use fabsbp_daemon::engine::{EngineError, SimulationEngine};
use fabsbp_daemon::live_bridge::{build_live_dry_run_job, compile_plan_to_dry_run_steps};
use fabsbp_daemon::preview::build_job_preview;
use fabsbp_daemon::sim_bridge::SimSession;
use fabsbp_journal::load_journal;
use fabsbp_profile::parse_profile_toml;
use fabsbp_protocol::live_dry_run::{
    encode_dry_run_steps_offline, encode_live_dry_run_job_offline,
    reconstruct_trajectory_from_blocks,
};
use fabsbp_protocol::motion_planner::{
    chip_load_mm_per_tooth, compare_motion_plans, encode_planned_motion_to_blocks,
    measure_max_contour_deviation_mm, min_resolvable_contour_tolerance_mm, plan_motion_steps,
    reference_primitives_from_steps, validate_contour_config, AxisDynamics, ContourConfig,
    ContourMode, PlannedMoveKind, RampProfile, SlowdownCause,
};
use fabsbp_protocol::stepgen::{mm_to_steps, STEPS_PER_MM_XY};
use fabsbp_sbp::{compile_sbp, estimate_plan_timeline, TimingAssumptions};
use std::fmt::Write as _;
use std::path::PathBuf;

fn load_atelier_profile() -> fabsbp_profile::MachineProfile {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("profiles/shopbot-prs-atelier.toml");
    let raw = std::fs::read_to_string(path).expect("read atelier profile");
    parse_profile_toml(&raw).expect("valid atelier profile")
}

// ---------------------------------------------------------------------------
// R-033 — Carte des avances prévues et avance par dent
// ---------------------------------------------------------------------------

#[test]
fn r033_chip_load_calculation_and_invalid_inputs() {
    let cl_2400 = chip_load_mm_per_tooth(Some(2400.0), Some(12_000.0), Some(2)).unwrap();
    assert!((cl_2400 - 0.10).abs() < 1e-9, "got {cl_2400}");

    let cl_1200 = chip_load_mm_per_tooth(Some(1200.0), Some(12_000.0), Some(2)).unwrap();
    assert!((cl_1200 - 0.05).abs() < 1e-9, "got {cl_1200}");

    assert_eq!(chip_load_mm_per_tooth(Some(2400.0), None, Some(2)), None);
    assert_eq!(
        chip_load_mm_per_tooth(Some(2400.0), Some(0.0), Some(2)),
        None
    );
    assert_eq!(
        chip_load_mm_per_tooth(Some(2400.0), Some(-5000.0), Some(2)),
        None
    );
    assert_eq!(
        chip_load_mm_per_tooth(Some(2400.0), Some(12_000.0), None),
        None
    );
    assert_eq!(
        chip_load_mm_per_tooth(Some(2400.0), Some(12_000.0), Some(0)),
        None
    );
    assert_eq!(chip_load_mm_per_tooth(None, Some(12_000.0), Some(2)), None);
    assert_eq!(
        chip_load_mm_per_tooth(Some(f64::NAN), Some(12_000.0), Some(2)),
        None
    );
}

#[test]
fn r033_feed_map_reports_source_lines_causes_and_invalidates_on_override_or_profile() {
    let src = "\
VD, , , 1
SA
TR, 12000
MS, 60, 15
J2, 10, 10
M2, 80, 10
M2, 80, 50
CG, , 74, 56, -6, 0, T, -1
PAUSE \"Contrôle\"
M2, 20, 56
";
    let plan = compile_sbp("r033-witness.sbp", src).expect("valid");
    let timeline = estimate_plan_timeline(&plan, TimingAssumptions::default());
    let profile = load_atelier_profile();

    let preview_100 = build_job_preview(
        &plan,
        &timeline,
        Some("r033-witness.sbp".to_owned()),
        &profile,
        100,
        &ContourConfig::default(),
    );

    assert_eq!(preview_100.feed_map_profile_id, profile.id);
    assert_eq!(preview_100.feed_map_profile_revision, profile.revision);
    assert_eq!(preview_100.feed_map_override_pct, 100);
    assert_eq!(preview_100.spindle_rpm_programmed, Some(12_000));

    // Must distinguish rapids, cuts, and pauses with valid source lines.
    assert!(preview_100
        .segments
        .iter()
        .any(|s| s.kind == PlannedMoveKind::Rapid));
    assert!(preview_100
        .segments
        .iter()
        .any(|s| s.kind == PlannedMoveKind::Cut));
    let pause_seg = preview_100
        .segments
        .iter()
        .find(|s| s.kind == PlannedMoveKind::Pause)
        .expect("pause segment must be present");
    assert_eq!(pause_seg.source_line, 9);
    assert_eq!(pause_seg.slowdown_cause, SlowdownCause::ProgrammedStop);
    assert_eq!(pause_seg.planned_feed_mm_min, None);

    // The small R=6 mm arc must register a slowdown with an explicit cause (not Undetermined).
    let arc_segs: Vec<_> = preview_100
        .segments
        .iter()
        .filter(|s| s.source_line == 8 && s.kind == PlannedMoveKind::Cut)
        .collect();
    assert!(!arc_segs.is_empty());
    assert!(
        arc_segs
            .iter()
            .any(|s| s.slowdown_cause != SlowdownCause::None
                && s.slowdown_cause != SlowdownCause::Undetermined),
        "small arc slowdown must report a known cause: {arc_segs:?}"
    );

    // Changing feed override in SimSession invalidates and updates the previous preview.
    let tmp_dir = std::env::temp_dir().join(format!("fabsbp-r033-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&tmp_dir);
    let sbp_path = tmp_dir.join("r033-witness.sbp");
    std::fs::write(&sbp_path, src).expect("write fixture");

    let mut session = SimSession::new();
    session.journals_dir = tmp_dir.clone();
    let p1 = session
        .load_sbp_file(sbp_path.to_str().unwrap())
        .expect("load fixture");
    let rev1 = session.preview_revision;
    assert_eq!(p1.feed_map_override_pct, 100);

    session.set_feed_override(50).expect("set override 50%");
    let rev2 = session.preview_revision;
    assert!(
        rev2 > rev1,
        "preview revision must increment on feed override change"
    );
    let p2 = session.preview.as_ref().expect("updated preview");
    assert_eq!(p2.feed_map_override_pct, 50);

    let cut_feed_100 = p1
        .segments
        .iter()
        .find(|s| s.source_line == 6)
        .and_then(|s| s.planned_feed_mm_min)
        .unwrap();
    let cut_feed_50 = p2
        .segments
        .iter()
        .find(|s| s.source_line == 6)
        .and_then(|s| s.planned_feed_mm_min)
        .unwrap();
    assert!(
        cut_feed_50 < cut_feed_100 * 0.75,
        "50% override must lower planned feed: 100%={cut_feed_100}, 50%={cut_feed_50}"
    );

    let _ = std::fs::remove_dir_all(&tmp_dir);
}

// ---------------------------------------------------------------------------
// R-034 — Tolérance de contour et fidélité des angles
// ---------------------------------------------------------------------------

#[test]
#[allow(clippy::too_many_lines)]
fn r034_exact_stop_blended_tolerances_pause_preservation_and_legacy_equivalence() {
    // Geometry with right-angle corner (50, 10), tangent line-to-arc, and small R=6mm circle.
    let src = "\
VD, , , 1
SA
MS, 30, 15
J2, 10, 10
M2, 50, 10
M2, 50, 50
CG, , 44, 56, -6, 0, T, -1
M2, 20, 56
";
    let plan = compile_sbp("r034-corner-arc.sbp", src).expect("valid");
    let steps =
        compile_plan_to_dry_run_steps(&plan, Point3Mm::default(), Point3Mm::default(), 80.0, 30.0);
    let dyn_default = AxisDynamics::default();

    // 1. Legacy mode reproduces the exact historical V2xx block stream bit-for-bit.
    let legacy_cfg = ContourConfig {
        mode: ContourMode::Legacy,
        arc_chord_tolerance_mm: 0.02,
        envelope_mm: Some([600.0, 1200.0, 152.4]),
    };
    let (_, legacy_blocks) =
        encode_planned_motion_to_blocks([0, 0, 0], &steps, 100, &dyn_default, &legacy_cfg)
            .expect("legacy encode");
    let direct_chunks =
        encode_dry_run_steps_offline([0, 0, 0], &steps, 100, 80.0, 30.0).expect("direct");
    let direct_blocks: Vec<Vec<u8>> = direct_chunks.into_iter().flat_map(|c| c.blocks).collect();
    assert_eq!(
        legacy_blocks, direct_blocks,
        "Legacy contour setting must reproduce historical reference blocks identically"
    );

    // 2. ExactStop visits the programmed right-angle vertex (50, 10) within 1 XY step.
    let exact_cfg = ContourConfig {
        mode: ContourMode::ExactStop,
        arc_chord_tolerance_mm: 0.02,
        envelope_mm: Some([600.0, 1200.0, 152.4]),
    };
    let (_, exact_blocks) =
        encode_planned_motion_to_blocks([0, 0, 0], &steps, 100, &dyn_default, &exact_cfg)
            .expect("exact encode");
    let exact_traj = reconstruct_trajectory_from_blocks([0, 0, 0], &exact_blocks).expect("decode");
    let vertex = mm_to_steps(Point3Mm {
        x: 50.0,
        y: 10.0,
        z: 0.0,
    });
    let min_vertex_err_steps = exact_traj
        .samples
        .iter()
        .map(|s| {
            (s.steps[0] - vertex[0])
                .abs()
                .max((s.steps[1] - vertex[1]).abs())
        })
        .min()
        .unwrap();
    assert!(
        min_vertex_err_steps <= 1,
        "ExactStop must visit programmed vertex within 1 step (got {min_vertex_err_steps})"
    );

    // 3. Two achievable blend tolerances (0.05 mm and 0.25 mm) strictly respect their maximum deviation.
    // Drop the initial rapid when computing reference cutting primitives, start at (10, 10).
    let cut_only_steps = &steps[1..];
    let start_cut = mm_to_steps(Point3Mm {
        x: 10.0,
        y: 10.0,
        z: 0.0,
    });
    let ref_prims = reference_primitives_from_steps(
        Point3Mm {
            x: 10.0,
            y: 10.0,
            z: 0.0,
        },
        cut_only_steps,
    );

    for tol_mm in [0.05_f64, 0.25_f64] {
        let cfg = ContourConfig {
            mode: ContourMode::Blended {
                max_deviation_mm: tol_mm,
            },
            arc_chord_tolerance_mm: 0.02,
            envelope_mm: Some([600.0, 1200.0, 152.4]),
        };
        assert!(validate_contour_config(&cfg, None).is_empty());
        let (_, bl_blocks) =
            encode_planned_motion_to_blocks(start_cut, cut_only_steps, 100, &dyn_default, &cfg)
                .expect("blended encode");
        let bl_traj = reconstruct_trajectory_from_blocks(start_cut, &bl_blocks).expect("decode");
        let max_dev = measure_max_contour_deviation_mm(&bl_traj, &ref_prims);
        assert!(
            max_dev <= tol_mm + (1.0 / STEPS_PER_MM_XY),
            "total encoded deviation {max_dev:.4} mm exceeded tolerance {tol_mm:.4} mm"
        );
    }

    // 4. Impossible tolerance (< step resolution) and out-of-envelope bounds are flagged pre-execution.
    let impossible_cfg = ContourConfig {
        mode: ContourMode::Blended {
            max_deviation_mm: min_resolvable_contour_tolerance_mm() * 0.25,
        },
        arc_chord_tolerance_mm: 0.001,
        envelope_mm: Some([600.0, 1200.0, 152.4]),
    };
    let warnings = validate_contour_config(
        &impossible_cfg,
        Some((
            Point3Mm {
                x: -5.0,
                y: 0.0,
                z: 0.0,
            },
            Point3Mm {
                x: 650.0,
                y: 100.0,
                z: 0.0,
            },
        )),
    );
    assert!(
        warnings.len() >= 3,
        "must flag arc tol, blend tol, and envelope violation: {warnings:?}"
    );

    // 5. A PAUSE placed right at the corner vertex preserves exact vertex position and stop even in Blended mode.
    let pause_src = "\
VD, , , 1
SA
MS, 30, 15
J2, 10, 10
M2, 50, 10
PAUSE \"Vérif sommet\"
M2, 50, 50
";
    let pause_plan = compile_sbp("r034-pause-corner.sbp", pause_src).expect("valid");
    let pause_steps = compile_plan_to_dry_run_steps(
        &pause_plan,
        Point3Mm::default(),
        Point3Mm::default(),
        80.0,
        30.0,
    );
    let blend_cfg = ContourConfig {
        mode: ContourMode::Blended {
            max_deviation_mm: 0.5,
        },
        arc_chord_tolerance_mm: 0.02,
        envelope_mm: Some([600.0, 1200.0, 152.4]),
    };
    let pause_planned = plan_motion_steps(
        Point3Mm::default(),
        &pause_steps,
        100,
        &dyn_default,
        &blend_cfg,
    );
    let pause_idx = pause_planned
        .segments
        .iter()
        .position(|s| s.kind == PlannedMoveKind::Pause)
        .expect("pause preserved");
    let seg_before = &pause_planned.segments[pause_idx - 1];
    assert!((seg_before.end_mm.x - 50.0).abs() < 0.02);
    assert!((seg_before.end_mm.y - 10.0).abs() < 0.02);
    assert_eq!(
        pause_planned.segments[pause_idx].slowdown_cause,
        SlowdownCause::ProgrammedStop
    );
    assert!(seg_before.exit_feed_mm_min <= 4.0 * 60.0 + 1.0);
}

// ---------------------------------------------------------------------------
// R-035 — Anticipation des trajectoires et dynamique par axe
// ---------------------------------------------------------------------------

#[test]
#[allow(clippy::too_many_lines)]
fn r035_profile_backwards_compatibility_and_per_axis_kinematics_limits() {
    // Legacy profile without per-axis max_feed_* / max_accel_* fields must still deserialize cleanly.
    let legacy_toml = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("profiles/shopbot-prs-atelier.toml"),
    )
    .expect("read profile");
    let stripped: String = legacy_toml
        .lines()
        .filter(|l| {
            !l.starts_with("max_feed_")
                && !l.starts_with("max_accel_")
                && !l.starts_with("max_jerk_")
        })
        .collect::<Vec<_>>()
        .join("\n");
    let legacy_prof = parse_profile_toml(&stripped).expect("legacy profile compatibility");
    let legacy_kin = legacy_prof
        .capabilities
        .motion_limits
        .resolved_axis_kinematics();
    assert!((legacy_kin.max_accel_mm_s2[0] - 320.0).abs() < 1e-6);
    assert!((legacy_kin.max_accel_mm_s2[2] - 200.0).abs() < 1e-6);

    // Explicit per-axis limits: diagonal XYZ + two different radii (R=5 vs R=30) + tangent line-arc.
    let dynamics = AxisDynamics {
        max_speed_mm_s: [50.0, 40.0, 15.0],
        max_accel_mm_s2: [300.0, 220.0, 120.0],
        ramp_profile: RampProfile::Trapezoidal,
    };

    // Diagonal XYZ move requesting 100 mm/s: Z axis (15 mm/s) must bound the entire diagonal!
    let diag_src = "VD, , , 1\nSA\nMS, 100, 100\nM3, 30, 30, -30\n";
    let diag_plan = compile_sbp("diag.sbp", diag_src).expect("valid");
    let diag_steps = compile_plan_to_dry_run_steps(
        &diag_plan,
        Point3Mm::default(),
        Point3Mm::default(),
        100.0,
        100.0,
    );
    let diag_motion = plan_motion_steps(
        Point3Mm::default(),
        &diag_steps,
        100,
        &dynamics,
        &ContourConfig::default(),
    );
    for k in 0..3 {
        assert!(
            diag_motion.max_axis_speed_mm_s[k] <= dynamics.max_speed_mm_s[k] + 1e-3,
            "axis {k} speed exceeded limit: {} > {}",
            diag_motion.max_axis_speed_mm_s[k],
            dynamics.max_speed_mm_s[k]
        );
        assert!(
            diag_motion.max_axis_accel_mm_s2[k] <= dynamics.max_accel_mm_s2[k] + 1e-3,
            "axis {k} accel exceeded limit: {} > {}",
            diag_motion.max_axis_accel_mm_s2[k],
            dynamics.max_accel_mm_s2[k]
        );
    }
    assert_eq!(
        diag_motion.segments[0].slowdown_cause,
        SlowdownCause::AxisCeiling
    );

    // Two radii (R=5 mm vs R=30 mm) and tangent line-arc continuity:
    let small_r_src =
        "VD, , , 1\nSA\nMS, 50, 15\nJ2, 10, 10\nM2, 40, 10\nCG, , 45, 15, 0, 5, T, -1\n";
    let large_r_src =
        "VD, , , 1\nSA\nMS, 50, 15\nJ2, 10, 10\nM2, 40, 10\nCG, , 70, 40, 0, 30, T, -1\n";
    let plan_s = compile_sbp("r5.sbp", small_r_src).expect("valid");
    let plan_l = compile_sbp("r30.sbp", large_r_src).expect("valid");
    let steps_s = compile_plan_to_dry_run_steps(
        &plan_s,
        Point3Mm::default(),
        Point3Mm::default(),
        80.0,
        30.0,
    );
    let steps_l = compile_plan_to_dry_run_steps(
        &plan_l,
        Point3Mm::default(),
        Point3Mm::default(),
        80.0,
        30.0,
    );
    let mot_s = plan_motion_steps(
        Point3Mm::default(),
        &steps_s,
        100,
        &dynamics,
        &ContourConfig::default(),
    );
    let mot_l = plan_motion_steps(
        Point3Mm::default(),
        &steps_l,
        100,
        &dynamics,
        &ContourConfig::default(),
    );

    let arc_feed_s = mot_s.segments.last().unwrap().cruise_feed_mm_min;
    let arc_feed_l = mot_l.segments.last().unwrap().cruise_feed_mm_min;
    assert!(
        arc_feed_s < arc_feed_l,
        "smaller radius must have lower centripetal-limited feed: R5={arc_feed_s}, R30={arc_feed_l}"
    );
    // Tangent line-arc junction must NOT drop to start speed (v_start = 3.5 mm/s = 210 mm/min).
    let line_end_l = mot_l
        .segments
        .iter()
        .find(|s| s.source_line == 5)
        .unwrap()
        .exit_feed_mm_min;
    assert!(
        line_end_l > 1200.0,
        "tangent line-arc junction must maintain continuous speed, got {line_end_l} mm/min"
    );
}

#[test]
#[allow(clippy::too_many_lines)]
fn r035_collinear_180_vs_181_has_no_batch_boundary_drop_and_pause_stops_at_boundary() {
    let make_collinear = |n: u32, pause_at: Option<u32>| -> String {
        let mut s = String::from("VD, , , 1\nSA\nMS, 40, 15\nJ2, 0, 10\n");
        let step_mm = 180.0 / f64::from(n);
        for i in 1..=n {
            let _ = writeln!(s, "M2, {:.4}, 10", step_mm * f64::from(i));
            if pause_at == Some(i) {
                s.push_str("PAUSE \"Frontière lot\"\n");
            }
        }
        s
    };

    let dyn_cfg = AxisDynamics::default();
    let contour = ContourConfig::default();

    let p180 = compile_sbp("c180.sbp", &make_collinear(180, None)).expect("180");
    let p181 = compile_sbp("c181.sbp", &make_collinear(181, None)).expect("181");
    let p200 = compile_sbp("c200.sbp", &make_collinear(200, None)).expect("200");
    let p_pause = compile_sbp("c200-pause.sbp", &make_collinear(200, Some(180))).expect("pause");

    let s180 =
        compile_plan_to_dry_run_steps(&p180, Point3Mm::default(), Point3Mm::default(), 80.0, 30.0);
    let s181 =
        compile_plan_to_dry_run_steps(&p181, Point3Mm::default(), Point3Mm::default(), 80.0, 30.0);
    let s200 =
        compile_plan_to_dry_run_steps(&p200, Point3Mm::default(), Point3Mm::default(), 80.0, 30.0);
    let s_pause = compile_plan_to_dry_run_steps(
        &p_pause,
        Point3Mm::default(),
        Point3Mm::default(),
        80.0,
        30.0,
    );

    let m180 = plan_motion_steps(Point3Mm::default(), &s180, 100, &dyn_cfg, &contour);
    let m181 = plan_motion_steps(Point3Mm::default(), &s181, 100, &dyn_cfg, &contour);
    let m200 = plan_motion_steps(Point3Mm::default(), &s200, 100, &dyn_cfg, &contour);
    let m_pause = plan_motion_steps(Point3Mm::default(), &s_pause, 100, &dyn_cfg, &contour);

    // Offline V2xx chunking must keep 180 AND 181 collinear segments in ONE continuous cut stream.
    let chunks_180 =
        encode_dry_run_steps_offline([0, 0, 0], &s180, 100, 80.0, 30.0).expect("chunks 180");
    let chunks_181 =
        encode_dry_run_steps_offline([0, 0, 0], &s181, 100, 80.0, 30.0).expect("chunks 181");
    assert_eq!(chunks_180.len(), 2, "rapid + 1 continuous 180-seg stream");
    assert_eq!(
        chunks_181.len(),
        2,
        "rapid + 1 continuous 181-seg stream (no batch split!)"
    );

    // Equivalent 180 and 181 segment paths over 180 mm have matching total duration and identical cruise.
    assert!(
        (m180.total_duration_s - m181.total_duration_s).abs() < 0.02,
        "equivalent 180 and 181 segment paths must have matching durations: {} vs {}",
        m180.total_duration_s,
        m181.total_duration_s
    );
    let min_junc_180 = m180.min_junction_feed_mm_min.unwrap();
    let min_junc_181 = m181.min_junction_feed_mm_min.unwrap();
    assert!(
        (min_junc_180 - min_junc_181).abs() < 80.0,
        "181 segments must not add a batch-boundary junction drop: 180={min_junc_180}, 181={min_junc_181}"
    );

    // On a 200-segment collinear move, segment index 180 (well before final braking) stays at full cruise (2400 mm/min).
    let mid_feed_200 = m200.segments[100].local_planned_feed_mm_min.unwrap();
    let boundary_feed_200 = m200.segments[180].exit_feed_mm_min;
    assert!(
        (boundary_feed_200 - mid_feed_200).abs() < 10.0,
        "segment 180 boundary must stay at full cruise: mid={mid_feed_200}, seg180={boundary_feed_200}"
    );

    // Adding a PAUSE right at segment 180 MUST force braking and exact stop at that position.
    let pause_idx = m_pause
        .segments
        .iter()
        .position(|s| s.kind == PlannedMoveKind::Pause)
        .expect("pause present");
    let before_pause = &m_pause.segments[pause_idx - 1];
    assert!(
        before_pause.exit_feed_mm_min <= 4.0 * 60.0 + 1.0,
        "pause at boundary must trigger full braking, got {} mm/min",
        before_pause.exit_feed_mm_min
    );

    // Isolated S-curve comparison with all other settings fixed.
    let s_curve_dyn = AxisDynamics {
        ramp_profile: RampProfile::SCurve {
            max_jerk_mm_s3: 2400.0,
        },
        ..dyn_cfg
    };
    let comp = compare_motion_plans(
        [0, 0, 0],
        &s181,
        100,
        &[
            ("legacy", dyn_cfg, ContourConfig::default()),
            (
                "trapezoidal_exact",
                dyn_cfg,
                ContourConfig {
                    mode: ContourMode::ExactStop,
                    ..contour
                },
            ),
            (
                "s_curve_exact",
                s_curve_dyn,
                ContourConfig {
                    mode: ContourMode::ExactStop,
                    ..contour
                },
            ),
        ],
    )
    .expect("plan comparison");
    assert_eq!(comp.len(), 3);
    assert!(
        comp[2].planned_duration_s >= comp[1].planned_duration_s,
        "jerk-limited S-curve ramp must take >= trapezoidal duration on identical geometry"
    );
}

#[test]
fn r033_multiple_tr_spindle_commands_track_modal_rpm_per_segment() {
    let src = "\
VD, , , 1
SA
MS, 40, 15
J2, 10, 10
TR, 12000
M2, 60, 10
TR, 6000
M2, 60, 60
";
    let plan = compile_sbp("r033-multi-tr.sbp", src).expect("valid");
    let timeline = estimate_plan_timeline(&plan, TimingAssumptions::default());
    let profile = load_atelier_profile();
    let preview = build_job_preview(
        &plan,
        &timeline,
        Some("r033-multi-tr.sbp".to_owned()),
        &profile,
        100,
        &ContourConfig::default(),
    );

    let seg1 = preview
        .segments
        .iter()
        .find(|s| s.source_line == 6)
        .expect("segment after TR 12000");
    let seg2 = preview
        .segments
        .iter()
        .find(|s| s.source_line == 8)
        .expect("segment after TR 6000");

    assert_eq!(preview.segments.first().unwrap().programmed_rpm, None);
    assert_eq!(seg1.programmed_rpm, Some(12_000));
    assert_eq!(seg2.programmed_rpm, Some(6_000));

    let cl1 =
        chip_load_mm_per_tooth(Some(2400.0), seg1.programmed_rpm.map(f64::from), Some(2)).unwrap();
    let cl2 =
        chip_load_mm_per_tooth(Some(2400.0), seg2.programmed_rpm.map(f64::from), Some(2)).unwrap();
    assert!((cl1 - 0.10).abs() < 1e-9);
    assert!((cl2 - 0.20).abs() < 1e-9);
}

#[test]
fn r034_preview_journal_and_live_v2xx_job_share_identical_blended_contour() {
    let src = "\
VD, , , 1
SA
MS, 30, 15
J2, 10, 10
M2, 50, 10
M2, 50, 50
";
    let plan = compile_sbp("r034-unified.sbp", src).expect("valid");
    let timeline = estimate_plan_timeline(&plan, TimingAssumptions::default());
    let profile = load_atelier_profile();
    let blend_cfg = ContourConfig {
        mode: ContourMode::Blended {
            max_deviation_mm: 0.5,
        },
        arc_chord_tolerance_mm: 0.02,
        envelope_mm: Some([600.0, 1200.0, 152.4]),
    };

    // 1. Preview distance to right-angle vertex (50, 10).
    let preview = build_job_preview(
        &plan,
        &timeline,
        Some("r034-unified.sbp".to_owned()),
        &profile,
        100,
        &blend_cfg,
    );
    let preview_corner_dist = preview
        .segments
        .iter()
        .filter(|s| s.kind == PlannedMoveKind::Cut)
        .map(|s| {
            let d0 = (f64::from(s.x0) - 50.0).hypot(f64::from(s.y0) - 10.0);
            let d1 = (f64::from(s.x1) - 50.0).hypot(f64::from(s.y1) - 10.0);
            d0.min(d1)
        })
        .fold(f64::INFINITY, f64::min);

    // 2. Live V2xx job built with the EXACT same `blend_cfg` and decoded offline from 192 B blocks.
    let live_job = build_live_dry_run_job(
        42,
        &plan,
        Some(&timeline),
        &profile,
        Point3Mm::default(),
        Point3Mm::default(),
        0.0,
        blend_cfg,
    )
    .expect("build live job");
    let chunks =
        encode_live_dry_run_job_offline([0, 0, 0], &live_job, 100).expect("encode live job");
    assert_eq!(chunks.len(), 2, "rapid and cut have separate streams");
    let cut = &chunks[1];
    let live_traj =
        reconstruct_trajectory_from_blocks(cut.start_steps, &cut.blocks).expect("decode");
    let live_corner_dist = live_traj
        .samples
        .iter()
        .map(|s| (s.position_mm.x - 50.0).hypot(s.position_mm.y - 10.0))
        .fold(f64::INFINITY, f64::min);

    assert!(
        preview_corner_dist > 0.35 && preview_corner_dist <= 0.51,
        "preview must blend corner (~0.49 mm): got {preview_corner_dist:.4} mm"
    );
    assert!(
        (live_corner_dist - preview_corner_dist).abs() < 0.03,
        "live V2xx encoded trajectory must match preview blend: preview={preview_corner_dist:.4}, live={live_corner_dist:.4}"
    );

    // 3. Durable journal records the active contour mode & tolerance (not hardcoded legacy).
    let tmp_dir = std::env::temp_dir().join(format!("fabsbp-r034-jnl-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&tmp_dir);
    let sbp_path = tmp_dir.join("r034-unified.sbp");
    std::fs::write(&sbp_path, src).expect("write fixture");

    let mut session = SimSession::new();
    session.journals_dir = tmp_dir.clone();
    session
        .load_sbp_file(sbp_path.to_str().unwrap())
        .expect("load");
    session
        .set_contour_config("blended", Some(0.5), Some(0.02))
        .expect("set contour");
    let active_path = session.journal_path.clone();
    let revision = session.preview_revision;
    // A failed journal creation must preserve the identity, preview and settings together.
    session.journals_dir = sbp_path.clone();
    assert!(session
        .set_contour_config("exact_stop", None, None)
        .is_err());
    assert_eq!(session.journal_path, active_path);
    assert_eq!(session.preview_revision, revision);
    assert_eq!(session.contour_config.mode, blend_cfg.mode);
    let summary = load_journal(&session.journal_path).expect("load durable journal");
    assert_eq!(summary.identity.contour_mode.as_deref(), Some("blended"));
    assert_eq!(summary.identity.contour_tolerance_um, Some(500));
    assert_eq!(summary.identity.arc_chord_tolerance_um, Some(20));
    let mut different = summary.identity.clone();
    different.arc_chord_tolerance_um = Some(50);
    assert!(fabsbp_journal::verify_job_identity(&summary.identity, &different).is_err());

    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn r040_simulation_requires_a_confirmed_pause_to_resume() {
    let src = "\
VD, , , 1
SA
MS, 30, 15
J2, 10, 10
M2, 50, 10
M2, 50, 50
M2, 10, 50
";
    let plan = compile_sbp("r040-pause.sbp", src).expect("valid");
    let profile = load_atelier_profile();
    let mut engine = SimulationEngine::new(profile);
    engine.simulate_machine_homing_xy();
    engine.set_work_origin_xy(Point3Mm {
        x: 10.0,
        y: 10.0,
        z: 0.0,
    });
    engine.set_z_reference(
        ZReferenceSurface::Spoilboard,
        ZEstablishmentMethod::MotorizedZPlate,
    );
    engine.confirm_tool_and_fixture();
    engine.load_job("r040-pause", plan, None).expect("load");
    engine.start_job(None).expect("start");

    assert!(matches!(
        engine.resume_job(),
        Err(EngineError::InvalidTransition {
            lifecycle: ExecutionLifecycle::Running,
            ..
        })
    ));
    // The fake controller drains synchronously inside request_pause.
    engine
        .request_pause()
        .expect("drain and confirm simulated pause");
    assert_eq!(
        engine.telemetry().lifecycle,
        ExecutionLifecycle::PauseConfirmed
    );
    assert!(matches!(
        engine.start_job(None),
        Err(EngineError::InvalidTransition {
            lifecycle: ExecutionLifecycle::PauseConfirmed,
            ..
        })
    ));
    engine
        .resume_job()
        .expect("resume allowed once pause is confirmed");
    assert_eq!(engine.telemetry().lifecycle, ExecutionLifecycle::Running);
}

#[test]
fn preview_feed_matches_decoded_timers_and_respects_output_and_pause_boundaries() {
    use fabsbp_profile::MeasuredValue;
    let source =
        "VD, , , 1\nSA\nMS, 50, 20\nM2, 60, 0\nTR, 12000\nM2, 60, 60\nPAUSE 1\nM2, 0, 60\n";
    let plan = compile_sbp("feed-timers.sbp", source).unwrap();
    let timeline = estimate_plan_timeline(&plan, TimingAssumptions::default());
    for (mode, custom_axis) in [
        (ContourMode::Legacy, false),
        (ContourMode::Legacy, true),
        (ContourMode::ExactStop, false),
        (
            ContourMode::Blended {
                max_deviation_mm: 0.1,
            },
            false,
        ),
    ] {
        let config = ContourConfig {
            mode,
            ..ContourConfig::default()
        };
        let mut profile = load_atelier_profile();
        if custom_axis {
            profile.capabilities.motion_limits.max_feed_y_mm_min =
                Some(MeasuredValue::Confirmed { value: 1200.0 });
        }
        let preview = build_job_preview(&plan, &timeline, None, &profile, 75, &config);
        let job = build_live_dry_run_job(
            1,
            &plan,
            Some(&timeline),
            &profile,
            Point3Mm::default(),
            Point3Mm::default(),
            0.0,
            config,
        )
        .unwrap();
        let chunks = encode_live_dry_run_job_offline([0; 3], &job, 75).unwrap();
        assert_eq!(chunks.len(), 3, "TR and PAUSE each terminate a stream");
        for (chunk, line) in chunks.iter().zip([4, 6, 8]) {
            let seg = preview
                .segments
                .iter()
                .find(|s| s.source_line == line)
                .unwrap();
            assert_eq!(seg.programmed_feed_mm_min, Some(3000.0));
            let trajectory =
                reconstruct_trajectory_from_blocks(chunk.start_steps, &chunk.blocks).unwrap();
            let wire_feed = 60.0 * trajectory.total_distance_mm / trajectory.total_duration_s;
            let planned = seg.planned_feed_mm_min.unwrap();
            assert!(
                (planned - wire_feed).abs() < 0.01 * planned,
                "mode={mode:?}, line={line}, preview={planned}, wire={wire_feed}"
            );
            if custom_axis && line == 6 {
                assert!(wire_feed <= 1200.0);
            }
        }
    }
}

#[test]
fn historical_line_circle_and_pause_keep_reference_bytes() {
    use fabsbp_protocol::live_dry_run::LiveDryRunStep;
    use fabsbp_protocol::stepgen::steps_to_mm;
    let line = |event_index, target_steps, is_rapid| LiveDryRunStep::Linear {
        event_index,
        source_line: event_index + 1,
        target_steps,
        feed_mm_s: 43.0,
        is_rapid,
    };
    let steps = [
        line(0, [100, 200, 30], true),
        line(1, [500, 300, 30], false),
        line(2, [900, 388, 30], false),
        LiveDryRunStep::Arc {
            event_index: 3,
            source_line: 4,
            target_machine_mm: steps_to_mm([900, 388, 30]),
            center_offset_xy_mm: (-3.0, 0.0),
            clockwise: false,
            feed_mm_s: 40.0,
        },
        LiveDryRunStep::OperatorPause {
            event_index: 4,
            source_line: 5,
            message: None,
        },
        line(5, [111, 213, 3], false),
    ];
    let mut bytes = Vec::new();
    for pct in [50, 100, 150] {
        for chunk in encode_dry_run_steps_offline([0; 3], &steps, pct, 90.0, 30.0).unwrap() {
            bytes.extend(chunk.blocks.into_iter().flatten());
        }
    }
    // Generated independently from the historical encoder at d60dd11.
    assert_eq!(
        fabsbp_sbp::plan::sha256_hex(&bytes),
        "e9a42b266e90665fcc292bd091e660ad520dc36f8634b23736f26b53b752e76e"
    );
}
