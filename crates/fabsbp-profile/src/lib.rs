//! Versioned `MachineProfile` TOML model, `JobSetupRequirements`, non-mutating
//! per-job overrides, and deterministic `MachineState` trust invalidation (`M7A` / `R-009`).

mod setup;
mod validate;

pub use setup::{
    apply_invalidation, evaluate_job_setup, resolve_requirements, JobSetupOverride,
    JobSetupRequirements, TrustInvalidationEvent,
};
pub use validate::{validate_profile, ProfileDiagnostic, ProfileValidationReport};

use fabsbp_core::{
    Axis, HardwareAuthorityLevel, JobSetupState, Point3Mm, ZEstablishmentMethod, ZReferenceSurface,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Current `MachineProfile` TOML schema version.
pub const PROFILE_FORMAT_VERSION: u32 = 1;

/// Returns an unready default setup state until evaluated against a profile.
pub fn default_setup_state() -> JobSetupState {
    JobSetupState::default()
}

/// Computes a deterministic SHA-256 fingerprint of a `MachineProfile`'s serialized TOML (`AUD-109`).
///
/// Detects even a 1-byte manual edit of a profile TOML at constant `(id, revision)`.
#[must_use]
pub fn profile_sha256(profile: &MachineProfile) -> String {
    use sha2::{Digest, Sha256};
    let canonical = toml::to_string_pretty(profile)
        .unwrap_or_else(|_| format!("{}:{}", profile.id, profile.revision));
    let digest = Sha256::digest(canonical.as_bytes());
    let mut hex = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

/// Errors encountered when parsing or serializing a profile.
#[derive(Debug, Error)]
pub enum ProfileIoError {
    #[error("erreur de lecture TOML du profil : {0}")]
    TomlDeserialize(#[from] toml::de::Error),
    #[error("erreur de sérialisation TOML du profil : {0}")]
    TomlSerialize(#[from] toml::ser::Error),
}

/// A physical parameter that explicitly tracks whether it is confirmed or still a placeholder.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum MeasuredValue<T> {
    Confirmed { value: T },
    Placeholder { value: T, note: String },
}

impl<T: Copy> MeasuredValue<T> {
    /// Returns the numeric/scalar value regardless of confirmation status.
    pub const fn value(&self) -> T {
        match self {
            Self::Confirmed { value } | Self::Placeholder { value, .. } => *value,
        }
    }

    /// Returns `true` if this value is still a placeholder awaiting physical confirmation.
    pub const fn is_placeholder(&self) -> bool {
        matches!(self, Self::Placeholder { .. })
    }
}

/// Progressive validation lifecycle of a `MachineProfile`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "stage", rename_all = "snake_case")]
pub enum ProfileLifecycle {
    Draft,
    Configured,
    SoftwareValidated,
    PhysicallyValidated {
        protocol_ref: String,
        validated_on: String,
    },
}

/// Top-level versioned machine profile stored as TOML.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MachineProfile {
    pub format_version: u32,
    pub id: String,
    pub name: String,
    pub revision: u32,
    pub lifecycle: ProfileLifecycle,
    pub capabilities: MachineCapabilities,
    pub workshop: WorkshopSetup,
    pub workflow: WorkflowPolicy,
}

/// Physical machine capabilities and motion/spindle envelopes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MachineCapabilities {
    pub controller_family: String,
    pub envelope_mm: WorkingEnvelopeMm,
    pub motion_limits: MotionLimitsMmMin,
    pub spindle: SpindleConfig,
}

/// Usable XYZ travel envelope in millimetres.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkingEnvelopeMm {
    pub x_max_mm: MeasuredValue<f64>,
    pub y_max_mm: MeasuredValue<f64>,
    pub z_travel_mm: MeasuredValue<f64>,
}

/// Conservative software speed ceilings in `mm/min` and optional per-axis kinematics (`R-035`).
///
/// Legacy profiles without explicit per-axis `max_feed_*` / `max_accel_*` / `max_jerk_mm_s3`
/// deserialize cleanly via `#[serde(default)]` and resolve to conservative defaults.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MotionLimitsMmMin {
    pub max_cut_feed_xy: MeasuredValue<f64>,
    pub max_cut_feed_z: MeasuredValue<f64>,
    pub max_jog_xy: MeasuredValue<f64>,
    pub max_jog_z: MeasuredValue<f64>,
    #[serde(default)]
    pub max_feed_x_mm_min: Option<MeasuredValue<f64>>,
    #[serde(default)]
    pub max_feed_y_mm_min: Option<MeasuredValue<f64>>,
    #[serde(default)]
    pub max_feed_z_mm_min: Option<MeasuredValue<f64>>,
    #[serde(default)]
    pub max_accel_x_mm_s2: Option<MeasuredValue<f64>>,
    #[serde(default)]
    pub max_accel_y_mm_s2: Option<MeasuredValue<f64>>,
    #[serde(default)]
    pub max_accel_z_mm_s2: Option<MeasuredValue<f64>>,
    #[serde(default)]
    pub max_jerk_mm_s3: Option<MeasuredValue<f64>>,
}

/// Resolved per-axis speed (`mm/s`), acceleration (`mm/s²`), and optional jerk (`mm/s³`) limits (`R-035`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResolvedAxisKinematics {
    pub max_speed_mm_s: [f64; 3],
    pub max_accel_mm_s2: [f64; 3],
    pub max_jerk_mm_s3: Option<f64>,
}

impl MotionLimitsMmMin {
    /// Default conservative XY acceleration (`mm/s²`) matching M13 V2xx chaining when unset in legacy profiles.
    pub const DEFAULT_ACCEL_XY_MM_S2: f64 = 320.0;
    /// Default conservative Z acceleration (`mm/s²`) when unset in legacy profiles.
    pub const DEFAULT_ACCEL_Z_MM_S2: f64 = 200.0;

    /// Resolves per-axis velocity (`mm/s`) and acceleration (`mm/s²`) limits with full
    /// backwards-compatibility fallback for pre-`R-035` profiles.
    #[must_use]
    pub fn resolved_axis_kinematics(&self) -> ResolvedAxisKinematics {
        let xy_cap_mm_min = self.max_cut_feed_xy.value();
        let z_cap_mm_min = self.max_cut_feed_z.value();
        let vx = self
            .max_feed_x_mm_min
            .as_ref()
            .map_or(xy_cap_mm_min, MeasuredValue::value)
            .min(xy_cap_mm_min)
            / 60.0;
        let vy = self
            .max_feed_y_mm_min
            .as_ref()
            .map_or(xy_cap_mm_min, MeasuredValue::value)
            .min(xy_cap_mm_min)
            / 60.0;
        let vz = self
            .max_feed_z_mm_min
            .as_ref()
            .map_or(z_cap_mm_min, MeasuredValue::value)
            .min(z_cap_mm_min)
            / 60.0;

        let ax = self
            .max_accel_x_mm_s2
            .as_ref()
            .map_or(Self::DEFAULT_ACCEL_XY_MM_S2, MeasuredValue::value);
        let ay = self
            .max_accel_y_mm_s2
            .as_ref()
            .map_or(Self::DEFAULT_ACCEL_XY_MM_S2, MeasuredValue::value);
        let az = self
            .max_accel_z_mm_s2
            .as_ref()
            .map_or(Self::DEFAULT_ACCEL_Z_MM_S2, MeasuredValue::value);
        let jerk = self.max_jerk_mm_s3.as_ref().map(MeasuredValue::value);

        ResolvedAxisKinematics {
            max_speed_mm_s: [vx.max(0.5), vy.max(0.5), vz.max(0.5)],
            max_accel_mm_s2: [ax.max(10.0), ay.max(10.0), az.max(10.0)],
            max_jerk_mm_s3: jerk.filter(|j| j.is_finite() && *j > 0.0),
        }
    }
}

/// Spindle type installed on the machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpindleKind {
    Vfd,
    RelayRouter,
    ManualRouter,
}

/// Spindle capabilities and control metadata.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpindleConfig {
    pub kind: SpindleKind,
    pub min_rpm: MeasuredValue<u32>,
    pub max_rpm: MeasuredValue<u32>,
    pub warmup_seconds: u16,
    pub speed_controlled_by_software: bool,
    pub start_output_pin: Option<MeasuredValue<u8>>,
}

/// Per-axis physical home/limit switch configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HomingConfig {
    pub x_has_switch: bool,
    pub y_has_switch: bool,
    pub z_has_switch: bool,
    pub x_input_pin: Option<MeasuredValue<u8>>,
    pub y_input_pin: Option<MeasuredValue<u8>>,
    pub z_input_pin: Option<MeasuredValue<u8>>,
}

impl HomingConfig {
    /// Returns whether a given axis is equipped with a physical homing switch.
    pub const fn has_switch(&self, axis: Axis) -> bool {
        match axis {
            Axis::X => self.x_has_switch,
            Axis::Y => self.y_has_switch,
            Axis::Z => self.z_has_switch,
        }
    }
}

/// Motorized Z touch-off plate configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ZPlateConfig {
    pub enabled: bool,
    pub thickness_mm: MeasuredValue<f64>,
    pub input_pin: MeasuredValue<u8>,
    pub approach_feed_mm_min: MeasuredValue<f64>,
}

/// Dust extraction interlock mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DustExtractionMode {
    Manual,
    OutputRelay,
    InputFeedback,
    RelayWithFeedback,
}

/// Workshop dust-extraction accessory configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DustExtractionConfig {
    pub wired: bool,
    pub mode: DustExtractionMode,
    pub output_pin: Option<MeasuredValue<u8>>,
    pub input_pin: Option<MeasuredValue<u8>>,
    pub spinup_delay_seconds: u16,
}

/// Named physical registration stop on the table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FixedStop {
    pub id: String,
    pub label: String,
    pub x_mm: MeasuredValue<f64>,
    pub y_mm: MeasuredValue<f64>,
}

/// Workshop-specific hardware setup.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkshopSetup {
    pub homing: HomingConfig,
    pub z_plate: Option<ZPlateConfig>,
    pub dust_extraction: DustExtractionConfig,
    #[serde(default)]
    pub park_position_mm: Option<Point3Mm>,
    #[serde(default)]
    pub tool_change_position_mm: Option<Point3Mm>,
    #[serde(default)]
    pub fixed_stops: Vec<FixedStop>,
}

/// Retract behavior immediately after a Z touch-off probe completes (`M9A` / `R-012`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PostProbeRetract {
    /// Retract to a safe clearance height above the probed surface (default when no Z switch exists).
    #[default]
    SafeZ,
    /// Climb all the way up to the top Z limit switch (allowed only when `homing.z_has_switch = true`).
    TopLimitSwitch,
}

/// How XY work origin is intended to be registered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum XyOriginStrategy {
    StockFrontLeft,
    FixedStop { stop_id: String },
    CustomWorkpoint,
}

/// Structured, typed pre-job / post-job workflow actions (never opaque scripts by default).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum WorkflowAction {
    VerifyHomingXy,
    VerifyXyOrigin,
    EstablishZReference { method: ZEstablishmentMethod },
    ConfirmToolAndFixtures,
    OperatorConfirmation { prompt: String },
    StartDustExtraction,
    StopDustExtraction,
    StartSpindleVfd,
    StopSpindleVfd,
    SafeRetractZ,
    RetractZToTopSwitch,
    MoveToPark,
    MoveToToolChangePosition,
}

impl WorkflowAction {
    /// Minimum hardware authority level required before this action may ever run live.
    pub const fn required_authority(&self) -> HardwareAuthorityLevel {
        match self {
            Self::VerifyHomingXy
            | Self::VerifyXyOrigin
            | Self::ConfirmToolAndFixtures
            | Self::OperatorConfirmation { .. } => HardwareAuthorityLevel::Level0OfflineOnly,
            Self::EstablishZReference { .. }
            | Self::SafeRetractZ
            | Self::RetractZToTopSwitch
            | Self::MoveToPark
            | Self::MoveToToolChangePosition => HardwareAuthorityLevel::Level5ManualMotion,
            Self::StartDustExtraction
            | Self::StopDustExtraction
            | Self::StartSpindleVfd
            | Self::StopSpindleVfd => HardwareAuthorityLevel::Level7SpindleOutputControl,
        }
    }
}

/// Default structured tool-change sequence (`M9A` / `R-012`).
pub fn default_tool_change_actions() -> Vec<WorkflowAction> {
    vec![
        WorkflowAction::StopSpindleVfd,
        WorkflowAction::SafeRetractZ,
        WorkflowAction::MoveToToolChangePosition,
        WorkflowAction::OperatorConfirmation {
            prompt: "Changer la fraise, serrer la pince et préparer le palpage Z".to_owned(),
        },
        WorkflowAction::EstablishZReference {
            method: ZEstablishmentMethod::MotorizedZPlate,
        },
        WorkflowAction::ConfirmToolAndFixtures,
    ]
}

/// Guided setup and structured workflow policy stored on the profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkflowPolicy {
    pub guided_setup_by_default: bool,
    pub require_xy_homing: bool,
    pub default_xy_origin: XyOriginStrategy,
    pub default_z_surface: ZReferenceSurface,
    pub default_z_method: ZEstablishmentMethod,
    #[serde(default)]
    pub post_probe_retract: PostProbeRetract,
    #[serde(default)]
    pub pre_job_actions: Vec<WorkflowAction>,
    #[serde(default = "default_tool_change_actions")]
    pub tool_change_actions: Vec<WorkflowAction>,
    #[serde(default)]
    pub post_job_actions: Vec<WorkflowAction>,
}

/// Parse a `MachineProfile` from TOML text.
pub fn parse_profile_toml(input: &str) -> Result<MachineProfile, ProfileIoError> {
    Ok(toml::from_str(input)?)
}

/// Serialize a `MachineProfile` deterministically to TOML text.
pub fn to_profile_toml(profile: &MachineProfile) -> Result<String, ProfileIoError> {
    Ok(toml::to_string_pretty(profile)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use fabsbp_core::{MachineState, SetupCheckStatus, TrustLevel};

    const ATELIER_TOML: &str = include_str!("../../../profiles/shopbot-prs-atelier.toml");

    fn trusted_xy_and_z_machine() -> MachineState {
        let mut m = MachineState::default();
        m.homed_axes.insert(Axis::X, TrustLevel::Trusted);
        m.homed_axes.insert(Axis::Y, TrustLevel::Trusted);
        m.xy_work_origin_trust = TrustLevel::Trusted;
        m.z_reference_trust = TrustLevel::Trusted;
        m.z_reference_surface = Some(ZReferenceSurface::Spoilboard);
        m.z_establishment_method = Some(ZEstablishmentMethod::MotorizedZPlate);
        m.tool_confirmed = true;
        m.fixture_confirmed = true;
        m.estop_active = Some(false);
        m
    }

    #[test]
    fn atelier_profile_roundtrips_toml_deterministically() {
        let profile = parse_profile_toml(ATELIER_TOML).expect("atelier TOML parses");
        let report = validate_profile(&profile);
        assert!(report.is_valid(), "unexpected errors: {:?}", report.errors);
        assert!(
            !report.placeholder_fields.is_empty(),
            "M1 placeholders must remain explicit before workshop measurements"
        );

        let serialized_1 = to_profile_toml(&profile).expect("serialize 1");
        let reparsed = parse_profile_toml(&serialized_1).expect("reparse");
        let serialized_2 = to_profile_toml(&reparsed).expect("serialize 2");
        assert_eq!(profile, reparsed);
        assert_eq!(serialized_1, serialized_2);
    }

    #[test]
    fn rejects_promoting_profile_with_placeholders_to_software_or_physical_validated() {
        let mut profile = parse_profile_toml(ATELIER_TOML).expect("parse");
        profile.lifecycle = ProfileLifecycle::SoftwareValidated;
        let report = validate_profile(&profile);
        assert!(!report.is_valid());
        assert!(report.errors.iter().any(|e| e.code == "PROF-008"));

        profile.lifecycle = ProfileLifecycle::PhysicallyValidated {
            protocol_ref: "M11-2026-12-01".to_string(),
            validated_on: "2026-12-01".to_string(),
        };
        let report_phys = validate_profile(&profile);
        assert!(!report_phys.is_valid());
        assert!(report_phys.errors.iter().any(|e| e.code == "PROF-008"));
    }

    #[test]
    fn rejects_z_switch_homing_when_profile_has_xy_switches_only() {
        let profile = parse_profile_toml(ATELIER_TOML).expect("parse");
        assert!(profile.workshop.homing.x_has_switch);
        assert!(profile.workshop.homing.y_has_switch);
        assert!(!profile.workshop.homing.z_has_switch);

        let ov = JobSetupOverride {
            required_homing_axes: Some(vec![Axis::X, Axis::Y, Axis::Z]),
            ..Default::default()
        };
        let req = resolve_requirements(&profile, Some(&ov));
        let setup = evaluate_job_setup(&profile, &req, &trusted_xy_and_z_machine());
        assert!(!setup.is_ready());
        assert!(matches!(setup.homing, SetupCheckStatus::Blocked { .. }));
    }

    #[test]
    fn job_override_does_not_mutate_base_profile_and_catches_z_surface_mismatch() {
        let profile = parse_profile_toml(ATELIER_TOML).expect("parse");
        let snapshot_before = to_profile_toml(&profile).expect("serialize before");

        let ov = JobSetupOverride {
            required_z_surface: Some(ZReferenceSurface::StockTop),
            ..Default::default()
        };
        let req = resolve_requirements(&profile, Some(&ov));
        assert_eq!(req.required_z_surface, ZReferenceSurface::StockTop);
        assert_eq!(
            profile.workflow.default_z_surface,
            ZReferenceSurface::Spoilboard
        );
        assert_eq!(
            snapshot_before,
            to_profile_toml(&profile).expect("serialize after")
        );

        let setup = evaluate_job_setup(&profile, &req, &trusted_xy_and_z_machine());
        assert!(!setup.is_ready());
        assert!(matches!(
            setup.z_reference,
            SetupCheckStatus::Blocked { .. }
        ));
    }

    #[test]
    fn tool_change_invalidates_z_only_while_power_loss_invalidates_all_physical_trust() {
        let profile = parse_profile_toml(ATELIER_TOML).expect("parse");
        let req = resolve_requirements(&profile, None);
        let mut machine = trusted_xy_and_z_machine();
        assert!(evaluate_job_setup(&profile, &req, &machine).is_ready());

        apply_invalidation(&mut machine, TrustInvalidationEvent::ToolChange);
        let after_tool = evaluate_job_setup(&profile, &req, &machine);
        assert!(!after_tool.is_ready());
        assert_eq!(after_tool.homing, SetupCheckStatus::Satisfied);
        assert_eq!(after_tool.xy_origin, SetupCheckStatus::Satisfied);
        assert!(matches!(
            after_tool.z_reference,
            SetupCheckStatus::Blocked { .. }
        ));

        apply_invalidation(&mut machine, TrustInvalidationEvent::PowerLoss);
        let after_power = evaluate_job_setup(&profile, &req, &machine);
        assert!(!after_power.is_ready());
        assert!(matches!(
            after_power.homing,
            SetupCheckStatus::Pending { .. }
        ));
        assert!(matches!(
            after_power.xy_origin,
            SetupCheckStatus::Blocked { .. }
        ));
    }

    #[test]
    fn rejects_negative_envelope_and_z_plate_required_without_plate() {
        let mut profile = parse_profile_toml(ATELIER_TOML).expect("parse");
        profile.capabilities.envelope_mm.x_max_mm = MeasuredValue::Confirmed { value: -10.0 };
        profile.workshop.z_plate = None;
        let report = validate_profile(&profile);
        assert!(!report.is_valid());
        assert!(report.errors.iter().any(|e| e.code == "PROF-003"));
        assert!(report.errors.iter().any(|e| e.code == "PROF-006"));
    }

    #[test]
    fn rejects_top_z_switch_retract_without_z_switch_and_accepts_when_z_switch_installed() {
        let mut profile = parse_profile_toml(ATELIER_TOML).expect("parse");
        profile.workflow.post_probe_retract = PostProbeRetract::TopLimitSwitch;
        assert!(!profile.workshop.homing.z_has_switch);
        let denied = validate_profile(&profile);
        assert!(!denied.is_valid());
        assert!(denied.errors.iter().any(|e| e.code == "PROF-010"));

        profile.workshop.homing.z_has_switch = true;
        let allowed = validate_profile(&profile);
        assert!(
            allowed.is_valid(),
            "unexpected errors: {:?}",
            allowed.errors
        );
    }
}
