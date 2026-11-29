//! OpenSBP frontend parser, stateful interpreter, and deterministic `ExecutionPlan` compiler.
//!
//! Scaffold created in `M3.1` (`R-022`); full compiler implemented in `M5` (`R-006`).

use fabsbp_core::ProgramState;

/// Initial empty program state helper for offline tooling.
pub fn initial_program_state() -> ProgramState {
    ProgramState::default()
}
