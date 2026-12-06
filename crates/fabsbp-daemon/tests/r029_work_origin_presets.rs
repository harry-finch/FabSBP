//! Offline integration tests for `R-029` (saved absolute-machine XY work-origin presets).

use fabsbp_core::{Axis, TrustLevel, ZEstablishmentMethod, ZReferenceSurface};
use fabsbp_daemon::{
    DaemonRequest, DaemonRequestEnvelope, DaemonResponse, MachineDaemon, IPC_PROTOCOL_VERSION,
};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_file(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("fabsbp-r029-{tag}-{nanos}.json"))
}

fn req(id: u64, payload: DaemonRequest) -> DaemonRequestEnvelope {
    DaemonRequestEnvelope {
        protocol_version: IPC_PROTOCOL_VERSION,
        request_id: id,
        payload,
    }
}

#[test]
#[allow(clippy::too_many_lines)]
fn r029_save_requires_homed_xy_and_persists_across_daemon_restart_without_touching_z0() {
    let store_path = temp_file("persist");
    let profiles_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../profiles");

    let mut d1 = MachineDaemon::new_offline_with_profiles_dir(profiles_dir.clone());
    d1.set_work_origins_path(store_path.clone());

    // 1. Saving without XY homing MUST fail closed.
    let err = d1
        .handle_request(&req(
            1,
            DaemonRequest::SaveWorkOriginPreset {
                name: "Gabarit avant-gauche".to_owned(),
                source_file: Some("planche.sbp".to_owned()),
                note: Some("Butée alu 10 mm".to_owned()),
            },
        ))
        .expect_err("must refuse save before XY homing");
    assert!(err.to_string().contains("référencement absolu XY"));

    // 2. Home XY + set X0/Y0 at (125.5, 240.25) + establish Z0 on StockTop.
    d1.handle_request(&req(2, DaemonRequest::SimHomeXy))
        .unwrap();
    d1.handle_request(&req(
        3,
        DaemonRequest::SimSetWorkOrigin {
            x_mm: 125.5,
            y_mm: 240.25,
        },
    ))
    .unwrap();
    d1.handle_request(&req(
        4,
        DaemonRequest::SimSetZReference {
            surface: ZReferenceSurface::StockTop,
            method: ZEstablishmentMethod::MotorizedZPlate,
        },
    ))
    .unwrap();

    // 3. Save preset -> persisted and surfaced in snapshot.
    let saved_resp = d1
        .handle_request(&req(
            5,
            DaemonRequest::SaveWorkOriginPreset {
                name: "Gabarit avant-gauche".to_owned(),
                source_file: Some("planche.sbp".to_owned()),
                note: Some("Butée alu 10 mm".to_owned()),
            },
        ))
        .unwrap();
    let DaemonResponse::Snapshot(snap1) = saved_resp else {
        panic!("expected Snapshot");
    };
    assert_eq!(snap1.work_origin_presets.len(), 1);
    let preset_id = snap1.work_origin_presets[0].id.clone();
    assert!((snap1.work_origin_presets[0].machine_x_mm - 125.5).abs() < 1e-6);
    assert!((snap1.work_origin_presets[0].machine_y_mm - 240.25).abs() < 1e-6);

    // 4. Simulate full daemon restart: fresh MachineDaemon loads presets from disk with untrusted XY & Z.
    let mut d2 = MachineDaemon::new_offline_with_profiles_dir(profiles_dir);
    d2.set_work_origins_path(store_path.clone());
    let snap2 = d2.snapshot();
    assert_eq!(snap2.work_origin_presets.len(), 1);
    assert_ne!(
        snap2.machine_state.homed_axes.get(&Axis::X),
        Some(&TrustLevel::Trusted)
    );
    assert_ne!(snap2.machine_state.z_reference_trust, TrustLevel::Trusted);

    // 5. Applying preset BEFORE homing XY MUST be refused.
    let apply_err = d2
        .handle_request(&req(
            6,
            DaemonRequest::ApplyWorkOriginPreset {
                id: preset_id.clone(),
                confirm_unverified_or_other_profile: false,
            },
        ))
        .expect_err("must refuse apply before XY homing");
    assert!(apply_err.to_string().contains("référencement absolu XY"));

    // 6. After homing XY, applying preset restores exact X0/Y0 while keeping Z0 UNTRUSTED!
    d2.handle_request(&req(7, DaemonRequest::SimHomeXy))
        .unwrap();
    let applied = d2
        .handle_request(&req(
            8,
            DaemonRequest::ApplyWorkOriginPreset {
                id: preset_id.clone(),
                confirm_unverified_or_other_profile: false,
            },
        ))
        .unwrap();
    let DaemonResponse::Snapshot(snap3) = applied else {
        panic!("expected Snapshot");
    };
    let tel = snap3.engine_telemetry.expect("telemetry");
    assert!((tel.work_origin_machine_mm.x - 125.5).abs() < 1e-6);
    assert!((tel.work_origin_machine_mm.y - 240.25).abs() < 1e-6);
    assert_eq!(snap3.machine_state.x_work_origin_trust, TrustLevel::Trusted);
    assert_eq!(snap3.machine_state.y_work_origin_trust, TrustLevel::Trusted);
    assert_ne!(
        snap3.machine_state.z_reference_trust,
        TrustLevel::Trusted,
        "restoring a saved XY preset MUST NEVER trust or alter Z0"
    );

    // 7. Deleting preset removes it from disk too.
    let del = d2
        .handle_request(&req(
            9,
            DaemonRequest::DeleteWorkOriginPreset { id: preset_id },
        ))
        .unwrap();
    let DaemonResponse::Snapshot(snap4) = del else {
        panic!("expected Snapshot");
    };
    assert!(snap4.work_origin_presets.is_empty());

    let _ = std::fs::remove_file(&store_path);
}

#[test]
fn r029_aud009_provenance_legacy_compat_atomic_persistence_and_corrupt_json() {
    use fabsbp_daemon::work_origins::{WorkOriginProvenance, WorkOriginStore};

    // 1. Legacy JSON without `provenance` or `profile_id` loads cleanly as `LegacyUnverified` (zero silent drop).
    let legacy_path = temp_file("legacy");
    std::fs::write(
        &legacy_path,
        r#"[{
            "id": "ancien-gabarit",
            "name": "Ancien gabarit",
            "source_file": null,
            "machine_x_mm": 80.0,
            "machine_y_mm": 120.0,
            "preferred_z_surface": null,
            "saved_at_epoch_ms": 1700000000000,
            "note": null
        }]"#,
    )
    .unwrap();
    let legacy_store = WorkOriginStore::open(legacy_path.clone());
    assert!(legacy_store.load_error().is_none());
    assert_eq!(legacy_store.presets().len(), 1);
    assert_eq!(
        legacy_store.presets()[0].provenance,
        WorkOriginProvenance::LegacyUnverified
    );
    let _ = std::fs::remove_file(&legacy_path);

    // 2. Disk persistence failure MUST leave in-memory `presets()` untouched (`AUD-009`).
    let blocker_file = temp_file("not-a-dir");
    std::fs::write(&blocker_file, b"regular file").unwrap();
    let impossible_path = blocker_file.join("work-origins.json");
    let mut store_fail = WorkOriginStore::open(impossible_path);
    assert!(store_fail.presets().is_empty());
    let err = store_fail
        .upsert(
            "Doit échouer",
            None,
            10.0,
            20.0,
            None,
            None,
            WorkOriginProvenance::Simulated,
            Some("shopbot-prs-atelier".to_owned()),
            Some(3),
        )
        .expect_err("write beneath regular file must fail");
    assert!(!err.to_string().is_empty());
    assert!(
        store_fail.presets().is_empty(),
        "failed disk write MUST NOT pollute in-memory presets"
    );
    let _ = std::fs::remove_file(&blocker_file);

    // 3. Corrupt JSON on disk MUST surface `work_origin_store_error` AND refuse silent overwrite (`AUD-009`).
    let corrupt_path = temp_file("corrupt");
    std::fs::write(&corrupt_path, b"{corrupt json").unwrap();
    let profiles_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../profiles");
    let mut d = MachineDaemon::new_offline_with_profiles_dir(profiles_dir);
    d.set_work_origins_path(corrupt_path.clone());
    let snap = d.snapshot();
    assert!(
        snap.work_origin_store_error
            .as_deref()
            .is_some_and(|m| m.contains("corrompu")),
        "expected corrupt JSON error in snapshot, got: {:?}",
        snap.work_origin_store_error
    );
    d.handle_request(&req(1, DaemonRequest::SimHomeXy)).unwrap();
    d.handle_request(&req(
        2,
        DaemonRequest::SimSetWorkOrigin {
            x_mm: 20.0,
            y_mm: 30.0,
        },
    ))
    .unwrap();
    let save_err = d
        .handle_request(&req(
            3,
            DaemonRequest::SaveWorkOriginPreset {
                name: "Ne doit pas écraser".to_owned(),
                source_file: None,
                note: None,
            },
        ))
        .expect_err("must refuse overwriting corrupt JSON");
    assert!(save_err.to_string().contains("illisible"));
    assert_eq!(std::fs::read(&corrupt_path).unwrap(), b"{corrupt json");
    let _ = std::fs::remove_file(&corrupt_path);
}

#[test]
#[allow(clippy::too_many_lines)]
fn r029_actions8_and_9_same_name_live_and_sim_coexist_and_legacy_or_other_profile_requires_confirm()
{
    use fabsbp_daemon::work_origins::{WorkOriginProvenance, WorkOriginStore};

    // Action 8: Real-machine preset and simulated homonym MUST coexist cleanly across restarts.
    let path = temp_file("coexist");
    {
        let mut store = WorkOriginStore::open(path.clone());
        let p_live = store
            .upsert(
                "Gabarit A",
                None,
                150.0,
                250.0,
                None,
                None,
                WorkOriginProvenance::LiveMachine,
                Some("shopbot-prs-atelier".to_owned()),
                Some(3),
            )
            .unwrap();
        let p_sim = store
            .upsert(
                "Gabarit A",
                None,
                10.0,
                20.0,
                None,
                None,
                WorkOriginProvenance::Simulated,
                Some("shopbot-prs-atelier".to_owned()),
                Some(3),
            )
            .unwrap();
        assert_ne!(p_live.id, p_sim.id);
    }
    let reloaded = WorkOriginStore::open(path.clone());
    assert_eq!(reloaded.presets().len(), 2);
    assert!(reloaded
        .presets()
        .iter()
        .any(|p| p.provenance == WorkOriginProvenance::LiveMachine
            && (p.machine_x_mm - 150.0).abs() < 1e-6));
    assert!(reloaded
        .presets()
        .iter()
        .any(|p| p.provenance == WorkOriginProvenance::Simulated
            && (p.machine_x_mm - 10.0).abs() < 1e-6));
    let _ = std::fs::remove_file(&path);

    // Action 9: Legacy unverified preset AND cross-profile preset MUST require explicit confirmation.
    let path_confirm = temp_file("confirm-legacy-profile");
    std::fs::write(
        &path_confirm,
        r#"[
            {
                "id": "ancien-repere",
                "name": "Ancien repère",
                "source_file": null,
                "machine_x_mm": 60.0,
                "machine_y_mm": 90.0,
                "preferred_z_surface": null,
                "saved_at_epoch_ms": 1700000000000,
                "note": null
            },
            {
                "id": "sim-autre-profil",
                "name": "Autre profil",
                "source_file": null,
                "machine_x_mm": 75.0,
                "machine_y_mm": 115.0,
                "preferred_z_surface": null,
                "saved_at_epoch_ms": 1700000001000,
                "note": null,
                "provenance": "simulated",
                "profile_id": "autre-machine-cnc",
                "profile_revision": 1
            }
        ]"#,
    )
    .unwrap();

    let profiles_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../profiles");
    let mut d = MachineDaemon::new_offline_with_profiles_dir(profiles_dir);
    d.set_work_origins_path(path_confirm.clone());
    d.handle_request(&req(1, DaemonRequest::SimHomeXy)).unwrap();

    // Without explicit confirmation -> BOTH must be refused!
    let err_legacy = d
        .handle_request(&req(
            2,
            DaemonRequest::ApplyWorkOriginPreset {
                id: "ancien-repere".to_owned(),
                confirm_unverified_or_other_profile: false,
            },
        ))
        .expect_err("legacy preset must require explicit confirmation");
    assert!(err_legacy.to_string().contains("revalidation explicite"));

    let err_profile = d
        .handle_request(&req(
            3,
            DaemonRequest::ApplyWorkOriginPreset {
                id: "sim-autre-profil".to_owned(),
                confirm_unverified_or_other_profile: false,
            },
        ))
        .expect_err("cross-profile preset must require explicit confirmation");
    assert!(err_profile.to_string().contains("autre profil"));

    // With explicit confirmation -> BOTH succeed and restore exact XY without trusting Z0!
    d.handle_request(&req(
        4,
        DaemonRequest::ApplyWorkOriginPreset {
            id: "ancien-repere".to_owned(),
            confirm_unverified_or_other_profile: true,
        },
    ))
    .expect("confirmed legacy preset restore must succeed");
    let ok_prof = d
        .handle_request(&req(
            5,
            DaemonRequest::ApplyWorkOriginPreset {
                id: "sim-autre-profil".to_owned(),
                confirm_unverified_or_other_profile: true,
            },
        ))
        .expect("confirmed cross-profile restore must succeed");
    let DaemonResponse::Snapshot(snap) = ok_prof else {
        panic!("expected Snapshot");
    };
    let tel = snap.engine_telemetry.unwrap();
    assert!((tel.work_origin_machine_mm.x - 75.0).abs() < 1e-6);
    assert!((tel.work_origin_machine_mm.y - 115.0).abs() < 1e-6);
    assert_ne!(snap.machine_state.z_reference_trust, TrustLevel::Trusted);

    let _ = std::fs::remove_file(&path_confirm);
}

#[test]
fn r029_point5_legacy_sim_gabarit_never_collides_and_legacy_gabarit_migrates_without_duplicate() {
    use fabsbp_daemon::work_origins::{WorkOriginProvenance, WorkOriginStore};

    let path = temp_file("legacy-migration");
    std::fs::write(
        &path,
        r#"[
            {
                "id": "sim-gabarit",
                "name": "Sim Gabarit",
                "source_file": null,
                "machine_x_mm": 111.0,
                "machine_y_mm": 222.0,
                "preferred_z_surface": null,
                "saved_at_epoch_ms": 1700000001000,
                "note": "Ancien gabarit réel dont le nom commence par Sim"
            },
            {
                "id": "gabarit",
                "name": "Gabarit",
                "source_file": null,
                "machine_x_mm": 50.0,
                "machine_y_mm": 60.0,
                "preferred_z_surface": null,
                "saved_at_epoch_ms": 1700000000000,
                "note": "Ancien gabarit réel ordinaire"
            }
        ]"#,
    )
    .unwrap();

    let mut store = WorkOriginStore::open(path.clone());
    assert_eq!(store.presets().len(), 2);

    // 1. Saving a simulated "Gabarit" MUST NOT overwrite legacy real "Sim Gabarit" (id = "sim-gabarit")
    //    NOR legacy real "Gabarit" (id = "gabarit")!
    let sim_saved = store
        .upsert(
            "Gabarit",
            None,
            333.0,
            444.0,
            None,
            None,
            WorkOriginProvenance::Simulated,
            Some("shopbot-prs-atelier".to_owned()),
            Some(3),
        )
        .unwrap();
    assert_eq!(sim_saved.id, "sim::gabarit");
    assert_eq!(store.presets().len(), 3);
    let legacy_sim_name = store
        .presets()
        .iter()
        .find(|p| p.name == "Sim Gabarit")
        .expect("legacy real preset named 'Sim Gabarit' MUST survive intact");
    assert_eq!(
        legacy_sim_name.provenance,
        WorkOriginProvenance::LegacyUnverified
    );
    assert!((legacy_sim_name.machine_x_mm - 111.0).abs() < 1e-6);

    // 2. Re-saving real "Gabarit" on the machine MUST migrate legacy "Gabarit" in place with ZERO duplicate!
    let live_saved = store
        .upsert(
            "Gabarit",
            None,
            75.0,
            85.0,
            None,
            None,
            WorkOriginProvenance::LiveMachine,
            Some("shopbot-prs-atelier".to_owned()),
            Some(3),
        )
        .unwrap();
    assert_eq!(live_saved.id, "live::gabarit");
    assert_eq!(
        store.presets().len(),
        3,
        "legacy 'Gabarit' must migrate cleanly without creating a duplicate"
    );

    // Reload from disk and verify all 3 distinct entries coexist cleanly.
    let reloaded = WorkOriginStore::open(path.clone());
    assert_eq!(reloaded.presets().len(), 3);
    assert!(reloaded
        .presets()
        .iter()
        .any(|p| p.name == "Sim Gabarit" && (p.machine_x_mm - 111.0).abs() < 1e-6));
    assert!(reloaded
        .presets()
        .iter()
        .any(|p| p.id == "sim::gabarit" && (p.machine_x_mm - 333.0).abs() < 1e-6));
    assert!(reloaded
        .presets()
        .iter()
        .any(|p| p.id == "live::gabarit" && (p.machine_x_mm - 75.0).abs() < 1e-6));
    let _ = std::fs::remove_file(&path);
}
