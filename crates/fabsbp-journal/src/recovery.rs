//! Pure recovery planner (`M6` / `R-007`) reconciling compiled `ExecutionPlan`,
//! durable journal state, failure class, and physical machine trust.
//!
//! Never executes recovery implicitly; produces an inspectable `RecoveryPlan`.

use crate::store::JournalReplaySummary;
use crate::{FailureClass, JobIdentity, JournalError, RecoveryStrategy};
use fabsbp_core::{Axis, EventId, MachineState, Point3Mm, ProgramState, TrustLevel};
use fabsbp_sbp::{ExecutionEventKind, ExecutionPlan};
use serde::{Deserialize, Serialize};

/// Safety classification of a candidate recovery entry point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecoveryPointSafety {
    /// Retracted at safe Z or operation boundary — preferred entry.
    Safe,
    /// Mid-cut entry requiring overlap re-cut and careful spindle/Z verification.
    Caution,
    /// Hazardous boundary (e.g. setup hook, probe, or unverified state) — never auto-selected.
    Unsafe,
}

/// Mandatory operator check required before re-arming a recovery plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecoveryCheckItem {
    pub code: String,
    pub label: String,
    pub required: bool,
}

/// Ordered safe re-entry action synthesized before resuming remaining plan events.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ReentryStep {
    VerifyAndRestoreModalState,
    RetractToSafeZ { z_mm: f64 },
    PositionXyAtSafeZ { target: Point3Mm },
    RestartSpindleAndWait { rpm: f64 },
    ControlledPlungeToEntryZ { z_mm: f64 },
}

/// Complete, inspectable recovery plan generated after an interruption.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecoveryPlan {
    pub strategy: RecoveryStrategy,
    pub failure_class: FailureClass,
    pub last_confirmed_event: Option<EventId>,
    pub resume_from_event_index: usize,
    pub resume_event_id: EventId,
    pub resume_source_line: usize,
    pub safety: RecoveryPointSafety,
    pub overlap_mm: f64,
    pub restored_program_state: ProgramState,
    pub skipped_non_replayable_hooks: usize,
    pub reentry_steps: Vec<ReentryStep>,
    pub required_operator_checks: Vec<RecoveryCheckItem>,
    pub warnings: Vec<String>,
}

/// Verifies that the current job/plan/profile matches the durable journal identity.
pub fn verify_job_identity(
    journal_id: &JobIdentity,
    current_id: &JobIdentity,
) -> Result<(), JournalError> {
    if journal_id.source_sha256 != current_id.source_sha256 {
        return Err(JournalError::IdentityMismatch(
            "empreinte SHA-256 du fichier .sbp modifiée".to_owned(),
        ));
    }
    if journal_id.plan_sha256 != current_id.plan_sha256 {
        return Err(JournalError::IdentityMismatch(
            "empreinte SHA-256 du plan compilé modifiée".to_owned(),
        ));
    }
    if journal_id.compiler_version != current_id.compiler_version {
        return Err(JournalError::IdentityMismatch(
            "version du compilateur OpenSBP modifiée".to_owned(),
        ));
    }
    if journal_id.profile_id != current_id.profile_id
        || journal_id.profile_revision != current_id.profile_revision
    {
        return Err(JournalError::IdentityMismatch(
            "profil machine ou révision modifiée".to_owned(),
        ));
    }
    if let (Some(j_sha), Some(c_sha)) = (&journal_id.profile_sha256, &current_id.profile_sha256) {
        if j_sha != c_sha {
            return Err(JournalError::IdentityMismatch(
                "empreinte SHA-256 du profil machine modifiée (même à révision constante)"
                    .to_owned(),
            ));
        }
    }
    // Before configurable contours, live jobs used the historical mode and default 0.02 mm setting.
    if journal_id.contour_mode.as_deref().unwrap_or("legacy")
        != current_id.contour_mode.as_deref().unwrap_or("legacy")
        || journal_id.contour_tolerance_um != current_id.contour_tolerance_um
        || journal_id.arc_chord_tolerance_um.unwrap_or(20)
            != current_id.arc_chord_tolerance_um.unwrap_or(20)
    {
        return Err(JournalError::IdentityMismatch(
            "mode ou tolérance de contour modifié".to_owned(),
        ));
    }
    Ok(())
}

fn is_xy_homed(machine: &MachineState) -> bool {
    machine.homed_axes.get(&Axis::X) == Some(&TrustLevel::Trusted)
        && machine.homed_axes.get(&Axis::Y) == Some(&TrustLevel::Trusted)
}

fn resolve_resume_start_index(
    plan: &ExecutionPlan,
    replay: &JournalReplaySummary,
) -> Result<(usize, usize), JournalError> {
    let mut resume_idx = match replay.last_confirmed_event {
        Some(id) => {
            let idx = plan
                .events
                .iter()
                .position(|ev| ev.id == id)
                .ok_or(JournalError::UnknownConfirmedEvent { event_id: id })?;
            let next = idx + 1;
            if next >= plan.events.len() {
                return Err(JournalError::NoResumableEventRemaining);
            }
            next
        }
        None => 0,
    };

    let mut skipped_hooks = 0_usize;
    while resume_idx < plan.events.len() && is_non_replayable(&plan.events[resume_idx].kind) {
        skipped_hooks += 1;
        resume_idx += 1;
    }
    if resume_idx >= plan.events.len() {
        return Err(JournalError::NoResumableEventRemaining);
    }
    Ok((resume_idx, skipped_hooks))
}

/// Plans a safe, inspectable recovery from a compiled `ExecutionPlan` and durable journal replay.
#[allow(clippy::too_many_lines)]
pub fn plan_recovery(
    plan: &ExecutionPlan,
    current_identity: &JobIdentity,
    replay: &JournalReplaySummary,
    failure_class: FailureClass,
    current_machine_state: &MachineState,
    overlap_mm: f64,
) -> Result<RecoveryPlan, JournalError> {
    verify_job_identity(&replay.identity, current_identity)?;
    if replay.completed {
        return Err(JournalError::JobAlreadyCompleted);
    }
    if plan.events.is_empty() {
        return Err(JournalError::EmptyPlan);
    }

    let (resume_idx, skipped_hooks) = resolve_resume_start_index(plan, replay)?;

    let target_event = &plan.events[resume_idx];
    let restored_program_state = plan
        .reconstruct_program_state_before(resume_idx)
        .unwrap_or_default();
    let safe_z_mm = plan.metadata_hints.declared_safe_z_mm.unwrap_or(20.0);

    let safety = classify_event_safety(&target_event.kind, &restored_program_state, safe_z_mm);

    let physical_trust_intact = is_xy_homed(current_machine_state)
        && current_machine_state.xy_work_origin_trust == TrustLevel::Trusted
        && current_machine_state.z_reference_trust == TrustLevel::Trusted;

    let legacy_profile_without_hash = replay.identity.profile_sha256.is_none();

    let effective_failure_class =
        if replay.controller_lost && matches!(failure_class, FailureClass::UiCrashOnly) {
            FailureClass::HostUsbDisconnect
        } else if replay.aborted && matches!(failure_class, FailureClass::UiCrashOnly) {
            FailureClass::EmergencyStopOrIntervention
        } else {
            failure_class
        };

    let can_fast_resume = matches!(effective_failure_class, FailureClass::UiCrashOnly)
        && physical_trust_intact
        && !replay.jogged_during_pause
        && !replay.truncated_trailing_line
        && !replay.controller_lost
        && !replay.aborted
        && !legacy_profile_without_hash;

    let strategy = if can_fast_resume {
        RecoveryStrategy::FastResume
    } else {
        RecoveryStrategy::GuidedRecovery
    };

    let mut reentry_steps = vec![
        ReentryStep::VerifyAndRestoreModalState,
        ReentryStep::RetractToSafeZ { z_mm: safe_z_mm },
        ReentryStep::PositionXyAtSafeZ {
            target: Point3Mm {
                x: restored_program_state.logical_position_mm.x,
                y: restored_program_state.logical_position_mm.y,
                z: safe_z_mm,
            },
        },
    ];
    if let Some(rpm) = restored_program_state.spindle_rpm_commanded {
        if restored_program_state.spindle_commanded_on {
            reentry_steps.push(ReentryStep::RestartSpindleAndWait { rpm });
        }
    }
    reentry_steps.push(ReentryStep::ControlledPlungeToEntryZ {
        z_mm: restored_program_state.logical_position_mm.z,
    });

    let required_operator_checks = build_operator_checks(
        strategy,
        effective_failure_class,
        current_machine_state,
        replay.jogged_during_pause,
    );

    let mut warnings = Vec::new();
    if replay.controller_lost {
        warnings.push(
            "Perte contrôleur / défaut matériel inscrit au journal : reprise rapide interdite, reprise guidée imposée."
                .to_owned(),
        );
    }
    if replay.aborted {
        warnings.push(
            "Abandon enregistré dans le journal : vérification complète en mode guidé obligatoire avant toute reprise."
                .to_owned(),
        );
    }
    if legacy_profile_without_hash {
        warnings.push(
            "Journal antérieur sans empreinte SHA-256 du profil : reprise guidée imposée par prudence."
                .to_owned(),
        );
    }
    if replay.truncated_trailing_line {
        warnings.push(
            "Dernière ligne du journal tronquée lors de l'incident : reprise dégradée en mode guidé."
                .to_owned(),
        );
    }
    if replay.jogged_during_pause {
        warnings.push(
            "Déplacement manuel effectué pendant la pause : ré-entrée sécurisée par Z sécurité obligatoire."
                .to_owned(),
        );
    }
    if replay.last_buffered_event != replay.last_confirmed_event {
        warnings.push(
            "Écart détecté entre dernier événement tamponné et dernier événement confirmé matériellement : reprise calée sur le dernier événement confirmé."
                .to_owned(),
        );
    }

    Ok(RecoveryPlan {
        strategy,
        failure_class: effective_failure_class,
        last_confirmed_event: replay.last_confirmed_event,
        resume_from_event_index: resume_idx,
        resume_event_id: target_event.id,
        resume_source_line: target_event.span.line,
        safety,
        overlap_mm: overlap_mm.max(0.0),
        restored_program_state,
        skipped_non_replayable_hooks: skipped_hooks,
        reentry_steps,
        required_operator_checks,
        warnings,
    })
}

const fn is_non_replayable(kind: &ExecutionEventKind) -> bool {
    matches!(
        kind,
        ExecutionEventKind::SetupHookIntent { .. } | ExecutionEventKind::ProgrammedPause { .. }
    )
}

fn classify_event_safety(
    kind: &ExecutionEventKind,
    state: &ProgramState,
    safe_z_mm: f64,
) -> RecoveryPointSafety {
    if is_non_replayable(kind) {
        return RecoveryPointSafety::Unsafe;
    }
    if matches!(kind, ExecutionEventKind::RapidMove { .. })
        || state.logical_position_mm.z >= safe_z_mm
    {
        RecoveryPointSafety::Safe
    } else {
        RecoveryPointSafety::Caution
    }
}

fn build_operator_checks(
    strategy: RecoveryStrategy,
    failure_class: FailureClass,
    machine_state: &MachineState,
    jogged_during_pause: bool,
) -> Vec<RecoveryCheckItem> {
    if strategy == RecoveryStrategy::FastResume {
        return vec![RecoveryCheckItem {
            code: "CONFIRM_CLEAR_PATH".to_owned(),
            label: "Zone autour de la fraise dégagée".to_owned(),
            required: true,
        }];
    }

    let mut checks = vec![
        RecoveryCheckItem {
            code: "CONFIRM_TOOL".to_owned(),
            label: "Fraise inspectée, intacte et correctement serrée".to_owned(),
            required: true,
        },
        RecoveryCheckItem {
            code: "CONFIRM_STOCK".to_owned(),
            label: "Brut immobile et bridage intact sur le plateau".to_owned(),
            required: true,
        },
    ];

    if !is_xy_homed(machine_state)
        || matches!(
            failure_class,
            FailureClass::ControllerPowerLoss | FailureClass::EmergencyStopOrIntervention
        )
    {
        checks.push(RecoveryCheckItem {
            code: "REHOME_XY".to_owned(),
            label: "Référencement XY (IN2/IN3) effectué".to_owned(),
            required: true,
        });
    }

    if machine_state.z_reference_trust != TrustLevel::Trusted
        || matches!(
            failure_class,
            FailureClass::ControllerPowerLoss
                | FailureClass::EmergencyStopOrIntervention
                | FailureClass::StockOrToolMoved
        )
    {
        checks.push(RecoveryCheckItem {
            code: "VERIFY_Z_REF".to_owned(),
            label: "Référence Z0 (Brut ou Plateau) revérifiée".to_owned(),
            required: true,
        });
    }

    if jogged_during_pause {
        checks.push(RecoveryCheckItem {
            code: "CONFIRM_REENTRY_CLEAR".to_owned(),
            label: "Trajectoire de ré-entrée sécurisée (Z sécu → XY → plongée) vérifiée".to_owned(),
            required: true,
        });
    }

    checks
}
