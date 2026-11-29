//! Durable execution journal and recovery plan boundary.
//!
//! Full persistence format (`ADR-0003`), checkpointing, and recovery planning
//! are implemented in `M6` (`R-007`) after `M4.2` clarifies V2xx execution
//! visibility.

use fabsbp_core::{EventId, HardwareAuthorityLevel};
use serde::{Deserialize, Serialize};

/// High-level recovery strategy produced by the future `RecoveryPlanner`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RecoveryStrategy {
    /// Physical trust intact; resume after verifying pose and modal state.
    FastResume,
    /// Physical trust lost or uncertain; require explicit operator checks and re-entry.
    GuidedRecovery,
}

/// Minimal structural header for a durable job session record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobIdentity {
    pub job_id: String,
    pub source_sha256: String,
    pub plan_sha256: String,
    pub profile_id: String,
    pub profile_revision: u32,
    pub authority_at_start: HardwareAuthorityLevel,
}

/// Semantic journal event stages (only emit stages the controller actually distinguishes).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum JournalRecordKind {
    JobLoaded,
    EventQueued(EventId),
    EventSent(EventId),
    EventAcknowledged(EventId),
    EventConfirmed(EventId),
    PauseRequested,
    PauseConfirmed,
    Resumed,
    Aborted,
    ControllerLost,
    JobCompleted,
}
