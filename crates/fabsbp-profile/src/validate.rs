use fabsbp_core::ZEstablishmentMethod;
use serde::{Deserialize, Serialize};

use crate::{
    MachineProfile, MeasuredValue, PostProbeRetract, ProfileLifecycle, WorkflowAction,
    XyOriginStrategy, PROFILE_FORMAT_VERSION,
};

/// Structured diagnostic emitted during profile validation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileDiagnostic {
    pub code: &'static str,
    pub field: String,
    pub message: String,
}

/// Report returned by [`validate_profile`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ProfileValidationReport {
    pub errors: Vec<ProfileDiagnostic>,
    pub placeholder_fields: Vec<String>,
}

impl ProfileValidationReport {
    pub fn is_valid(&self) -> bool {
        self.errors.is_empty()
    }
}

fn check_positive_f64(val: &MeasuredValue<f64>, field: &str, report: &mut ProfileValidationReport) {
    if val.is_placeholder() {
        report.placeholder_fields.push(field.to_string());
    }
    let v = val.value();
    if !v.is_finite() || v <= 0.0 {
        report.errors.push(ProfileDiagnostic {
            code: "PROF-003",
            field: field.to_string(),
            message: format!("la valeur ({v}) doit être finie et strictement positive"),
        });
    }
}

fn track_placeholder_u8(
    val: Option<&MeasuredValue<u8>>,
    field: &str,
    report: &mut ProfileValidationReport,
) {
    if let Some(v) = val {
        if v.is_placeholder() {
            report.placeholder_fields.push(field.to_string());
        }
    }
}

#[allow(clippy::too_many_lines)]
fn validate_capabilities(profile: &MachineProfile, report: &mut ProfileValidationReport) {
    check_positive_f64(
        &profile.capabilities.envelope_mm.x_max_mm,
        "capabilities.envelope_mm.x_max_mm",
        report,
    );
    check_positive_f64(
        &profile.capabilities.envelope_mm.y_max_mm,
        "capabilities.envelope_mm.y_max_mm",
        report,
    );
    check_positive_f64(
        &profile.capabilities.envelope_mm.z_travel_mm,
        "capabilities.envelope_mm.z_travel_mm",
        report,
    );
    check_positive_f64(
        &profile.capabilities.motion_limits.max_cut_feed_xy,
        "capabilities.motion_limits.max_cut_feed_xy",
        report,
    );
    check_positive_f64(
        &profile.capabilities.motion_limits.max_cut_feed_z,
        "capabilities.motion_limits.max_cut_feed_z",
        report,
    );
    check_positive_f64(
        &profile.capabilities.motion_limits.max_jog_xy,
        "capabilities.motion_limits.max_jog_xy",
        report,
    );
    check_positive_f64(
        &profile.capabilities.motion_limits.max_jog_z,
        "capabilities.motion_limits.max_jog_z",
        report,
    );
    let optional_kinematics = [
        (
            profile
                .capabilities
                .motion_limits
                .max_feed_x_mm_min
                .as_ref(),
            "capabilities.motion_limits.max_feed_x_mm_min",
        ),
        (
            profile
                .capabilities
                .motion_limits
                .max_feed_y_mm_min
                .as_ref(),
            "capabilities.motion_limits.max_feed_y_mm_min",
        ),
        (
            profile
                .capabilities
                .motion_limits
                .max_feed_z_mm_min
                .as_ref(),
            "capabilities.motion_limits.max_feed_z_mm_min",
        ),
        (
            profile
                .capabilities
                .motion_limits
                .max_accel_x_mm_s2
                .as_ref(),
            "capabilities.motion_limits.max_accel_x_mm_s2",
        ),
        (
            profile
                .capabilities
                .motion_limits
                .max_accel_y_mm_s2
                .as_ref(),
            "capabilities.motion_limits.max_accel_y_mm_s2",
        ),
        (
            profile
                .capabilities
                .motion_limits
                .max_accel_z_mm_s2
                .as_ref(),
            "capabilities.motion_limits.max_accel_z_mm_s2",
        ),
        (
            profile.capabilities.motion_limits.max_jerk_mm_s3.as_ref(),
            "capabilities.motion_limits.max_jerk_mm_s3",
        ),
    ];
    for (maybe_val, field) in optional_kinematics {
        if let Some(val) = maybe_val {
            check_positive_f64(val, field, report);
        }
    }

    let spindle = &profile.capabilities.spindle;
    if spindle.min_rpm.is_placeholder() {
        report
            .placeholder_fields
            .push("capabilities.spindle.min_rpm".to_string());
    }
    if spindle.max_rpm.is_placeholder() {
        report
            .placeholder_fields
            .push("capabilities.spindle.max_rpm".to_string());
    }
    if spindle.min_rpm.value() == 0 || spindle.min_rpm.value() > spindle.max_rpm.value() {
        report.errors.push(ProfileDiagnostic {
            code: "PROF-004",
            field: "capabilities.spindle".to_string(),
            message: "la plage de vitesse broche (min_rpm..=max_rpm) est invalide".to_string(),
        });
    }
    track_placeholder_u8(
        spindle.start_output_pin.as_ref(),
        "capabilities.spindle.start_output_pin",
        report,
    );
}

fn validate_workshop(profile: &MachineProfile, report: &mut ProfileValidationReport) {
    let homing = &profile.workshop.homing;
    track_placeholder_u8(
        homing.x_input_pin.as_ref(),
        "workshop.homing.x_input_pin",
        report,
    );
    track_placeholder_u8(
        homing.y_input_pin.as_ref(),
        "workshop.homing.y_input_pin",
        report,
    );
    track_placeholder_u8(
        homing.z_input_pin.as_ref(),
        "workshop.homing.z_input_pin",
        report,
    );

    if profile.workflow.require_xy_homing && (!homing.x_has_switch || !homing.y_has_switch) {
        report.errors.push(ProfileDiagnostic {
            code: "PROF-005",
            field: "workflow.require_xy_homing".to_string(),
            message:
                "le référencement XY est exigé mais au moins un axe X ou Y est déclaré sans capteur"
                    .to_string(),
        });
    }

    match &profile.workshop.z_plate {
        Some(plate) if plate.enabled => {
            check_positive_f64(&plate.thickness_mm, "workshop.z_plate.thickness_mm", report);
            if plate.input_pin.is_placeholder() {
                report
                    .placeholder_fields
                    .push("workshop.z_plate.input_pin".to_string());
            }
            check_positive_f64(
                &plate.approach_feed_mm_min,
                "workshop.z_plate.approach_feed_mm_min",
                report,
            );
        }
        _ => {
            if profile.workflow.default_z_method == ZEstablishmentMethod::MotorizedZPlate {
                report.errors.push(ProfileDiagnostic {
                    code: "PROF-006",
                    field: "workflow.default_z_method".to_string(),
                    message: "le palpage Z motorisé est demandé alors que la platine Z est absente ou désactivée".to_string(),
                });
            }
        }
    }

    let dust = &profile.workshop.dust_extraction;
    if dust.wired {
        track_placeholder_u8(
            dust.output_pin.as_ref(),
            "workshop.dust_extraction.output_pin",
            report,
        );
        track_placeholder_u8(
            dust.input_pin.as_ref(),
            "workshop.dust_extraction.input_pin",
            report,
        );
    }

    if let XyOriginStrategy::FixedStop { stop_id } = &profile.workflow.default_xy_origin {
        if !profile
            .workshop
            .fixed_stops
            .iter()
            .any(|s| &s.id == stop_id)
        {
            report.errors.push(ProfileDiagnostic {
                code: "PROF-007",
                field: "workflow.default_xy_origin".to_string(),
                message: format!(
                    "la butée fixe '{stop_id}' n'existe pas dans workshop.fixed_stops"
                ),
            });
        }
    }

    validate_workshop_positions_and_retract(profile, report);
}

fn validate_workshop_positions_and_retract(
    profile: &MachineProfile,
    report: &mut ProfileValidationReport,
) {
    let homing = &profile.workshop.homing;
    // M9A: Top Z switch retract is only valid when a physical Z limit switch exists.
    let uses_top_z_switch = profile.workflow.post_probe_retract == PostProbeRetract::TopLimitSwitch
        || profile
            .workflow
            .pre_job_actions
            .iter()
            .chain(profile.workflow.tool_change_actions.iter())
            .chain(profile.workflow.post_job_actions.iter())
            .any(|a| matches!(a, WorkflowAction::RetractZToTopSwitch));
    if uses_top_z_switch && !homing.z_has_switch {
        report.errors.push(ProfileDiagnostic {
            code: "PROF-010",
            field: "workflow.post_probe_retract".to_string(),
            message: "la remontée jusqu'au fin de course Z haut exige un capteur Z (homing.z_has_switch = true)".to_string(),
        });
    }

    // Check optional park / tool-change coordinates stay within the declared working envelope.
    let env = &profile.capabilities.envelope_mm;
    for (field, pos_opt) in [
        (
            "workshop.park_position_mm",
            profile.workshop.park_position_mm,
        ),
        (
            "workshop.tool_change_position_mm",
            profile.workshop.tool_change_position_mm,
        ),
    ] {
        if let Some(pos) = pos_opt {
            if pos.x < 0.0
                || pos.x > env.x_max_mm.value()
                || pos.y < 0.0
                || pos.y > env.y_max_mm.value()
                || pos.z < 0.0
                || pos.z > env.z_travel_mm.value()
            {
                report.errors.push(ProfileDiagnostic {
                    code: "PROF-011",
                    field: field.to_string(),
                    message: format!(
                        "position ({:.1}, {:.1}, {:.1}) hors enveloppe machine (0..{:.1} × 0..{:.1} × 0..{:.1} mm)",
                        pos.x,
                        pos.y,
                        pos.z,
                        env.x_max_mm.value(),
                        env.y_max_mm.value(),
                        env.z_travel_mm.value()
                    ),
                });
            }
        }
    }
}

fn validate_lifecycle(profile: &MachineProfile, report: &mut ProfileValidationReport) {
    match &profile.lifecycle {
        ProfileLifecycle::Draft | ProfileLifecycle::Configured => {}
        ProfileLifecycle::SoftwareValidated => {
            if !report.placeholder_fields.is_empty() {
                report.errors.push(ProfileDiagnostic {
                    code: "PROF-008",
                    field: "lifecycle".to_string(),
                    message: format!(
                        "impossible de déclarer SoftwareValidated tant que {} champ(s) restent provisoires (placeholder)",
                        report.placeholder_fields.len()
                    ),
                });
            }
        }
        ProfileLifecycle::PhysicallyValidated {
            protocol_ref,
            validated_on,
        } => {
            if !report.placeholder_fields.is_empty() {
                report.errors.push(ProfileDiagnostic {
                    code: "PROF-008",
                    field: "lifecycle".to_string(),
                    message: format!(
                        "impossible de déclarer PhysicallyValidated tant que {} champ(s) restent provisoires (placeholder)",
                        report.placeholder_fields.len()
                    ),
                });
            }
            if protocol_ref.trim().is_empty() || validated_on.trim().is_empty() {
                report.errors.push(ProfileDiagnostic {
                    code: "PROF-009",
                    field: "lifecycle".to_string(),
                    message: "PhysicallyValidated exige une référence de protocole supervisé et une date non vides".to_string(),
                });
            }
        }
    }
}

/// Validates a `MachineProfile` for structural, physical, and lifecycle consistency.
pub fn validate_profile(profile: &MachineProfile) -> ProfileValidationReport {
    let mut report = ProfileValidationReport::default();

    if profile.format_version != PROFILE_FORMAT_VERSION {
        report.errors.push(ProfileDiagnostic {
            code: "PROF-001",
            field: "format_version".to_string(),
            message: format!(
                "version de schéma non prise en charge : {} (attendue : {PROFILE_FORMAT_VERSION})",
                profile.format_version
            ),
        });
    }
    if profile.id.trim().is_empty() {
        report.errors.push(ProfileDiagnostic {
            code: "PROF-002",
            field: "id".to_string(),
            message: "l'identifiant stable du profil ne peut pas être vide".to_string(),
        });
    }
    if profile.name.trim().is_empty() {
        report.errors.push(ProfileDiagnostic {
            code: "PROF-002",
            field: "name".to_string(),
            message: "le nom affiché du profil ne peut pas être vide".to_string(),
        });
    }

    validate_capabilities(profile, &mut report);
    validate_workshop(profile, &mut report);
    validate_lifecycle(profile, &mut report);

    report
}
