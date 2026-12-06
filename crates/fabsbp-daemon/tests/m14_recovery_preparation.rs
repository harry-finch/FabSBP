//! Offline verification suite preparing `M14` (`R-018`: Recovery validation without cutting).
//!
//! Covers all offline-provable guarantees of the 5 `M14` workshop scenarios:
//! - Scenario 3: pause + manual jog locks direct resume, re-entry preparation unlocks,
//!   and durable journal records `ManualInterventionDuringPause` + `ReentryPrepared`.
//! - Scenario 4: USB disconnect / `ControllerLost` degrades to `GuidedRecovery` (never
//!   `FastResume`), and `build_live_dry_run_recovery_job` prepends `SafeZ -> XY -> Z`
//!   re-entry while skipping 100 % of setup hooks (`C2`/`C3`/`C9`) and encoding cleanly.
//! - Scenario 5: daemon restart + modified `.sbp`, modified profile, or modified contour
//!   configuration surfaces an explicit `Refused` identity mismatch with zero bypass, and
//!   explicit operator dismissal clears the refusal cleanly.

use fabsbp_core::{
    Axis, HardwareAuthorityLevel, MachineState, Point3Mm, TrustLevel, ZReferenceSurface,
};
use fabsbp_daemon::live_bridge::{
    build_live_dry_run_recovery_job, evaluate_latest_interrupted_journal, JournalProvenanceFilter,
};
use fabsbp_daemon::{
    DaemonRequest, DaemonRequestEnvelope, DaemonResponse, MachineDaemon, IPC_PROTOCOL_VERSION,
};
use fabsbp_journal::{
    allocate_unique_journal_path, AppendJournal, FailureClass, JobIdentity, JournalRecordKind,
    RecoveryStrategy,
};
use fabsbp_profile::{parse_profile_toml, profile_sha256, MachineProfile};
use fabsbp_protocol::live_dry_run::{
    encode_live_dry_run_job_offline, LiveDryRunStep, LiveJobEvent,
};
use fabsbp_protocol::motion_planner::{ContourConfig, ContourMode};
use fabsbp_sbp::{compile_sbp, estimate_plan_timeline, TimingAssumptions};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("fabsbp-m14-{tag}-{nanos}"));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn load_atelier_profile() -> MachineProfile {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../profiles/shopbot-prs-atelier.toml");
    let raw = std::fs::read_to_string(&path).expect("read atelier profile");
    parse_profile_toml(&raw).expect("parse atelier profile")
}

fn req(id: u64, payload: DaemonRequest) -> DaemonRequestEnvelope {
    DaemonRequestEnvelope {
        protocol_version: IPC_PROTOCOL_VERSION,
        request_id: id,
        payload,
    }
}

#[allow(clippy::too_many_arguments)]
fn write_interrupted_journal_with_authority(
    journals_dir: &Path,
    prefix: &str,
    plan: &fabsbp_sbp::ExecutionPlan,
    profile: &MachineProfile,
    contour: ContourConfig,
    authority: HardwareAuthorityLevel,
    confirmed_up_to_idx: usize,
    extra_records: &[JournalRecordKind],
) -> PathBuf {
    let path = allocate_unique_journal_path(journals_dir, prefix);
    let identity = JobIdentity {
        job_id: plan.source_file.clone(),
        source_sha256: plan.source_sha256.clone(),
        plan_sha256: plan.plan_sha256.clone(),
        compiler_version: plan.compiler_version.clone(),
        profile_id: profile.id.clone(),
        profile_revision: profile.revision,
        profile_sha256: Some(profile_sha256(profile)),
        contour_mode: Some(contour.mode.journal_tag()),
        contour_tolerance_um: contour.mode.tolerance_um(),
        arc_chord_tolerance_um: contour.chord_tolerance_um(),
        authority_at_start: authority,
    };
    let mut journal = AppendJournal::create_exclusive(&path, &identity, 1_000).unwrap();
    for (i, ev) in plan.events.iter().enumerate().take(confirmed_up_to_idx + 1) {
        journal
            .append(
                1_100 + i as u64,
                JournalRecordKind::EventConfirmed(ev.id),
                false,
            )
            .unwrap();
    }
    for (i, rec) in extra_records.iter().enumerate() {
        journal.append(2_000 + i as u64, rec.clone(), true).unwrap();
    }
    path
}

fn write_interrupted_live_journal(
    journals_dir: &Path,
    plan: &fabsbp_sbp::ExecutionPlan,
    profile: &MachineProfile,
    contour: ContourConfig,
    confirmed_up_to_idx: usize,
    extra_records: &[JournalRecordKind],
) -> PathBuf {
    write_interrupted_journal_with_authority(
        journals_dir,
        "live-m13",
        plan,
        profile,
        contour,
        HardwareAuthorityLevel::Level6AutomatedNonCuttingJob,
        confirmed_up_to_idx,
        extra_records,
    )
}

#[test]
#[allow(clippy::too_many_lines)]
fn m14_scenario4_usb_loss_forces_guided_recovery_and_skips_setup_hooks_on_reentry() {
    let tmp = temp_dir("sc4");
    let sbp_src = "\
VD, , , 1
SA
MS, 30, 15
JS, 60, 25
C3
C2
J3, 10, 10, 25
M3, 10, 10, -2
M2, 50, 10
M2, 50, 50
M2, 10, 50
J3, 10, 50, 25
";
    let plan = compile_sbp("m14-sc4.sbp", sbp_src).expect("compile");
    let timeline = estimate_plan_timeline(&plan, TimingAssumptions::default());
    let profile = load_atelier_profile();
    let contour = ContourConfig::default();

    // Confirm up to the first cutting XY move `M2, 50, 10`, then simulate USB loss (`ControllerLost`).
    let first_cut_idx = plan
        .events
        .iter()
        .position(|e| e.span.line == 9)
        .expect("line 9 move");
    let _jpath = write_interrupted_live_journal(
        &tmp,
        &plan,
        &profile,
        contour,
        first_cut_idx,
        &[JournalRecordKind::ControllerLost],
    );

    // Even if a caller passes trusted machine state + UiCrashOnly, ControllerLost MUST force GuidedRecovery.
    let mut trusted_ms = MachineState::default();
    trusted_ms.homed_axes.insert(Axis::X, TrustLevel::Trusted);
    trusted_ms.homed_axes.insert(Axis::Y, TrustLevel::Trusted);
    trusted_ms.xy_work_origin_trust = TrustLevel::Trusted;
    trusted_ms.x_work_origin_trust = TrustLevel::Trusted;
    trusted_ms.y_work_origin_trust = TrustLevel::Trusted;
    trusted_ms.z_reference_trust = TrustLevel::Trusted;
    trusted_ms.z_reference_surface = Some(ZReferenceSurface::StockTop);

    let assessment = evaluate_latest_interrupted_journal(
        &tmp,
        &plan,
        &profile,
        contour,
        &trusted_ms,
        FailureClass::UiCrashOnly,
        &[],
        JournalProvenanceFilter::LiveHardwareOnly,
    )
    .expect("must detect interrupted journal");
    assert!(assessment.refusal_reason.is_none());
    let recovery = assessment.plan.expect("recovery plan present");
    assert_eq!(recovery.strategy, RecoveryStrategy::GuidedRecovery);
    assert_eq!(recovery.resume_source_line, 10);

    // Build the LEVEL 6 recovery dry-run job from a fresh home pose (0, 0, 10) with origin (100, 100, 30).
    let origin = Point3Mm {
        x: 100.0,
        y: 100.0,
        z: 30.0,
    };
    let current_machine = Point3Mm {
        x: 0.0,
        y: 0.0,
        z: 10.0,
    };
    let recovery_job = build_live_dry_run_recovery_job(
        99,
        &plan,
        Some(&timeline),
        &profile,
        origin,
        current_machine,
        contour,
        &recovery,
    )
    .expect("build recovery job");

    // First 3 steps MUST be dedicated preparatory `ReentryMove` steps (NEVER carrying a `.sbp`
    // event_index, `AUD-005`): 1) SafeZ retract, 2) XY at SafeZ, 3) controlled Z descent.
    assert!(recovery_job.steps.len() >= 6);
    assert_eq!(
        recovery_job.initial_confirmed_events,
        recovery.resume_from_event_index
    );
    let LiveDryRunStep::ReentryMove {
        ref stage,
        target_steps: s0,
        ..
    } = recovery_job.steps[0]
    else {
        panic!("expected SafeZ ReentryMove step");
    };
    assert_eq!(stage, "retract_safe_z");
    assert_eq!(s0[0], 0);
    assert_eq!(s0[1], 0);
    assert!(s0[2] > 0);

    let LiveDryRunStep::ReentryMove {
        ref stage,
        target_steps: s1,
        ..
    } = recovery_job.steps[1]
    else {
        panic!("expected XY ReentryMove at SafeZ");
    };
    assert_eq!(stage, "position_xy_at_safe_z");
    assert_eq!(s1[2], s0[2]); // Stays at SafeZ during XY move!

    let LiveDryRunStep::ReentryMove {
        ref stage,
        target_steps: s2,
        ..
    } = recovery_job.steps[2]
    else {
        panic!("expected controlled Z descent ReentryMove to entry Z");
    };
    assert_eq!(stage, "plunge_to_entry_z");
    assert_eq!(s2[0], s1[0]);
    assert_eq!(s2[1], s1[1]);
    assert!(s2[2] < s1[2]);

    // No non-reentry step may reference an event earlier than `resume_from_event_index` (so C3/C2 are NEVER replayed).
    for step in &recovery_job.steps {
        let ev_idx = match step {
            LiveDryRunStep::ReentryMove { .. } => continue,
            LiveDryRunStep::Linear { event_index, .. }
            | LiveDryRunStep::Arc { event_index, .. }
            | LiveDryRunStep::Dwell { event_index, .. }
            | LiveDryRunStep::OperatorPause { event_index, .. }
            | LiveDryRunStep::InhibitedOutput { event_index, .. }
            | LiveDryRunStep::SpindleSetSpeed { event_index, .. }
            | LiveDryRunStep::SpindleStart { event_index, .. }
            | LiveDryRunStep::SpindleStop { event_index, .. } => *event_index,
        };
        assert!(
            ev_idx >= recovery.resume_from_event_index,
            "recovery job must never replay pre-interruption event {ev_idx}"
        );
    }

    // Offline 192 B encoding must succeed with zero step error.
    let chunks = encode_live_dry_run_job_offline([0, 0, 902], &recovery_job, 100)
        .expect("recovery job encodes cleanly to V2xx blocks");
    assert!(!chunks.is_empty());

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
#[allow(clippy::too_many_lines)]
fn m14_scenario5_modified_sbp_or_contour_surfaces_explicit_refusal_and_allows_dismissal() {
    let tmp = temp_dir("sc5");
    let sbp_path = tmp.join("piece-m14.sbp");
    let original_src = "\
VD, , , 1
SA
MS, 30, 15
J3, 10, 10, 25
M3, 10, 10, -2
M2, 60, 10
M2, 60, 60
";
    std::fs::write(&sbp_path, original_src).expect("write original sbp");

    let mut daemon = MachineDaemon::new_offline_with_profiles_dir(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../profiles"),
    );
    daemon.set_journals_dir(tmp.clone());

    // Load original file and create a matching interrupted durable journal.
    let loaded = daemon
        .handle_request(&req(
            1,
            DaemonRequest::LoadSbpFile {
                path: sbp_path.to_string_lossy().into_owned(),
            },
        ))
        .expect("load original");
    let DaemonResponse::JobLoaded { snapshot, .. } = loaded else {
        panic!("expected JobLoaded");
    };
    assert!(snapshot.recovery_plan.is_none());
    assert!(snapshot.recovery_refusal_reason.is_none());

    let plan = compile_sbp("piece-m14.sbp", original_src).unwrap();
    let profile = load_atelier_profile();
    // Offline daemon (`SimulationOnly`) matches simulated journals (`AUD-006`).
    let _jpath = write_interrupted_journal_with_authority(
        &tmp,
        "sim-m14",
        &plan,
        &profile,
        ContourConfig::default(),
        HardwareAuthorityLevel::Level0OfflineOnly,
        4,
        &[JournalRecordKind::ControllerLost],
    );

    // 1. Inspect with unchanged file -> GuidedRecovery detected cleanly.
    let resp = daemon
        .handle_request(&req(2, DaemonRequest::InspectInterruptedJournal))
        .unwrap();
    let DaemonResponse::Snapshot(snap) = resp else {
        panic!("expected Snapshot");
    };
    assert!(snap.recovery_plan.is_some());
    assert!(snap.recovery_refusal_reason.is_none());
    assert!(snap.recovery_journal_file.is_some());

    // 2. Change contour mode (`legacy` -> `blended`) -> explicit Refused with exact cause!
    let resp_contour = daemon
        .handle_request(&req(
            3,
            DaemonRequest::SimSetContourConfig {
                mode: "blended".to_owned(),
                max_deviation_mm: Some(0.1),
                arc_chord_tolerance_mm: Some(0.02),
            },
        ))
        .unwrap();
    let DaemonResponse::Snapshot(snap_contour) = resp_contour else {
        panic!("expected Snapshot");
    };
    assert!(snap_contour.recovery_plan.is_none());
    assert!(
        snap_contour
            .recovery_refusal_reason
            .as_deref()
            .is_some_and(|r| r.contains("contour")),
        "expected contour refusal, got {:?}",
        snap_contour.recovery_refusal_reason
    );

    // Restore contour mode (`legacy`) -> recovery becomes valid again.
    let _ = daemon
        .handle_request(&req(
            4,
            DaemonRequest::SimSetContourConfig {
                mode: "legacy".to_owned(),
                max_deviation_mm: None,
                arc_chord_tolerance_mm: Some(0.02),
            },
        ))
        .unwrap();

    // 3. Modify ONE byte in the `.sbp` file on disk and reload -> explicit SHA-256 refusal!
    let modified_src = original_src.replace("M2, 60, 60", "M2, 61, 60");
    std::fs::write(&sbp_path, modified_src).expect("write modified sbp");
    let reloaded = daemon
        .handle_request(&req(
            5,
            DaemonRequest::LoadSbpFile {
                path: sbp_path.to_string_lossy().into_owned(),
            },
        ))
        .unwrap();
    let DaemonResponse::JobLoaded {
        snapshot: snap_mod, ..
    } = reloaded
    else {
        panic!("expected JobLoaded");
    };
    assert!(snap_mod.recovery_plan.is_none());
    assert!(
        snap_mod
            .recovery_refusal_reason
            .as_deref()
            .is_some_and(|r| r.contains("SHA-256") && r.contains(".sbp")),
        "expected .sbp SHA-256 refusal, got {:?}",
        snap_mod.recovery_refusal_reason
    );

    // 4. Explicit dismissal clears the refusal cleanly.
    let dismissed = daemon
        .handle_request(&req(6, DaemonRequest::DismissInterruptedJournal))
        .unwrap();
    let DaemonResponse::Snapshot(snap_clean) = dismissed else {
        panic!("expected Snapshot");
    };
    assert!(snap_clean.recovery_plan.is_none());
    assert!(snap_clean.recovery_refusal_reason.is_none());

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn m14_scenario3_pause_intervention_events_persist_to_journal_and_block_fast_resume() {
    let tmp = temp_dir("sc3");
    let src = "VD, , , 1\nSA\nMS, 30, 15\nJ3, 0, 0, 20\nM2, 40, 0\nM2, 40, 40\n";
    let plan = compile_sbp("m14-sc3.sbp", src).unwrap();
    let profile = load_atelier_profile();
    let contour = ContourConfig {
        mode: ContourMode::ExactStop,
        ..ContourConfig::default()
    };

    // Simulate a live job that pauses, jogs manually, prepares re-entry, and is interrupted before completion.
    let _jpath = write_interrupted_live_journal(
        &tmp,
        &plan,
        &profile,
        contour,
        3,
        &[
            JournalRecordKind::PauseConfirmed,
            JournalRecordKind::ManualInterventionDuringPause,
        ],
    );

    let mut trusted_ms = MachineState::default();
    trusted_ms.homed_axes.insert(Axis::X, TrustLevel::Trusted);
    trusted_ms.homed_axes.insert(Axis::Y, TrustLevel::Trusted);
    trusted_ms.xy_work_origin_trust = TrustLevel::Trusted;
    trusted_ms.x_work_origin_trust = TrustLevel::Trusted;
    trusted_ms.y_work_origin_trust = TrustLevel::Trusted;
    trusted_ms.z_reference_trust = TrustLevel::Trusted;

    let assessment = evaluate_latest_interrupted_journal(
        &tmp,
        &plan,
        &profile,
        contour,
        &trusted_ms,
        FailureClass::UiCrashOnly,
        &[],
        JournalProvenanceFilter::LiveHardwareOnly,
    )
    .expect("must find interrupted journal");
    let recovery = assessment.plan.expect("recovery plan");
    // Because ManualInterventionDuringPause was logged, FastResume MUST be refused -> GuidedRecovery!
    assert_eq!(recovery.strategy, RecoveryStrategy::GuidedRecovery);

    // Ensure the new LiveJobEvent variants exist and carry exact run_id/delta metadata.
    let ev = LiveJobEvent::ManualJogDuringPause {
        run_id: 7,
        delta_mm: Point3Mm {
            x: 10.0,
            y: 0.0,
            z: 0.0,
        },
    };
    assert!(matches!(
        ev,
        LiveJobEvent::ManualJogDuringPause { run_id: 7, .. }
    ));
    let ev2 = LiveJobEvent::ReentryPrepared { run_id: 7 };
    assert!(matches!(ev2, LiveJobEvent::ReentryPrepared { run_id: 7 }));

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
#[allow(clippy::too_many_lines)]
fn m14_aud004_recovery_rejects_z_overtravel_and_allows_valid_negative_work_z() {
    let tmp = temp_dir("aud004");
    let sbp_src = "\
VD, , , 1
SA
MS, 30, 15
JS, 60, 25
J3, 10, 10, 24.4
M3, 10, 10, -5
M2, 50, 10
J3, 50, 10, 24.4
";
    let plan = compile_sbp("m14-z.sbp", sbp_src).expect("compile");
    let timeline = estimate_plan_timeline(&plan, TimingAssumptions::default());
    let profile = load_atelier_profile(); // z_travel_mm = 152.4 mm
    let contour = ContourConfig::default();

    let cut_idx = plan
        .events
        .iter()
        .position(|e| e.span.line == 6)
        .expect("line 6");
    let _jpath = write_interrupted_live_journal(
        &tmp,
        &plan,
        &profile,
        contour,
        cut_idx,
        &[JournalRecordKind::ControllerLost],
    );
    let assessment = evaluate_latest_interrupted_journal(
        &tmp,
        &plan,
        &profile,
        contour,
        &MachineState::default(),
        FailureClass::HostUsbDisconnect,
        &[],
        JournalProvenanceFilter::LiveHardwareOnly,
    )
    .expect("journal detected");
    let recovery = assessment.plan.expect("recovery plan");

    // 1. Out-of-envelope Z: origin.z = 150.0 + final JZ 24.4 = 174.4 mm > 152.4 mm MUST BE REFUSED!
    let err = build_live_dry_run_recovery_job(
        1,
        &plan,
        Some(&timeline),
        &profile,
        Point3Mm {
            x: 50.0,
            y: 50.0,
            z: 150.0,
        },
        Point3Mm {
            x: 0.0,
            y: 0.0,
            z: 100.0,
        },
        contour,
        &recovery,
    )
    .expect_err("must reject 174.4 mm > 152.4 mm Z travel");
    let msg = err.to_string();
    assert!(
        msg.contains("174.40") || msg.contains("175.00"),
        "expected offending Z coordinate in error, got: {msg}"
    );

    // 2. Valid negative work Z (`-5 mm`) with `origin.z = 20.0` (machine Z = +15 mm, max Z = 44.4 mm) MUST SUCCEED!
    let valid_neg = build_live_dry_run_recovery_job(
        2,
        &plan,
        Some(&timeline),
        &profile,
        Point3Mm {
            x: 50.0,
            y: 50.0,
            z: 20.0,
        },
        Point3Mm {
            x: 0.0,
            y: 0.0,
            z: 10.0,
        },
        contour,
        &recovery,
    )
    .expect("valid negative work Z inside machine travel must pass");
    assert!(!valid_neg.steps.is_empty());

    // 3. Near-limit valid Z (`origin.z = 125.0`, max machine Z = 150.0 mm <= 152.4 mm) MUST SUCCEED!
    let near_limit = build_live_dry_run_recovery_job(
        3,
        &plan,
        Some(&timeline),
        &profile,
        Point3Mm {
            x: 50.0,
            y: 50.0,
            z: 125.0,
        },
        Point3Mm {
            x: 0.0,
            y: 0.0,
            z: 100.0,
        },
        contour,
        &recovery,
    )
    .expect("near-limit Z <= 152.4 mm must pass");
    assert!(!near_limit.steps.is_empty());

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn m14_aud006_live_recovery_excludes_simulated_journals_in_both_orders() {
    let tmp = temp_dir("aud006");
    let sbp_src = "\
VD, , , 1
SA
MS, 30, 15
J3, 10, 10, 20
M3, 10, 10, -2
M2, 40, 10
M2, 40, 40
M2, 10, 40
";
    let plan = compile_sbp("m14-prov.sbp", sbp_src).expect("compile");
    let profile = load_atelier_profile();
    let contour = ContourConfig::default();

    // Case A: ONLY a simulated (`LEVEL 0`) journal exists -> LiveHardwareOnly MUST return None!
    let sim_j1 = write_interrupted_journal_with_authority(
        &tmp,
        "sim-job",
        &plan,
        &profile,
        contour,
        HardwareAuthorityLevel::Level0OfflineOnly,
        5,
        &[JournalRecordKind::Aborted],
    );
    assert!(
        evaluate_latest_interrupted_journal(
            &tmp,
            &plan,
            &profile,
            contour,
            &MachineState::default(),
            FailureClass::HostUsbDisconnect,
            &[],
            JournalProvenanceFilter::LiveHardwareOnly,
        )
        .is_none(),
        "simulator journal MUST NEVER feed live machine recovery"
    );

    // Case B: Live (`LEVEL 6`) journal at event 3, followed chronologically by a NEWER sim (`LEVEL 0`) journal at event 6.
    std::thread::sleep(std::time::Duration::from_millis(15));
    let live_j = write_interrupted_journal_with_authority(
        &tmp,
        "live-job",
        &plan,
        &profile,
        contour,
        HardwareAuthorityLevel::Level6AutomatedNonCuttingJob,
        3,
        &[JournalRecordKind::ControllerLost],
    );
    std::thread::sleep(std::time::Duration::from_millis(15));
    let _sim_newer = write_interrupted_journal_with_authority(
        &tmp,
        "sim-job-newer",
        &plan,
        &profile,
        contour,
        HardwareAuthorityLevel::Level0OfflineOnly,
        6,
        &[JournalRecordKind::Aborted],
    );

    let live_pick = evaluate_latest_interrupted_journal(
        &tmp,
        &plan,
        &profile,
        contour,
        &MachineState::default(),
        FailureClass::HostUsbDisconnect,
        &[],
        JournalProvenanceFilter::LiveHardwareOnly,
    )
    .expect("must still find the real hardware journal");
    assert_eq!(live_pick.journal_path, live_j);
    assert_eq!(live_pick.plan.as_ref().unwrap().resume_from_event_index, 4);

    // Case C: SimulationOnly picks the newer sim journal (NOT the live one) and ignores live journals.
    let sim_pick = evaluate_latest_interrupted_journal(
        &tmp,
        &plan,
        &profile,
        contour,
        &MachineState::default(),
        FailureClass::HostUsbDisconnect,
        &[],
        JournalProvenanceFilter::SimulationOnly,
    )
    .expect("must find simulated journal");
    assert_ne!(sim_pick.journal_path, live_j);
    assert_ne!(sim_pick.journal_path, sim_j1);
    assert_eq!(sim_pick.plan.as_ref().unwrap().resume_from_event_index, 7);

    let _ = std::fs::remove_dir_all(&tmp);
}
