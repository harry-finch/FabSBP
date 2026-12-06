//! Durable execution journal, crash-tolerant replay, and safe recovery planner (`M6` / `R-007`).

pub mod recovery;
pub mod store;

pub use recovery::{
    plan_recovery, verify_job_identity, RecoveryCheckItem, RecoveryPlan, RecoveryPointSafety,
    ReentryStep,
};
pub use store::{
    allocate_unique_journal_path, default_journal_dir, load_journal, AppendJournal,
    ExecutionCheckpoint, JournalEntry, JournalReplaySummary,
};

use fabsbp_core::{EventId, HardwareAuthorityLevel};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Errors returned by the durable journal and recovery planner.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum JournalError {
    #[error("erreur d'entrée/sortie du journal : {0}")]
    Io(String),
    #[error("erreur de sérialisation du journal : {0}")]
    Serde(String),
    #[error("journal corrompu à la ligne {line} : {detail}")]
    CorruptJournal { line: usize, detail: String },
    #[error(
        "discontinuité de séquence du journal à la ligne {line} (attendu {expected}, lu {found})"
    )]
    SequenceDiscontinuity {
        expected: u64,
        found: u64,
        line: usize,
    },
    #[error("en-tête JobLoaded (identité du job) absent du journal")]
    MissingJobIdentity,
    #[error("en-tête JobLoaded dupliqué à la ligne {line}")]
    DuplicateJobIdentity { line: usize },
    #[error("événement confirmé {event_id:?} introuvable dans le plan d'exécution")]
    UnknownConfirmedEvent { event_id: EventId },
    #[error("identité incompatible pour reprise automatique : {0}")]
    IdentityMismatch(String),
    #[error("le job est déjà terminé dans le journal")]
    JobAlreadyCompleted,
    #[error("le plan d'exécution est vide")]
    EmptyPlan,
    #[error("aucun événement reprenable restant après filtrage des hooks non rejouables")]
    NoResumableEventRemaining,
}

/// High-level recovery strategy produced by the `RecoveryPlanner`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecoveryStrategy {
    /// Physical trust intact; resume after verifying pose and modal state.
    FastResume,
    /// Physical trust lost or uncertain; require explicit operator checks and re-entry.
    GuidedRecovery,
}

/// Failure classes determining which physical states remain trustworthy (`recovery-safety.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FailureClass {
    UiCrashOnly,
    DaemonCrash,
    HostUsbDisconnect,
    ControllerPowerLoss,
    EmergencyStopOrIntervention,
    StockOrToolMoved,
}

/// Durable identity header binding a journal strictly to one source, compiled plan, and profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobIdentity {
    pub job_id: String,
    pub source_sha256: String,
    pub plan_sha256: String,
    pub compiler_version: String,
    pub profile_id: String,
    pub profile_revision: u32,
    /// Full SHA-256 of canonical profile TOML (`AUD-109`); `None` only in legacy pre-audit journals.
    #[serde(default)]
    pub profile_sha256: Option<String>,
    /// Contour mode active when the job started (`legacy`, `exact_stop`, `blended`) (`R-034`).
    #[serde(default)]
    pub contour_mode: Option<String>,
    /// Contour blend deviation tolerance in micrometres (`µm`), if applicable (`R-034`).
    #[serde(default)]
    pub contour_tolerance_um: Option<u32>,
    /// Configured arc chord tolerance in µm, absent in older headers.
    #[serde(default)]
    pub arc_chord_tolerance_um: Option<u32>,
    pub authority_at_start: HardwareAuthorityLevel,
}

/// Semantic journal event stages distinguishing controller buffering (`ACK6`) from physical
/// execution confirmation (`ST50`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum JournalRecordKind {
    JobLoaded(JobIdentity),
    EventBuffered(EventId),
    EventConfirmed(EventId),
    Checkpoint(Box<ExecutionCheckpoint>),
    PauseRequested,
    PauseConfirmed,
    ManualInterventionDuringPause,
    FeedOverrideChanged(u16),
    Resumed,
    Aborted,
    ControllerLost,
    JobCompleted,
    WorkflowStepExecuted {
        sequence: String,
        step_index: usize,
        action: String,
        detail: String,
    },
    ToolChangeInvalidatedZ {
        reason: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use fabsbp_core::{MachineState, TrustLevel, ZReferenceSurface};
    use fabsbp_sbp::compile_sbp;
    use std::io::Write;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_journal_path(name: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        std::env::temp_dir().join(format!("fabsbp-journal-{name}-{nanos}.ndjson"))
    }

    fn sample_plan() -> fabsbp_sbp::ExecutionPlan {
        let src = "SA\nVD,,,1\n&PWZorigin = Material Surface\n&PWSafeZ = 10\nC6\nTR,14000\nMS,30,10\nJZ,10\nM3,20,0,-2\nM3,20,40,-2\nJZ,10\nEND\n";
        compile_sbp("sample.sbp", src).expect("sample compiles")
    }

    fn identity_for(plan: &fabsbp_sbp::ExecutionPlan) -> JobIdentity {
        JobIdentity {
            job_id: "job-001".to_owned(),
            source_sha256: plan.source_sha256.clone(),
            plan_sha256: plan.plan_sha256.clone(),
            compiler_version: plan.compiler_version.clone(),
            profile_id: "shopbot-prs-atelier".to_owned(),
            profile_revision: 3,
            profile_sha256: Some("abc123profilehash".to_owned()),
            contour_mode: Some("legacy".to_owned()),
            contour_tolerance_um: None,
            arc_chord_tolerance_um: None,
            authority_at_start: HardwareAuthorityLevel::Level0OfflineOnly,
        }
    }

    #[test]
    fn journal_survives_truncated_trailing_line_and_plans_guided_recovery() {
        let plan = sample_plan();
        let identity = identity_for(&plan);
        let path = temp_journal_path("crash");

        let mut journal = AppendJournal::create(&path, &identity, 1000).unwrap();
        let confirmed_ev = plan.events[3].id;
        let buffered_ev = plan.events[5].id;
        journal
            .append(1100, JournalRecordKind::EventBuffered(confirmed_ev), false)
            .unwrap();
        journal
            .append(1200, JournalRecordKind::EventConfirmed(confirmed_ev), true)
            .unwrap();
        journal
            .append(1250, JournalRecordKind::EventBuffered(buffered_ev), false)
            .unwrap();
        drop(journal);

        // Simulate abrupt power loss mid-JSON write on the final line.
        let mut raw = std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap();
        raw.write_all(b"{\"seq\":5,\"timestamp_ms\":1300,\"kind\":")
            .unwrap();
        drop(raw);

        let replay = load_journal(&path).unwrap();
        let _ = std::fs::remove_file(&path);

        assert!(replay.truncated_trailing_line);
        assert_eq!(replay.last_confirmed_event, Some(confirmed_ev));
        assert_eq!(replay.last_buffered_event, Some(buffered_ev));

        let machine_state = MachineState::default(); // untrusted after power loss
        let rec = plan_recovery(
            &plan,
            &identity,
            &replay,
            FailureClass::ControllerPowerLoss,
            &machine_state,
            5.0,
        )
        .unwrap();

        assert_eq!(rec.strategy, RecoveryStrategy::GuidedRecovery);
        assert!(rec
            .required_operator_checks
            .iter()
            .any(|c| c.code == "REHOME_XY"));
        assert!(rec
            .required_operator_checks
            .iter()
            .any(|c| c.code == "VERIFY_Z_REF"));
        assert!(rec.warnings.len() >= 2);
    }

    #[test]
    fn refuses_recovery_when_source_or_profile_identity_changed() {
        let plan = sample_plan();
        let identity = identity_for(&plan);
        let path = temp_journal_path("mismatch");
        let _journal = AppendJournal::create(&path, &identity, 1000).unwrap();
        let replay = load_journal(&path).unwrap();
        let _ = std::fs::remove_file(&path);

        let mut drifted = identity;
        drifted.profile_revision = 4;
        let err = plan_recovery(
            &plan,
            &drifted,
            &replay,
            FailureClass::UiCrashOnly,
            &MachineState::default(),
            0.0,
        )
        .unwrap_err();
        assert!(matches!(err, JournalError::IdentityMismatch(_)));
    }

    #[test]
    fn allows_fast_resume_only_for_ui_crash_with_intact_physical_trust() {
        let plan = sample_plan();
        let identity = identity_for(&plan);
        let path = temp_journal_path("fast");
        let mut journal = AppendJournal::create(&path, &identity, 1000).unwrap();
        journal
            .append(
                1100,
                JournalRecordKind::EventConfirmed(plan.events[2].id),
                true,
            )
            .unwrap();
        let replay = load_journal(&path).unwrap();
        let _ = std::fs::remove_file(&path);

        let mut trusted = MachineState::default();
        trusted
            .homed_axes
            .insert(fabsbp_core::Axis::X, TrustLevel::Trusted);
        trusted
            .homed_axes
            .insert(fabsbp_core::Axis::Y, TrustLevel::Trusted);
        trusted.xy_work_origin_trust = TrustLevel::Trusted;
        trusted.z_reference_trust = TrustLevel::Trusted;
        trusted.z_reference_surface = Some(ZReferenceSurface::StockTop);

        let rec = plan_recovery(
            &plan,
            &identity,
            &replay,
            FailureClass::UiCrashOnly,
            &trusted,
            0.0,
        )
        .unwrap();
        assert_eq!(rec.strategy, RecoveryStrategy::FastResume);
        assert_eq!(rec.required_operator_checks.len(), 1);
    }

    #[test]
    fn rejects_unknown_confirmed_event_instead_of_rewinding_to_zero() {
        let plan = sample_plan();
        let identity = identity_for(&plan);
        let path = temp_journal_path("unknown-ev");
        let mut journal = AppendJournal::create_exclusive(&path, &identity, 1000).unwrap();
        let bogus_id = EventId(999_999);
        journal
            .append(1100, JournalRecordKind::EventConfirmed(bogus_id), true)
            .unwrap();
        let replay = load_journal(&path).unwrap();
        let _ = std::fs::remove_file(&path);

        let err = plan_recovery(
            &plan,
            &identity,
            &replay,
            FailureClass::DaemonCrash,
            &MachineState::default(),
            0.0,
        )
        .unwrap_err();
        assert_eq!(
            err,
            JournalError::UnknownConfirmedEvent { event_id: bogus_id }
        );
    }

    #[test]
    fn rejects_resume_when_last_event_is_already_confirmed_without_replaying_it() {
        let plan = sample_plan();
        let identity = identity_for(&plan);
        let path = temp_journal_path("last-ev");
        let mut journal = AppendJournal::create_exclusive(&path, &identity, 1000).unwrap();
        let last_ev = plan.events.last().expect("non-empty plan").id;
        journal
            .append(1100, JournalRecordKind::EventConfirmed(last_ev), true)
            .unwrap();
        let replay = load_journal(&path).unwrap();
        let _ = std::fs::remove_file(&path);

        let err = plan_recovery(
            &plan,
            &identity,
            &replay,
            FailureClass::DaemonCrash,
            &MachineState::default(),
            0.0,
        )
        .unwrap_err();
        assert_eq!(err, JournalError::NoResumableEventRemaining);
    }

    #[test]
    fn detects_sequence_gap_or_duplicate_in_journal() {
        let plan = sample_plan();
        let identity = identity_for(&plan);
        let path = temp_journal_path("seq-gap");
        let journal = AppendJournal::create_exclusive(&path, &identity, 1000).unwrap();
        drop(journal);

        // Append a valid JSON line skipping seq 2 (jumping straight to seq 4).
        let bogus = JournalEntry {
            seq: 4,
            timestamp_ms: 1200,
            kind: JournalRecordKind::PauseRequested,
        };
        let mut raw = std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap();
        writeln!(raw, "{}", serde_json::to_string(&bogus).unwrap()).unwrap();
        drop(raw);

        let err = load_journal(&path).unwrap_err();
        let _ = std::fs::remove_file(&path);
        assert_eq!(
            err,
            JournalError::SequenceDiscontinuity {
                expected: 2,
                found: 4,
                line: 2,
            }
        );
    }

    #[test]
    fn create_exclusive_refuses_to_overwrite_existing_journal() {
        let plan = sample_plan();
        let identity = identity_for(&plan);
        let path = temp_journal_path("exclusive");
        let _first = AppendJournal::create_exclusive(&path, &identity, 1000).unwrap();
        let err = AppendJournal::create_exclusive(&path, &identity, 2000).unwrap_err();
        let _ = std::fs::remove_file(&path);
        assert!(matches!(err, JournalError::Io(_)));
    }

    #[test]
    fn rejects_duplicate_job_loaded_header_in_journal() {
        let plan = sample_plan();
        let identity = identity_for(&plan);
        let path = temp_journal_path("dup-header");
        let mut journal = AppendJournal::create_exclusive(&path, &identity, 1000).unwrap();
        let mut altered = identity.clone();
        altered.job_id = "hijacked.sbp".to_owned();
        journal
            .append(1100, JournalRecordKind::JobLoaded(altered), true)
            .unwrap();
        drop(journal);

        let err = load_journal(&path).unwrap_err();
        let _ = std::fs::remove_file(&path);
        assert_eq!(err, JournalError::DuplicateJobIdentity { line: 2 });
    }

    #[test]
    fn controller_lost_or_aborted_in_journal_forbids_fast_resume_even_for_ui_crash_caller() {
        let plan = sample_plan();
        let identity = identity_for(&plan);

        let mut trusted = MachineState::default();
        trusted
            .homed_axes
            .insert(fabsbp_core::Axis::X, TrustLevel::Trusted);
        trusted
            .homed_axes
            .insert(fabsbp_core::Axis::Y, TrustLevel::Trusted);
        trusted.trust_xy_work_origin();
        trusted.z_reference_trust = TrustLevel::Trusted;
        trusted.z_reference_surface = Some(ZReferenceSurface::StockTop);

        for (tag, incident) in [
            ("ctrl-lost", JournalRecordKind::ControllerLost),
            ("aborted", JournalRecordKind::Aborted),
        ] {
            let path = temp_journal_path(tag);
            let mut journal = AppendJournal::create_exclusive(&path, &identity, 1000).unwrap();
            journal
                .append(
                    1100,
                    JournalRecordKind::EventConfirmed(plan.events[2].id),
                    false,
                )
                .unwrap();
            journal
                .append(1200, JournalRecordKind::PauseConfirmed, false)
                .unwrap();
            journal.append(1300, incident, true).unwrap();
            drop(journal);

            let replay = load_journal(&path).unwrap();
            let _ = std::fs::remove_file(&path);
            assert!(!replay.paused_cleanly);

            let rec = plan_recovery(
                &plan,
                &identity,
                &replay,
                FailureClass::UiCrashOnly,
                &trusted,
                0.0,
            )
            .expect("plans guided recovery");
            assert_eq!(
                rec.strategy,
                RecoveryStrategy::GuidedRecovery,
                "{tag} in journal MUST forbid FastResume even if caller claims UiCrashOnly (`AUD-105`)"
            );
            assert!(!rec.warnings.is_empty());
        }
    }

    #[test]
    fn profile_sha256_mismatch_at_constant_revision_is_refused_and_legacy_none_forces_guided() {
        let plan = sample_plan();
        let identity = identity_for(&plan);
        let path = temp_journal_path("prof-sha");
        let mut journal = AppendJournal::create_exclusive(&path, &identity, 1000).unwrap();
        journal
            .append(
                1100,
                JournalRecordKind::EventConfirmed(plan.events[2].id),
                true,
            )
            .unwrap();
        let replay = load_journal(&path).unwrap();
        let _ = std::fs::remove_file(&path);

        // 1-byte profile edit at SAME revision MUST be rejected (`AUD-109`).
        let mut edited_same_rev = identity.clone();
        edited_same_rev.profile_sha256 = Some("modified-1-byte-hash".to_owned());
        let err = plan_recovery(
            &plan,
            &edited_same_rev,
            &replay,
            FailureClass::UiCrashOnly,
            &MachineState::default(),
            0.0,
        )
        .unwrap_err();
        assert!(matches!(err, JournalError::IdentityMismatch(_)));

        // Legacy journal without `profile_sha256` (`None`) degrades safely to GuidedRecovery.
        let mut legacy_id = identity.clone();
        legacy_id.profile_sha256 = None;
        let legacy_path = temp_journal_path("legacy-prof");
        let mut lj = AppendJournal::create_exclusive(&legacy_path, &legacy_id, 1000).unwrap();
        lj.append(
            1100,
            JournalRecordKind::EventConfirmed(plan.events[2].id),
            true,
        )
        .unwrap();
        let legacy_replay = load_journal(&legacy_path).unwrap();
        let _ = std::fs::remove_file(&legacy_path);

        let mut trusted = MachineState::default();
        trusted
            .homed_axes
            .insert(fabsbp_core::Axis::X, TrustLevel::Trusted);
        trusted
            .homed_axes
            .insert(fabsbp_core::Axis::Y, TrustLevel::Trusted);
        trusted.trust_xy_work_origin();
        trusted.z_reference_trust = TrustLevel::Trusted;
        trusted.z_reference_surface = Some(ZReferenceSurface::StockTop);

        let rec = plan_recovery(
            &plan,
            &identity,
            &legacy_replay,
            FailureClass::UiCrashOnly,
            &trusted,
            0.0,
        )
        .expect("legacy journal plans guided recovery");
        assert_eq!(rec.strategy, RecoveryStrategy::GuidedRecovery);
    }
}
