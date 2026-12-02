//! Structured `M9A` (`R-012`) pre-job, tool-change, and post-job workflow evaluator & simulator.
//!
//! Strictly couples step readiness to real `MachineState` trust (never blind checkboxes),
//! supports `post_probe_retract` (`SafeZ` vs `TopLimitSwitch`), simulates tool-change
//! Z-only invalidation preserving XY trust, and records timestamped audit entries.

use fabsbp_core::{
    Axis, HardwareAuthorityLevel, MachineState, Point3Mm, TrustLevel, ZEstablishmentMethod,
    ZReferenceSurface,
};
use fabsbp_profile::{JobSetupRequirements, MachineProfile, PostProbeRetract, WorkflowAction};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Which structured workflow sequence an action belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkflowSequenceKind {
    PreJob,
    ToolChange,
    PostJob,
}

impl WorkflowSequenceKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PreJob => "pre_job",
            Self::ToolChange => "tool_change",
            Self::PostJob => "post_job",
        }
    }
}

/// Live evaluated status of one workflow step against true `MachineState` / `ControllerState`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum WorkflowStepStatus {
    Pending,
    Satisfied,
    Blocked { reason: String },
    Invalidated { reason: String },
}

/// Evaluated step DTO emitted to UI/CLI clients inside `DaemonSnapshot`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkflowStepDto {
    pub index: usize,
    pub action_kind: String,
    pub title: String,
    pub detail: String,
    pub required_authority: HardwareAuthorityLevel,
    pub diagram_kind: Option<String>,
    pub status: WorkflowStepStatus,
    pub executed_at_ms: Option<u64>,
}

/// Timestamped audit entry for every workflow step transition or invalidation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkflowLogEntryDto {
    pub timestamp_ms: u64,
    pub sequence: String,
    pub step_index: Option<usize>,
    pub action: String,
    pub detail: String,
}

/// Complete live state of the 3 structured workshop sequences (`M9A` / `R-012`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkflowSnapshotDto {
    pub pre_job_steps: Vec<WorkflowStepDto>,
    pub tool_change_steps: Vec<WorkflowStepDto>,
    pub post_job_steps: Vec<WorkflowStepDto>,
    pub pre_job_ready: bool,
    pub post_probe_retract: PostProbeRetract,
    pub recent_log: Vec<WorkflowLogEntryDto>,
}

/// Runtime tracker for operator confirmations, executed steps, and timestamped audit log.
#[derive(Debug, Default)]
pub struct WorkflowTracker {
    executed_steps: BTreeMap<(WorkflowSequenceKind, usize), u64>,
    log: Vec<WorkflowLogEntryDto>,
}

impl WorkflowTracker {
    /// Marks a specific sequence step as executed at `timestamp_ms` and appends an audit entry.
    pub fn record_step(
        &mut self,
        sequence: WorkflowSequenceKind,
        step_index: usize,
        action: impl Into<String>,
        detail: impl Into<String>,
        timestamp_ms: u64,
    ) {
        self.executed_steps
            .insert((sequence, step_index), timestamp_ms);
        self.push_log(WorkflowLogEntryDto {
            timestamp_ms,
            sequence: sequence.as_str().to_owned(),
            step_index: Some(step_index),
            action: action.into(),
            detail: detail.into(),
        });
    }

    /// Appends a non-step audit entry (e.g. tool-change Z invalidation).
    pub fn record_event(
        &mut self,
        sequence: &str,
        action: impl Into<String>,
        detail: impl Into<String>,
        timestamp_ms: u64,
    ) {
        self.push_log(WorkflowLogEntryDto {
            timestamp_ms,
            sequence: sequence.to_owned(),
            step_index: None,
            action: action.into(),
            detail: detail.into(),
        });
    }

    /// Clears recorded confirmations for a specific sequence (e.g. starting a new tool change).
    pub fn reset_sequence(&mut self, sequence: WorkflowSequenceKind) {
        self.executed_steps.retain(|(seq, _), _| *seq != sequence);
    }

    /// Clears all step execution markers (e.g. when switching machine profile).
    pub fn reset_all_steps(&mut self) {
        self.executed_steps.clear();
    }

    fn push_log(&mut self, entry: WorkflowLogEntryDto) {
        self.log.push(entry);
        if self.log.len() > 30 {
            let drain = self.log.len() - 30;
            self.log.drain(0..drain);
        }
    }

    /// Evaluates all 3 structured sequences strictly against live `MachineState` & `MachineProfile`.
    #[must_use]
    pub fn snapshot(
        &self,
        profile: &MachineProfile,
        requirements: &JobSetupRequirements,
        machine: &MachineState,
        declared_job_z_surface: Option<ZReferenceSurface>,
        dust_active: bool,
        spindle_running: bool,
    ) -> WorkflowSnapshotDto {
        let effective_z = declared_job_z_surface.unwrap_or(requirements.required_z_surface);

        let pre_job_steps = evaluate_sequence(
            WorkflowSequenceKind::PreJob,
            &profile.workflow.pre_job_actions,
            profile,
            machine,
            effective_z,
            dust_active,
            spindle_running,
            &self.executed_steps,
        );
        let tool_change_steps = evaluate_sequence(
            WorkflowSequenceKind::ToolChange,
            &profile.workflow.tool_change_actions,
            profile,
            machine,
            effective_z,
            dust_active,
            spindle_running,
            &self.executed_steps,
        );
        let post_job_steps = evaluate_sequence(
            WorkflowSequenceKind::PostJob,
            &profile.workflow.post_job_actions,
            profile,
            machine,
            effective_z,
            dust_active,
            spindle_running,
            &self.executed_steps,
        );

        let pre_job_ready = pre_job_steps
            .iter()
            .all(|s| matches!(s.status, WorkflowStepStatus::Satisfied));

        WorkflowSnapshotDto {
            pre_job_steps,
            tool_change_steps,
            post_job_steps,
            pre_job_ready,
            post_probe_retract: profile.workflow.post_probe_retract,
            recent_log: self.log.clone(),
        }
    }
}

/// Stable snake_case name of a typed `WorkflowAction`.
#[must_use]
pub fn action_kind_str(action: &WorkflowAction) -> &'static str {
    match action {
        WorkflowAction::VerifyHomingXy => "verify_homing_xy",
        WorkflowAction::VerifyXyOrigin => "verify_xy_origin",
        WorkflowAction::EstablishZReference { .. } => "establish_z_reference",
        WorkflowAction::ConfirmToolAndFixtures => "confirm_tool_and_fixtures",
        WorkflowAction::OperatorConfirmation { .. } => "operator_confirmation",
        WorkflowAction::StartDustExtraction => "start_dust_extraction",
        WorkflowAction::StopDustExtraction => "stop_dust_extraction",
        WorkflowAction::StartSpindleVfd => "start_spindle_vfd",
        WorkflowAction::StopSpindleVfd => "stop_spindle_vfd",
        WorkflowAction::SafeRetractZ => "safe_retract_z",
        WorkflowAction::RetractZToTopSwitch => "retract_z_to_top_switch",
        WorkflowAction::MoveToPark => "move_to_park",
        WorkflowAction::MoveToToolChangePosition => "move_to_tool_change_position",
    }
}

/// Default park coordinates when none are explicitly set on the profile.
#[must_use]
pub fn effective_park_position(profile: &MachineProfile) -> Point3Mm {
    profile.workshop.park_position_mm.unwrap_or(Point3Mm {
        x: (profile.capabilities.envelope_mm.x_max_mm.value() * 0.5).clamp(0.0, 600.0),
        y: (profile.capabilities.envelope_mm.y_max_mm.value() - 100.0).max(0.0),
        z: 100.0_f64.min(profile.capabilities.envelope_mm.z_travel_mm.value()),
    })
}

/// Default tool-change coordinates when none are explicitly set on the profile.
#[must_use]
pub fn effective_tool_change_position(profile: &MachineProfile) -> Point3Mm {
    profile
        .workshop
        .tool_change_position_mm
        .unwrap_or(Point3Mm {
            x: (profile.capabilities.envelope_mm.x_max_mm.value() * 0.5).clamp(0.0, 600.0),
            y: 80.0_f64.min(profile.capabilities.envelope_mm.y_max_mm.value()),
            z: 100.0_f64.min(profile.capabilities.envelope_mm.z_travel_mm.value()),
        })
}

#[allow(clippy::too_many_arguments)]
fn evaluate_sequence(
    sequence: WorkflowSequenceKind,
    actions: &[WorkflowAction],
    profile: &MachineProfile,
    machine: &MachineState,
    required_z_surface: ZReferenceSurface,
    dust_active: bool,
    spindle_running: bool,
    executed_steps: &BTreeMap<(WorkflowSequenceKind, usize), u64>,
) -> Vec<WorkflowStepDto> {
    actions
        .iter()
        .enumerate()
        .map(|(index, action)| {
            let executed_at_ms = executed_steps.get(&(sequence, index)).copied();
            let (title, detail, diagram_kind) =
                describe_action(action, profile, required_z_surface);
            let status = evaluate_action_status(
                action,
                profile,
                machine,
                required_z_surface,
                dust_active,
                spindle_running,
                executed_at_ms,
            );
            WorkflowStepDto {
                index,
                action_kind: action_kind_str(action).to_owned(),
                title,
                detail,
                required_authority: action.required_authority(),
                diagram_kind: diagram_kind.map(str::to_owned),
                status,
                executed_at_ms,
            }
        })
        .collect()
}

#[allow(clippy::too_many_lines)]
fn describe_action(
    action: &WorkflowAction,
    profile: &MachineProfile,
    required_z_surface: ZReferenceSurface,
) -> (String, String, Option<&'static str>) {
    let surface_lbl = match required_z_surface {
        ZReferenceSurface::StockTop => "Dessus du brut",
        ZReferenceSurface::Spoilboard => "Plateau / martyr",
    };
    let dust_pin = profile
        .workshop
        .dust_extraction
        .output_pin
        .as_ref()
        .map_or(5, fabsbp_profile::MeasuredValue::value);
    let retract_note = match profile.workflow.post_probe_retract {
        PostProbeRetract::SafeZ => "remontée SafeZ",
        PostProbeRetract::TopLimitSwitch => "remontée fin de course Z haut",
    };

    match action {
        WorkflowAction::VerifyHomingXy => (
            "Référencement machine XY".to_owned(),
            "Fins de course inductifs X (IN2) et Y (IN3) — Z sans capteur".to_owned(),
            Some("axes"),
        ),
        WorkflowAction::VerifyXyOrigin => (
            "Origine travail X0 / Y0".to_owned(),
            "Positionner X0 et Y0 indépendamment de Z0".to_owned(),
            Some("xy_origin"),
        ),
        WorkflowAction::EstablishZReference { method } => {
            let method_lbl = match method {
                ZEstablishmentMethod::MotorizedZPlate => {
                    let th = profile
                        .workshop
                        .z_plate
                        .as_ref()
                        .map_or(3.2, |p| p.thickness_mm.value());
                    format!("platine Z {th:.2} mm puis {retract_note}")
                }
                ZEstablishmentMethod::ManualShimOrPaper => {
                    format!("cale ou papier puis {retract_note}")
                }
            };
            (
                format!("Référence Z0 ({surface_lbl})"),
                format!("Établir Z0 sur {surface_lbl} ({method_lbl})"),
                Some(if matches!(method, ZEstablishmentMethod::MotorizedZPlate) {
                    "z_plate"
                } else {
                    "z_reference"
                }),
            )
        }
        WorkflowAction::ConfirmToolAndFixtures => (
            "Vérifier fraise, pince & bridage".to_owned(),
            "Confirmer le serrage outil, le bridage pièce et le retrait de la platine Z".to_owned(),
            Some("z_reference"),
        ),
        WorkflowAction::OperatorConfirmation { prompt } => {
            ("Confirmation opérateur".to_owned(), prompt.clone(), None)
        }
        WorkflowAction::StartDustExtraction => (
            format!("Allumer l’aspiration (OUT{dust_pin})"),
            format!(
                "Mise en route aspiration sur OUT{dust_pin} (temporisation {} s)",
                profile.workshop.dust_extraction.spinup_delay_seconds
            ),
            None,
        ),
        WorkflowAction::StopDustExtraction => (
            format!("Arrêter l’aspiration (OUT{dust_pin})"),
            format!("Coupure propre de la sortie aspiration OUT{dust_pin}"),
            None,
        ),
        WorkflowAction::StartSpindleVfd => (
            "Démarrer la broche VFD".to_owned(),
            "Mise en rotation HSD (COM7 + OUT1)".to_owned(),
            None,
        ),
        WorkflowAction::StopSpindleVfd => (
            "Arrêter la broche VFD".to_owned(),
            "Confirmation d’arrêt broche avant toute intervention".to_owned(),
            None,
        ),
        WorkflowAction::SafeRetractZ => (
            "Remonter Z en sécurité (SafeZ)".to_owned(),
            "Dégagement vertical au-dessus de la pièce et des brides".to_owned(),
            Some("z_reference"),
        ),
        WorkflowAction::RetractZToTopSwitch => (
            "Remonter Z au fin de course haut".to_owned(),
            "Dégagement maximal en haut de course Z (nécessite capteur Z)".to_owned(),
            Some("axes"),
        ),
        WorkflowAction::MoveToPark => {
            let p = effective_park_position(profile);
            (
                "Déplacer en position de parcage".to_owned(),
                format!(
                    "Dégagement vers X={:.0} · Y={:.0} · Z={:.0} mm",
                    p.x, p.y, p.z
                ),
                Some("axes"),
            )
        }
        WorkflowAction::MoveToToolChangePosition => {
            let p = effective_tool_change_position(profile);
            (
                "Aller en position changement d’outil".to_owned(),
                format!(
                    "Accès clés en X={:.0} · Y={:.0} · Z={:.0} mm",
                    p.x, p.y, p.z
                ),
                Some("axes"),
            )
        }
    }
}

#[allow(clippy::too_many_lines)]
fn evaluate_action_status(
    action: &WorkflowAction,
    profile: &MachineProfile,
    machine: &MachineState,
    required_z_surface: ZReferenceSurface,
    dust_active: bool,
    spindle_running: bool,
    executed_at_ms: Option<u64>,
) -> WorkflowStepStatus {
    match action {
        WorkflowAction::VerifyHomingXy => {
            let x_ok = machine.homed_axes.get(&Axis::X) == Some(&TrustLevel::Trusted);
            let y_ok = machine.homed_axes.get(&Axis::Y) == Some(&TrustLevel::Trusted);
            if x_ok && y_ok {
                WorkflowStepStatus::Satisfied
            } else {
                WorkflowStepStatus::Pending
            }
        }
        WorkflowAction::VerifyXyOrigin => match &machine.xy_work_origin_trust {
            TrustLevel::Trusted => WorkflowStepStatus::Satisfied,
            TrustLevel::Unknown => WorkflowStepStatus::Pending,
            TrustLevel::Invalidated { reason } => WorkflowStepStatus::Invalidated {
                reason: reason.clone(),
            },
        },
        WorkflowAction::EstablishZReference { method } => {
            if *method == ZEstablishmentMethod::MotorizedZPlate
                && !profile.workshop.z_plate.as_ref().is_some_and(|p| p.enabled)
            {
                return WorkflowStepStatus::Blocked {
                    reason: "Platine Z désactivée dans le profil".to_owned(),
                };
            }
            if profile.workflow.post_probe_retract == PostProbeRetract::TopLimitSwitch
                && !profile.workshop.homing.z_has_switch
            {
                return WorkflowStepStatus::Blocked {
                    reason: "Remontée fin de course Z haut impossible sans capteur Z".to_owned(),
                };
            }
            match &machine.z_reference_trust {
                TrustLevel::Trusted => {
                    if machine.z_reference_surface == Some(required_z_surface) {
                        WorkflowStepStatus::Satisfied
                    } else {
                        WorkflowStepStatus::Blocked {
                            reason: format!(
                                "Discordance Z0 : établi sur {:?}, requis {:?}",
                                machine.z_reference_surface, required_z_surface
                            ),
                        }
                    }
                }
                TrustLevel::Unknown => WorkflowStepStatus::Pending,
                TrustLevel::Invalidated { reason } => WorkflowStepStatus::Invalidated {
                    reason: reason.clone(),
                },
            }
        }
        WorkflowAction::ConfirmToolAndFixtures => {
            if machine.tool_confirmed && machine.fixture_confirmed {
                WorkflowStepStatus::Satisfied
            } else {
                WorkflowStepStatus::Pending
            }
        }
        WorkflowAction::StartDustExtraction => {
            if dust_active {
                WorkflowStepStatus::Satisfied
            } else {
                WorkflowStepStatus::Pending
            }
        }
        WorkflowAction::StopDustExtraction => {
            if executed_at_ms.is_some() && !dust_active {
                WorkflowStepStatus::Satisfied
            } else {
                WorkflowStepStatus::Pending
            }
        }
        WorkflowAction::StopSpindleVfd => {
            if !spindle_running
                && (executed_at_ms.is_some() || machine.spindle_physically_stopped_known)
            {
                WorkflowStepStatus::Satisfied
            } else {
                WorkflowStepStatus::Pending
            }
        }
        WorkflowAction::StartSpindleVfd => {
            if spindle_running || executed_at_ms.is_some() {
                WorkflowStepStatus::Satisfied
            } else {
                WorkflowStepStatus::Pending
            }
        }
        WorkflowAction::RetractZToTopSwitch => {
            if !profile.workshop.homing.z_has_switch {
                WorkflowStepStatus::Blocked {
                    reason: "Aucun capteur de fin de course Z haut configuré".to_owned(),
                }
            } else if executed_at_ms.is_some() {
                WorkflowStepStatus::Satisfied
            } else {
                WorkflowStepStatus::Pending
            }
        }
        WorkflowAction::OperatorConfirmation { .. }
        | WorkflowAction::SafeRetractZ
        | WorkflowAction::MoveToPark
        | WorkflowAction::MoveToToolChangePosition => {
            if executed_at_ms.is_some() {
                WorkflowStepStatus::Satisfied
            } else {
                WorkflowStepStatus::Pending
            }
        }
    }
}
