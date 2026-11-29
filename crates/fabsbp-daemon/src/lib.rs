//! Isolated FabSBP machine daemon boundary and typed local IPC contract (`ADR-0001`).
//!
//! This crate owns the five separated state domains without any dependency on a
//! graphical user interface. UI clients (future Tauri/Svelte desktop app) and
//! CLI tools communicate exclusively via typed requests and snapshots.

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
}
