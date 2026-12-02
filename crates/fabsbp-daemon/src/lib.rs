//! Isolated FabSBP machine daemon boundary, typed local IPC contract (`ADR-0001`),
//! strict preflight / soft limits, and deterministic `M8` execution engine.

pub mod engine;
pub mod preflight;

use fabsbp_core::{
    ControllerState, ExecutionState, HardwareAuthorityLevel, JobSetupState, MachineState,
    ProgramState,
};
use fabsbp_protocol::{ControllerTransport, OfflineNullTransport};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Current version of the local NDJSON IPC contract (`ADR-0001`).
pub const IPC_PROTOCOL_VERSION: u32 = 1;

/// Errors returned by daemon request handling.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum DaemonError {
    #[error(
        "version de protocole IPC non prise en charge : reçue {received}, attendue {expected}"
    )]
    UnsupportedProtocolVersion { received: u32, expected: u32 },
    #[error("action refusée au niveau d'autorité matérielle {active:?}")]
    AuthorityDenied { active: HardwareAuthorityLevel },
}

/// Complete, read-only state snapshot emitted by `fabsbp-daemon` to clients.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DaemonSnapshot {
    pub protocol_version: u32,
    pub authority: HardwareAuthorityLevel,
    pub transport_name: String,
    pub program_state: ProgramState,
    pub controller_state: ControllerState,
    pub machine_state: MachineState,
    pub job_setup_state: JobSetupState,
    pub execution_state: ExecutionState,
}

/// Versioned request envelope sent by CLI or UI clients over local IPC.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DaemonRequestEnvelope {
    pub protocol_version: u32,
    pub request_id: u64,
    pub payload: DaemonRequest,
}

/// Typed client requests supported by the daemon boundary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DaemonRequest {
    Ping,
    GetSnapshot,
    ClientHeartbeat,
}

/// Typed responses returned by the daemon over local IPC.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DaemonResponse {
    Pong {
        protocol_version: u32,
        authority: HardwareAuthorityLevel,
    },
    Snapshot(Box<DaemonSnapshot>),
    HeartbeatAck,
    Error {
        code: String,
        message: String,
    },
}

/// In-memory isolated daemon core holding the five state domains.
pub struct MachineDaemon<T: ControllerTransport = OfflineNullTransport> {
    authority: HardwareAuthorityLevel,
    transport: T,
    program_state: ProgramState,
    controller_state: ControllerState,
    machine_state: MachineState,
    job_setup_state: JobSetupState,
    execution_state: ExecutionState,
}

impl Default for MachineDaemon<OfflineNullTransport> {
    fn default() -> Self {
        Self::new_offline()
    }
}

impl MachineDaemon<OfflineNullTransport> {
    /// Creates a strictly offline (`LEVEL 0`) daemon instance.
    pub fn new_offline() -> Self {
        Self::with_transport(
            HardwareAuthorityLevel::Level0OfflineOnly,
            OfflineNullTransport,
        )
    }
}

impl<T: ControllerTransport> MachineDaemon<T> {
    /// Creates a daemon whose authority is capped by the transport's maximum authority.
    pub fn with_transport(requested_authority: HardwareAuthorityLevel, transport: T) -> Self {
        let capped = requested_authority.min(transport.max_authority());
        Self {
            authority: capped,
            transport,
            program_state: fabsbp_sbp::initial_program_state(),
            controller_state: ControllerState::default(),
            machine_state: MachineState::default(),
            job_setup_state: fabsbp_profile::default_setup_state(),
            execution_state: ExecutionState::default(),
        }
    }

    /// Returns the currently granted hardware authority level.
    pub fn authority(&self) -> HardwareAuthorityLevel {
        self.authority
    }

    /// Builds a consistent snapshot of all five separated state domains.
    pub fn snapshot(&self) -> DaemonSnapshot {
        DaemonSnapshot {
            protocol_version: IPC_PROTOCOL_VERSION,
            authority: self.authority,
            transport_name: self.transport.transport_name().to_string(),
            program_state: self.program_state.clone(),
            controller_state: self.controller_state.clone(),
            machine_state: self.machine_state.clone(),
            job_setup_state: self.job_setup_state.clone(),
            execution_state: self.execution_state.clone(),
        }
    }

    /// Handles a typed IPC request envelope deterministically.
    pub fn handle_request(
        &self,
        envelope: &DaemonRequestEnvelope,
    ) -> Result<DaemonResponse, DaemonError> {
        if envelope.protocol_version != IPC_PROTOCOL_VERSION {
            return Err(DaemonError::UnsupportedProtocolVersion {
                received: envelope.protocol_version,
                expected: IPC_PROTOCOL_VERSION,
            });
        }

        tracing::debug!(
            request_id = envelope.request_id,
            authority = self.authority.as_u8(),
            "handling daemon IPC request"
        );

        let response = match envelope.payload {
            DaemonRequest::Ping => DaemonResponse::Pong {
                protocol_version: IPC_PROTOCOL_VERSION,
                authority: self.authority,
            },
            DaemonRequest::GetSnapshot => DaemonResponse::Snapshot(Box::new(self.snapshot())),
            DaemonRequest::ClientHeartbeat => DaemonResponse::HeartbeatAck,
        };
        Ok(response)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_daemon_caps_authority_and_roundtrips_ipc_snapshot() {
        let daemon = MachineDaemon::with_transport(
            HardwareAuthorityLevel::Level8ControlledCutting,
            OfflineNullTransport,
        );
        assert_eq!(
            daemon.authority(),
            HardwareAuthorityLevel::Level0OfflineOnly
        );

        let req = DaemonRequestEnvelope {
            protocol_version: IPC_PROTOCOL_VERSION,
            request_id: 1,
            payload: DaemonRequest::GetSnapshot,
        };
        let resp = daemon
            .handle_request(&req)
            .expect("snapshot request succeeds");
        let json = serde_json::to_string(&resp).expect("response serializes");
        let parsed: DaemonResponse = serde_json::from_str(&json).expect("response deserializes");
        assert_eq!(resp, parsed);
    }

    #[test]
    fn daemon_rejects_mismatched_ipc_protocol_version() {
        let daemon = MachineDaemon::new_offline();
        let req = DaemonRequestEnvelope {
            protocol_version: 99,
            request_id: 2,
            payload: DaemonRequest::Ping,
        };
        let err = daemon.handle_request(&req).unwrap_err();
        assert_eq!(
            err,
            DaemonError::UnsupportedProtocolVersion {
                received: 99,
                expected: IPC_PROTOCOL_VERSION
            }
        );
    }

    fn load_workshop_profile() -> fabsbp_profile::MachineProfile {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf();
        let raw = std::fs::read_to_string(root.join("profiles/shopbot-prs-atelier.toml")).unwrap();
        fabsbp_profile::parse_profile_toml(&raw).unwrap()
    }

    fn load_workshop_plan(rel: &str) -> fabsbp_sbp::ExecutionPlan {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf();
        let raw = std::fs::read_to_string(root.join(rel)).unwrap();
        fabsbp_sbp::compile_sbp(rel, &raw).unwrap()
    }

    fn temp_journal(name: &str) -> std::path::PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("fabsbp-m8-{name}-{nanos}.ndjson"))
    }

    #[test]
    fn preflight_blocks_unready_setup_z_mismatch_and_work_origin_overflow() {
        use crate::engine::{EngineError, SimulationEngine};
        use fabsbp_core::{Point3Mm, ZEstablishmentMethod, ZReferenceSurface};

        let profile = load_workshop_profile();
        let tr9 = load_workshop_plan("tests/fixtures/sbp/atelier/tr9.sbp");
        let mut engine = SimulationEngine::new(profile);
        engine.load_job("m8-preflight", tr9, None).unwrap();

        // 1. Default unready machine state must block start.
        assert!(matches!(
            engine.start_job(None),
            Err(EngineError::PreflightBlocked { .. })
        ));

        // 2. Ready setup with wrong Z surface (StockTop instead of Spoilboard declared by tr9) blocks.
        engine.simulate_machine_homing_xy();
        engine.set_work_origin_xy(Point3Mm {
            x: 10.0,
            y: 10.0,
            z: 0.0,
        });
        engine.set_z_reference(
            ZReferenceSurface::StockTop,
            ZEstablishmentMethod::MotorizedZPlate,
        );
        engine.confirm_tool_and_fixture();
        let rep = engine.run_preflight(None).unwrap();
        assert!(!rep.passed);

        // 3. Correct Spoilboard surface, but work_origin X=1 mm -> tr9 X_min=-3 mm -> -2 mm < 0 blocks!
        engine.set_z_reference(
            ZReferenceSurface::Spoilboard,
            ZEstablishmentMethod::MotorizedZPlate,
        );
        engine.set_work_origin_xy(Point3Mm {
            x: 1.0,
            y: 10.0,
            z: 0.0,
        });
        let rep_neg = engine.run_preflight(None).unwrap();
        assert!(!rep_neg.passed);
        assert!(rep_neg.blockers.iter().any(|b| b.contains("-X")));

        // 4. work_origin X=50 mm -> tr9 X_max=567.15 mm -> 617.15 mm > 600 mm blocks!
        engine.set_work_origin_xy(Point3Mm {
            x: 50.0,
            y: 10.0,
            z: 0.0,
        });
        let rep_pos = engine.run_preflight(None).unwrap();
        assert!(!rep_pos.passed);
        assert!(rep_pos.blockers.iter().any(|b| b.contains("+X")));

        // 5. work_origin X=10 mm, Y=10 mm -> fits inside 600x1200 mm -> preflight PASSES!
        engine.set_work_origin_xy(Point3Mm {
            x: 10.0,
            y: 10.0,
            z: 0.0,
        });
        let rep_ok = engine.run_preflight(None).unwrap();
        assert!(rep_ok.passed, "blockers: {:?}", rep_ok.blockers);
    }

    #[test]
    fn engine_runs_workshop_job_with_pause_manual_jog_reentry_and_soft_limits() {
        use crate::engine::{EngineError, SimulationEngine};
        use fabsbp_core::{ExecutionLifecycle, Point3Mm, ZEstablishmentMethod, ZReferenceSurface};

        let profile = load_workshop_profile();
        let plan = load_workshop_plan("tests/fixtures/sbp/atelier/trophee.sbp");
        let journal_path = temp_journal("pause-reentry");

        let mut engine = SimulationEngine::new(profile);
        engine
            .load_job("m8-trophee", plan, Some(&journal_path))
            .unwrap();
        engine.simulate_machine_homing_xy();
        engine.set_work_origin_xy(Point3Mm {
            x: 20.0,
            y: 20.0,
            z: 0.0,
        });
        engine.set_z_reference(
            ZReferenceSurface::StockTop,
            ZEstablishmentMethod::MotorizedZPlate,
        );
        engine.confirm_tool_and_fixture();
        engine.start_job(None).unwrap();
        engine.set_feed_override(85).unwrap();

        // Advance 25 events, then request operator pause.
        let _ = engine.run_until_stop(25).unwrap();
        engine.request_pause().unwrap();
        assert_eq!(
            engine.telemetry().lifecycle,
            ExecutionLifecycle::PauseConfirmed
        );

        // Soft limit must refuse jogging outside the 600 mm X bed!
        assert!(matches!(
            engine.manual_jog_while_paused(Point3Mm {
                x: 700.0,
                y: 0.0,
                z: 0.0,
            }),
            Err(EngineError::SoftLimit(_))
        ));

        // Valid manual jog during pause locks direct resume.
        engine
            .manual_jog_while_paused(Point3Mm {
                x: 10.0,
                y: 5.0,
                z: 10.0,
            })
            .unwrap();
        assert!(matches!(
            engine.resume_job(),
            Err(EngineError::ReentryRequiredAfterManualJog)
        ));

        // Prepare SafeZ -> XY -> Z re-entry, then resume to completion.
        engine.prepare_reentry().unwrap();
        engine.resume_job().unwrap();
        let _ = engine.run_until_stop(5_000).unwrap();

        let tel = engine.telemetry();
        assert_eq!(tel.lifecycle, ExecutionLifecycle::Completed);
        assert!(tel.blocks_confirmed_total > 0);
        assert_eq!(tel.blocks_buffered_total, tel.blocks_confirmed_total);
        assert_eq!(tel.spindle_rpm_confirmed, Some(14_850));

        let _ = std::fs::remove_file(journal_path);
    }

    #[test]
    fn engine_executes_tr9_with_72_arcs_and_in4_stop_fault_triggers_faulted() {
        use crate::engine::{EngineError, SimulationEngine};
        use fabsbp_core::{ExecutionLifecycle, Point3Mm, ZEstablishmentMethod, ZReferenceSurface};
        use fabsbp_journal::FailureClass;
        use fabsbp_protocol::fake::InjectedFault;

        let profile = load_workshop_profile();
        let tr9 = load_workshop_plan("tests/fixtures/sbp/atelier/tr9.sbp");
        let mut engine = SimulationEngine::new(profile.clone());
        engine.load_job("m8-tr9-full", tr9.clone(), None).unwrap();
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
        engine.start_job(None).unwrap();
        let _ = engine.run_until_stop(10_000).unwrap();
        let tel = engine.telemetry();
        assert_eq!(tel.lifecycle, ExecutionLifecycle::Completed);
        assert!(tel.blocks_confirmed_total > 500);

        // Now verify IN4 Stop fault injection transitions cleanly to Faulted.
        let mut engine_in4 = SimulationEngine::new(profile);
        engine_in4.load_job("m8-tr9-in4", tr9, None).unwrap();
        engine_in4.simulate_machine_homing_xy();
        engine_in4.set_work_origin_xy(Point3Mm {
            x: 10.0,
            y: 10.0,
            z: 0.0,
        });
        engine_in4.set_z_reference(
            ZReferenceSurface::Spoilboard,
            ZEstablishmentMethod::MotorizedZPlate,
        );
        engine_in4.confirm_tool_and_fixture();
        engine_in4.start_job(None).unwrap();
        let _ = engine_in4.run_until_stop(10).unwrap();
        engine_in4.inject_fault(InjectedFault::TriggerStopInputIn4);
        assert!(matches!(
            engine_in4.step_next_event(),
            Err(EngineError::HardwareStopInputIn4)
        ));
        assert_eq!(
            engine_in4.telemetry().lifecycle,
            ExecutionLifecycle::Faulted
        );
        assert_eq!(
            engine_in4.last_fault_class(),
            Some(FailureClass::EmergencyStopOrIntervention)
        );
    }

    #[test]
    fn engine_fault_injection_degrades_trust_and_produces_guided_recovery_from_journal() {
        use crate::engine::{EngineError, SimulationEngine};
        use fabsbp_core::{
            Axis, ExecutionLifecycle, Point3Mm, TrustLevel, ZEstablishmentMethod, ZReferenceSurface,
        };
        use fabsbp_journal::{FailureClass, RecoveryStrategy};
        use fabsbp_protocol::fake::InjectedFault;

        let profile = load_workshop_profile();
        let plan = load_workshop_plan("tests/fixtures/sbp/atelier/contour-1.sbp");
        let journal_path = temp_journal("usb-fault");

        let mut engine = SimulationEngine::new(profile);
        engine
            .load_job("m8-fault", plan, Some(&journal_path))
            .unwrap();
        engine.simulate_machine_homing_xy();
        engine.set_work_origin_xy(Point3Mm {
            x: 15.0,
            y: 15.0,
            z: 0.0,
        });
        engine.set_z_reference(
            ZReferenceSurface::StockTop,
            ZEstablishmentMethod::MotorizedZPlate,
        );
        engine.confirm_tool_and_fixture();
        engine.start_job(None).unwrap();

        let _ = engine.run_until_stop(15).unwrap();
        engine.inject_fault(InjectedFault::DisconnectOnNextTransfer);
        let err = engine.step_next_event().unwrap_err();
        assert!(matches!(err, EngineError::Protocol(_)));

        let tel = engine.telemetry();
        assert_eq!(tel.lifecycle, ExecutionLifecycle::Faulted);
        assert!(matches!(
            tel.machine_state.homed_axes.get(&Axis::X),
            Some(TrustLevel::Invalidated { .. })
        ));
        assert_eq!(
            engine.last_fault_class(),
            Some(FailureClass::HostUsbDisconnect)
        );

        let recovery = engine
            .plan_recovery_from_disk(&journal_path, FailureClass::HostUsbDisconnect)
            .unwrap();
        assert_eq!(recovery.strategy, RecoveryStrategy::GuidedRecovery);
        assert!(!recovery.required_operator_checks.is_empty());
        assert!(!recovery.reentry_steps.is_empty());

        let _ = std::fs::remove_file(journal_path);
    }
}
