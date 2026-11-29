//! Transport and V2xx controller protocol boundary.
//!
//! Currently restricted to `LEVEL 0 — OFFLINE ONLY`. No USB/serial port is
//! opened and no wire format is assumed until `M2` captures and `M3.2` replay
//! tooling establish verified evidence.

use fabsbp_core::HardwareAuthorityLevel;
use thiserror::Error;

/// Errors produced by the protocol/transport boundary.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ProtocolError {
    #[error(
        "autorité matérielle insuffisante : niveau actif {active:?}, niveau requis {required:?}"
    )]
    AuthorityDenied {
        active: HardwareAuthorityLevel,
        required: HardwareAuthorityLevel,
    },
    #[error("aucun pilote matériel V2xx n'est actif avant la validation protocole M2-M4")]
    DriverNotUnlocked,
}

/// Guard ensuring no live I/O can occur below the explicitly granted authority level.
pub fn ensure_authority(
    active: HardwareAuthorityLevel,
    required: HardwareAuthorityLevel,
) -> Result<(), ProtocolError> {
    if active < required {
        return Err(ProtocolError::AuthorityDenied { active, required });
    }
    Ok(())
}

/// Offline-only transport marker; concrete replay & fake endpoints arrive in `R-004` (`M3.2`).
pub trait ControllerTransport {
    fn transport_name(&self) -> &'static str;
    fn max_authority(&self) -> HardwareAuthorityLevel;
}

/// Null transport guaranteeing zero hardware traffic at `LEVEL 0`.
#[derive(Debug, Default, Clone, Copy)]
pub struct OfflineNullTransport;

impl ControllerTransport for OfflineNullTransport {
    fn transport_name(&self) -> &'static str {
        "offline-null"
    }

    fn max_authority(&self) -> HardwareAuthorityLevel {
        HardwareAuthorityLevel::Level0OfflineOnly
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_zero_denies_live_read_only_access() {
        let result = ensure_authority(
            HardwareAuthorityLevel::Level0OfflineOnly,
            HardwareAuthorityLevel::Level2ReadOnlyLive,
        );
        assert!(matches!(result, Err(ProtocolError::AuthorityDenied { .. })));
    }
}
