//! Strict preflight validation, work-origin-shifted envelope checks, and permanent
//! software travel limits (*soft limits*) for `M8` (`R-010`) and `M12.1` (`R-016`).

use fabsbp_core::{Axis, JobSetupState, MachineState, Point3Mm, TrustLevel, ZReferenceSurface};
use fabsbp_profile::{evaluate_job_setup, resolve_requirements, JobSetupOverride, MachineProfile};
use fabsbp_sbp::ExecutionPlan;
use serde::{Deserialize, Serialize};

/// Software travel limit configuration derived from a `MachineProfile`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SoftLimitsConfig {
    pub x_min_mm: f64,
    pub x_max_mm: f64,
    pub y_min_mm: f64,
    pub y_max_mm: f64,
    pub z_travel_mm: f64,
    /// Maximum allowed cut depth below `Spoilboard` `Z=0` (`mm`, e.g. `1.0 mm` to allow `-0.10 mm` cut-through).
    pub spoilboard_max_penetration_mm: f64,
}

impl SoftLimitsConfig {
    /// Builds conservative software limits from a validated `MachineProfile`.
    pub fn from_profile(profile: &MachineProfile) -> Self {
        let env = &profile.capabilities.envelope_mm;
        Self {
            x_min_mm: 0.0,
            x_max_mm: env.x_max_mm.value(),
            y_min_mm: 0.0,
            y_max_mm: env.y_max_mm.value(),
            z_travel_mm: env.z_travel_mm.value(),
            spoilboard_max_penetration_mm: 1.0,
        }
    }
}

/// Specific axis limit breach detected before motion is emitted.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SoftLimitViolation {
    pub axis: Axis,
    pub requested_mm: f64,
    pub limit_mm: f64,
    pub overshoot_mm: f64,
    pub message: String,
}

/// Machine-space XY extents of a compiled plan translated by the active work origin.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MachineSpaceBoundsMm {
    pub min: Point3Mm,
    pub max: Point3Mm,
}

/// Complete preflight report determining whether a loaded `.sbp` plan is safe to start.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PreflightReport {
    pub passed: bool,
    pub setup_state: JobSetupState,
    pub translated_bounds_mm: Option<MachineSpaceBoundsMm>,
    pub blockers: Vec<String>,
    pub warnings: Vec<String>,
}

/// Checks a single machine-space target coordinate against permanent soft limits.
///
/// Enforces strict boundaries on every homed axis (`TrustLevel::Trusted`) and returns
/// explicit warnings for unhomed axes so software limits are never falsely assumed active.
pub fn check_machine_target_soft_limits(
    target_machine_mm: Point3Mm,
    machine_state: &MachineState,
    limits: SoftLimitsConfig,
) -> Result<Vec<String>, SoftLimitViolation> {
    let eps = 0.01;
    let mut warnings = Vec::new();

    if machine_state.homed_axes.get(&Axis::X) == Some(&TrustLevel::Trusted) {
        if target_machine_mm.x < limits.x_min_mm - eps {
            let over = limits.x_min_mm - target_machine_mm.x;
            return Err(SoftLimitViolation {
                axis: Axis::X,
                requested_mm: target_machine_mm.x,
                limit_mm: limits.x_min_mm,
                overshoot_mm: over,
                message: format!(
                    "Butée logicielle -X dépassée : cible {:.2} mm < {:.2} mm (dépassement {:.2} mm)",
                    target_machine_mm.x, limits.x_min_mm, over
                ),
            });
        }
        if target_machine_mm.x > limits.x_max_mm + eps {
            let over = target_machine_mm.x - limits.x_max_mm;
            return Err(SoftLimitViolation {
                axis: Axis::X,
                requested_mm: target_machine_mm.x,
                limit_mm: limits.x_max_mm,
                overshoot_mm: over,
                message: format!(
                    "Butée logicielle +X dépassée : cible {:.2} mm > {:.2} mm (dépassement {:.2} mm)",
                    target_machine_mm.x, limits.x_max_mm, over
                ),
            });
        }
    } else {
        warnings.push("Butée logicielle X inactive : axe X non référencé".to_owned());
    }

    if machine_state.homed_axes.get(&Axis::Y) == Some(&TrustLevel::Trusted) {
        if target_machine_mm.y < limits.y_min_mm - eps {
            let over = limits.y_min_mm - target_machine_mm.y;
            return Err(SoftLimitViolation {
                axis: Axis::Y,
                requested_mm: target_machine_mm.y,
                limit_mm: limits.y_min_mm,
                overshoot_mm: over,
                message: format!(
                    "Butée logicielle -Y dépassée : cible {:.2} mm < {:.2} mm (dépassement {:.2} mm)",
                    target_machine_mm.y, limits.y_min_mm, over
                ),
            });
        }
        if target_machine_mm.y > limits.y_max_mm + eps {
            let over = target_machine_mm.y - limits.y_max_mm;
            return Err(SoftLimitViolation {
                axis: Axis::Y,
                requested_mm: target_machine_mm.y,
                limit_mm: limits.y_max_mm,
                overshoot_mm: over,
                message: format!(
                    "Butée logicielle +Y dépassée : cible {:.2} mm > {:.2} mm (dépassement {:.2} mm)",
                    target_machine_mm.y, limits.y_max_mm, over
                ),
            });
        }
    } else {
        warnings.push("Butée logicielle Y inactive : axe Y non référencé".to_owned());
    }

    if machine_state.homed_axes.get(&Axis::Z) == Some(&TrustLevel::Trusted) {
        if target_machine_mm.z < -limits.spoilboard_max_penetration_mm - eps {
            let over = -limits.spoilboard_max_penetration_mm - target_machine_mm.z;
            return Err(SoftLimitViolation {
                axis: Axis::Z,
                requested_mm: target_machine_mm.z,
                limit_mm: -limits.spoilboard_max_penetration_mm,
                overshoot_mm: over,
                message: format!(
                    "Butée logicielle -Z dépassée : cible {:.2} mm < {:.2} mm",
                    target_machine_mm.z, -limits.spoilboard_max_penetration_mm
                ),
            });
        }
        if target_machine_mm.z > limits.z_travel_mm + eps {
            let over = target_machine_mm.z - limits.z_travel_mm;
            return Err(SoftLimitViolation {
                axis: Axis::Z,
                requested_mm: target_machine_mm.z,
                limit_mm: limits.z_travel_mm,
                overshoot_mm: over,
                message: format!(
                    "Butée logicielle +Z dépassée : cible {:.2} mm > {:.2} mm",
                    target_machine_mm.z, limits.z_travel_mm
                ),
            });
        }
    }

    Ok(warnings)
}

/// Evaluates all preflight rules before starting an `ExecutionPlan`.
///
/// Explicitly checks `work_origin_machine_mm + plan.bounds_mm` against the physical bed
/// (`[0, x_max] × [0, y_max]`) and Z depth / travel limits.
pub fn evaluate_preflight(
    profile: &MachineProfile,
    plan: &ExecutionPlan,
    machine_state: &MachineState,
    work_origin_machine_mm: Point3Mm,
    job_override: Option<&JobSetupOverride>,
    limits: SoftLimitsConfig,
) -> PreflightReport {
    let mut effective_override = job_override.cloned().unwrap_or_default();
    if effective_override.required_z_surface.is_none() {
        effective_override.required_z_surface = plan.metadata_hints.declared_z_surface;
    }

    let requirements = resolve_requirements(profile, Some(&effective_override));
    let setup_state = evaluate_job_setup(profile, &requirements, machine_state);

    let mut blockers = setup_state.blocking_reasons.clone();
    let mut warnings = Vec::new();

    if !setup_state.homing.allows_execution() {
        blockers.push(format!(
            "Prérequis référencement : {:?}",
            setup_state.homing
        ));
    }
    if !setup_state.xy_origin.allows_execution() {
        blockers.push(format!(
            "Prérequis origine XY : {:?}",
            setup_state.xy_origin
        ));
    }
    if !setup_state.z_reference.allows_execution() {
        blockers.push(format!(
            "Prérequis référence Z : {:?}",
            setup_state.z_reference
        ));
    }
    if !setup_state.tool_and_fixture.allows_execution() {
        blockers.push(format!(
            "Prérequis outil/bridage : {:?}",
            setup_state.tool_and_fixture
        ));
    }
    if !setup_state.accessory_interlocks.allows_execution() {
        blockers.push(format!(
            "Prérequis accessoires : {:?}",
            setup_state.accessory_interlocks
        ));
    }

    let translated_bounds_mm = plan.bounds_mm.map(|b| MachineSpaceBoundsMm {
        min: Point3Mm {
            x: work_origin_machine_mm.x + b.min.x,
            y: work_origin_machine_mm.y + b.min.y,
            z: b.min.z,
        },
        max: Point3Mm {
            x: work_origin_machine_mm.x + b.max.x,
            y: work_origin_machine_mm.y + b.max.y,
            z: b.max.z,
        },
    });

    if let Some(tb) = translated_bounds_mm {
        check_translated_bounds(
            tb,
            plan,
            machine_state,
            limits,
            &mut blockers,
            &mut warnings,
        );
    } else {
        warnings.push("Le plan ne contient aucun déplacement géométrique".to_owned());
    }

    // Deduplicate identical blocker strings while preserving order.
    let mut dedup_blockers = Vec::new();
    for msg in blockers {
        if !dedup_blockers.contains(&msg) {
            dedup_blockers.push(msg);
        }
    }

    PreflightReport {
        passed: dedup_blockers.is_empty(),
        setup_state,
        translated_bounds_mm,
        blockers: dedup_blockers,
        warnings,
    }
}

fn check_translated_bounds(
    tb: MachineSpaceBoundsMm,
    plan: &ExecutionPlan,
    machine_state: &MachineState,
    limits: SoftLimitsConfig,
    blockers: &mut Vec<String>,
    warnings: &mut Vec<String>,
) {
    let eps = 0.01;
    if tb.min.x < limits.x_min_mm - eps {
        let over = limits.x_min_mm - tb.min.x;
        blockers.push(format!(
            "Le dessin sort du plateau en -X : min X machine = {:.2} mm (< {:.2} mm, dépassement {:.2} mm)",
            tb.min.x, limits.x_min_mm, over
        ));
    }
    if tb.max.x > limits.x_max_mm + eps {
        let over = tb.max.x - limits.x_max_mm;
        blockers.push(format!(
            "Le dessin sort du plateau en +X : max X machine = {:.2} mm (> {:.2} mm, dépassement {:.2} mm)",
            tb.max.x, limits.x_max_mm, over
        ));
    }
    if tb.min.y < limits.y_min_mm - eps {
        let over = limits.y_min_mm - tb.min.y;
        blockers.push(format!(
            "Le dessin sort du plateau en -Y : min Y machine = {:.2} mm (< {:.2} mm, dépassement {:.2} mm)",
            tb.min.y, limits.y_min_mm, over
        ));
    }
    if tb.max.y > limits.y_max_mm + eps {
        let over = tb.max.y - limits.y_max_mm;
        blockers.push(format!(
            "Le dessin sort du plateau en +Y : max Y machine = {:.2} mm (> {:.2} mm, dépassement {:.2} mm)",
            tb.max.y, limits.y_max_mm, over
        ));
    }

    let z_span = tb.max.z - tb.min.z;
    if z_span > limits.z_travel_mm + eps {
        blockers.push(format!(
            "Course Z du dessin ({z_span:.2} mm) supérieure à la course machine ({:.2} mm)",
            limits.z_travel_mm
        ));
    }

    match machine_state
        .z_reference_surface
        .or(plan.metadata_hints.declared_z_surface)
    {
        Some(ZReferenceSurface::Spoilboard) => {
            if tb.min.z < -limits.spoilboard_max_penetration_mm - eps {
                blockers.push(format!(
                    "Plongée Z excessive sous le martyr : Z_min = {:.2} mm (tolérance max -{:.2} mm)",
                    tb.min.z, limits.spoilboard_max_penetration_mm
                ));
            }
        }
        Some(ZReferenceSurface::StockTop) => {
            if let Some(thickness) = plan.metadata_hints.declared_material_thickness_mm {
                let min_allowed = -(thickness + limits.spoilboard_max_penetration_mm);
                if tb.min.z < min_allowed - eps {
                    blockers.push(format!(
                        "Plongée Z traverse le brut ({thickness:.2} mm) et le martyr : Z_min = {:.2} mm (< {min_allowed:.2} mm)",
                        tb.min.z
                    ));
                }
            }
        }
        None => {
            warnings.push(
                "Surface de référence Z non déclarée : vérification de pénétration martyr impossible"
                    .to_owned(),
            );
        }
    }
}
