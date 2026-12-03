use fabsbp_core::{
    Axis, JobSetupState, MachineState, SetupCheckStatus, TrustLevel, ZEstablishmentMethod,
    ZReferenceSurface,
};
use serde::{Deserialize, Serialize};

use crate::{validate_profile, MachineProfile};

/// Resolved setup requirements for a specific job run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobSetupRequirements {
    pub required_homing_axes: Vec<Axis>,
    pub require_xy_origin: bool,
    pub required_z_surface: ZReferenceSurface,
    pub required_z_method: ZEstablishmentMethod,
    pub require_tool_and_fixture_check: bool,
    pub require_dust_extraction_ready: bool,
}

/// Optional per-job override that never mutates the underlying `MachineProfile`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobSetupOverride {
    pub required_homing_axes: Option<Vec<Axis>>,
    pub required_z_surface: Option<ZReferenceSurface>,
    pub required_z_method: Option<ZEstablishmentMethod>,
    pub require_dust_extraction_ready: Option<bool>,
}

/// Resolves job setup requirements from a base profile and an optional non-mutating override.
pub fn resolve_requirements(
    profile: &MachineProfile,
    job_override: Option<&JobSetupOverride>,
) -> JobSetupRequirements {
    let mut axes = Vec::new();
    if profile.workflow.require_xy_homing {
        axes.push(Axis::X);
        axes.push(Axis::Y);
    }

    let mut req = JobSetupRequirements {
        required_homing_axes: axes,
        require_xy_origin: true,
        required_z_surface: profile.workflow.default_z_surface,
        required_z_method: profile.workflow.default_z_method,
        require_tool_and_fixture_check: true,
        require_dust_extraction_ready: profile.workshop.dust_extraction.wired,
    };

    if let Some(ov) = job_override {
        if let Some(ov_axes) = &ov.required_homing_axes {
            req.required_homing_axes.clone_from(ov_axes);
        }
        if let Some(surface) = ov.required_z_surface {
            req.required_z_surface = surface;
        }
        if let Some(method) = ov.required_z_method {
            req.required_z_method = method;
        }
        if let Some(dust) = ov.require_dust_extraction_ready {
            req.require_dust_extraction_ready = dust;
        }
    }

    req
}

fn evaluate_homing_check(
    profile: &MachineProfile,
    requirements: &JobSetupRequirements,
    machine: &MachineState,
    blocking_reasons: &mut Vec<String>,
) -> SetupCheckStatus {
    if requirements.required_homing_axes.is_empty() {
        return SetupCheckStatus::NotRequired;
    }
    let mut unsupported_axes = Vec::new();
    let mut untrusted_axes = Vec::new();
    for &axis in &requirements.required_homing_axes {
        if !profile.workshop.homing.has_switch(axis) {
            unsupported_axes.push(format!("{axis:?}"));
        } else if machine.homed_axes.get(&axis) != Some(&TrustLevel::Trusted) {
            untrusted_axes.push(format!("{axis:?}"));
        }
    }
    if !unsupported_axes.is_empty() {
        let msg = format!(
            "référencement par capteur exigé sur axe(s) sans fin de course : {}",
            unsupported_axes.join(", ")
        );
        blocking_reasons.push(msg.clone());
        SetupCheckStatus::Blocked { reason: msg }
    } else if !untrusted_axes.is_empty() {
        SetupCheckStatus::Pending {
            reason: format!("référencement requis sur {}", untrusted_axes.join(", ")),
        }
    } else {
        SetupCheckStatus::Satisfied
    }
}

fn evaluate_z_reference_check(
    profile: &MachineProfile,
    requirements: &JobSetupRequirements,
    machine: &MachineState,
    blocking_reasons: &mut Vec<String>,
) -> SetupCheckStatus {
    if requirements.required_z_method == ZEstablishmentMethod::MotorizedZPlate
        && !profile
            .workshop
            .z_plate
            .as_ref()
            .is_some_and(|plate| plate.enabled)
    {
        let msg =
            "palpage Z motorisé exigé alors que la platine Z n'est pas configurée".to_string();
        blocking_reasons.push(msg.clone());
        return SetupCheckStatus::Blocked { reason: msg };
    }

    match &machine.z_reference_trust {
        TrustLevel::Trusted => {
            if machine.z_reference_surface == Some(requirements.required_z_surface) {
                SetupCheckStatus::Satisfied
            } else {
                SetupCheckStatus::Blocked {
                    reason: format!(
                        "surface de référence Z incohérente (établie : {:?}, requise : {:?})",
                        machine.z_reference_surface, requirements.required_z_surface
                    ),
                }
            }
        }
        TrustLevel::Unknown => SetupCheckStatus::Pending {
            reason: format!(
                "référence Z ({:?}) non établie",
                requirements.required_z_surface
            ),
        },
        TrustLevel::Invalidated { reason } => SetupCheckStatus::Blocked {
            reason: format!("référence Z invalidée : {reason}"),
        },
    }
}

/// Evaluates whether the current `MachineState` satisfies `JobSetupRequirements`
/// under `MachineProfile`. Never fabricates readiness without physical trust.
pub fn evaluate_job_setup(
    profile: &MachineProfile,
    requirements: &JobSetupRequirements,
    machine: &MachineState,
) -> JobSetupState {
    let mut blocking_reasons = Vec::new();

    let validation = validate_profile(profile);
    for err in &validation.errors {
        blocking_reasons.push(format!("Profil invalide [{}] : {}", err.code, err.message));
    }

    if machine.estop_active == Some(true) {
        blocking_reasons.push("Arrêt d'urgence (E-Stop) actif".to_string());
    }

    let homing = evaluate_homing_check(profile, requirements, machine, &mut blocking_reasons);

    let xy_origin = if requirements.require_xy_origin {
        match &machine.xy_work_origin_trust {
            TrustLevel::Trusted => SetupCheckStatus::Satisfied,
            TrustLevel::Unknown => SetupCheckStatus::Pending {
                reason: "origine travail XY non établie".to_string(),
            },
            TrustLevel::Invalidated { reason } => SetupCheckStatus::Blocked {
                reason: format!("origine travail XY invalidée : {reason}"),
            },
        }
    } else {
        SetupCheckStatus::NotRequired
    };

    let z_reference =
        evaluate_z_reference_check(profile, requirements, machine, &mut blocking_reasons);

    let tool_and_fixture = if requirements.require_tool_and_fixture_check {
        if machine.tool_confirmed && machine.fixture_confirmed {
            SetupCheckStatus::Satisfied
        } else {
            SetupCheckStatus::Pending {
                reason: "vérification outil et bridage requise".to_string(),
            }
        }
    } else {
        SetupCheckStatus::NotRequired
    };

    let accessory_interlocks = if requirements.require_dust_extraction_ready {
        if profile.workshop.dust_extraction.wired {
            SetupCheckStatus::Satisfied
        } else {
            let msg =
                "aspiration asservie exigée mais non déclarée câblée dans le profil".to_string();
            blocking_reasons.push(msg.clone());
            SetupCheckStatus::Blocked { reason: msg }
        }
    } else {
        SetupCheckStatus::NotRequired
    };

    JobSetupState {
        profile_id: Some(profile.id.clone()),
        profile_revision: Some(profile.revision),
        homing,
        xy_origin,
        z_reference,
        tool_and_fixture,
        accessory_interlocks,
        blocking_reasons,
    }
}

/// Physical or configuration events that invalidate part or all of `MachineState` trust.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrustInvalidationEvent {
    UsbDisconnect,
    EmergencyStop,
    PowerLoss,
    UncontrolledMotion,
    ToolChange,
    ProfileRevisionChanged,
}

/// Deterministically invalidates physical trust in `MachineState` after an event.
pub fn apply_invalidation(machine: &mut MachineState, event: TrustInvalidationEvent) {
    let reason = match event {
        TrustInvalidationEvent::UsbDisconnect => "perte de connexion USB",
        TrustInvalidationEvent::EmergencyStop => "déclenchement de l'arrêt d'urgence (E-Stop)",
        TrustInvalidationEvent::PowerLoss => "coupure d'alimentation",
        TrustInvalidationEvent::UncontrolledMotion => "déplacement hors contrôle détecté",
        TrustInvalidationEvent::ToolChange => "changement d'outil (longueur Z à réétablir)",
        TrustInvalidationEvent::ProfileRevisionChanged => "révision du profil machine modifiée",
    };

    match event {
        TrustInvalidationEvent::ToolChange => {
            machine.z_reference_trust = TrustLevel::Invalidated {
                reason: reason.to_string(),
            };
            machine.tool_confirmed = false;
        }
        TrustInvalidationEvent::ProfileRevisionChanged => {
            let inv = TrustLevel::Invalidated {
                reason: reason.to_string(),
            };
            machine.x_work_origin_trust = inv.clone();
            machine.y_work_origin_trust = inv.clone();
            machine.xy_work_origin_trust = inv.clone();
            machine.z_reference_trust = inv;
        }
        TrustInvalidationEvent::UsbDisconnect
        | TrustInvalidationEvent::EmergencyStop
        | TrustInvalidationEvent::PowerLoss
        | TrustInvalidationEvent::UncontrolledMotion => {
            let inv = TrustLevel::Invalidated {
                reason: reason.to_string(),
            };
            for trust in machine.homed_axes.values_mut() {
                *trust = inv.clone();
            }
            machine.x_work_origin_trust = inv.clone();
            machine.y_work_origin_trust = inv.clone();
            machine.xy_work_origin_trust = inv.clone();
            machine.z_reference_trust = inv;
            machine.spindle_physically_stopped_known = false;
            if event == TrustInvalidationEvent::EmergencyStop {
                machine.estop_active = Some(true);
            }
        }
    }
}
