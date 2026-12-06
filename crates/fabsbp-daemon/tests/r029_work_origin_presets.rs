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
