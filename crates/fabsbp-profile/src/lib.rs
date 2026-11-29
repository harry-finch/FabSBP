//! Versioned `MachineProfile` TOML model and `JobSetupRequirements` / `JobSetupState` resolver.
//!
//! Scaffold created in `M3.1` (`R-022`); full profile and setup contracts implemented in `M7A` (`R-009`).

use fabsbp_core::JobSetupState;

/// Returns an unready default setup state until evaluated against a machine profile.
pub fn default_setup_state() -> JobSetupState {
    JobSetupState::default()
}
