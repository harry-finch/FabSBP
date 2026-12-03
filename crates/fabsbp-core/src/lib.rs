//! Domain invariants and the five strictly separated FabSBP state domains.
//!
//! This crate is pure logic with zero I/O and zero UI dependencies.
//! Internal coordinates and lengths are always stored in millimetres (`mm`)
//! and speeds in millimetres per minute (`mm/min`) unless explicitly labelled.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

/// Graduated hardware authority scale defined in `docs/SAFETY.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum HardwareAuthorityLevel {
    /// Offline documentation, parsing, and static analysis only.
    Level0OfflineOnly = 0,
    /// Passive observation of SB3 <-> V2xx traffic; FabSBP sends nothing.
    Level1PassiveObservation = 1,
    /// Read-only live queries proven safe with evidence.
    Level2ReadOnlyLive = 2,
    /// Individually approved non-motion writes.
    Level3ControlledNonMotionWrite = 3,
    /// Single-axis tiny, low-speed constrained motion under human supervision.
    Level4ConstrainedMotion = 4,
    /// Bounded manual jogging and supervised zeroing/homing/probing.
    Level5ManualMotion = 5,
    /// Automated non-cutting execution and non-cutting recovery tests.
    Level6AutomatedNonCuttingJob = 6,
    /// Supervised spindle (VFD) and hazardous accessory outputs.
    Level7SpindleOutputControl = 7,
    /// Supervised sacrificial cutting and workshop validation.
    Level8ControlledCutting = 8,
}

impl HardwareAuthorityLevel {
    /// Returns the numeric safety level (`0..=8`).
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

/// Mandatory evidence classification for protocol, hardware, and recovery claims.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EvidenceConfidence {
    Confirmed,
    StronglyInferred,
    Hypothesis,
    Unknown,
}

/// Primary Cartesian machine axes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Axis {
    X,
    Y,
    Z,
}

/// A 3D coordinate in millimetres (`mm`).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Point3Mm {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

/// Source-level length unit declared in an OpenSBP program.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LengthUnit {
    Millimetres,
    Inches,
}

impl LengthUnit {
    /// Converts a scalar length in this unit to internal millimetres.
    pub fn to_mm(self, value: f64) -> f64 {
        match self {
            Self::Millimetres => value,
            Self::Inches => value * 25.4,
        }
    }
}

/// Coordinate addressing mode in OpenSBP (`SA` vs `SR`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DistanceMode {
    Absolute,
    Relative,
}

/// Stable identifier of a semantic event inside a compiled `ExecutionPlan`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct EventId(pub u64);

impl fmt::Display for EventId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "E{:06}", self.0)
    }
}

/// Traceability link from a compiled event back to its OpenSBP source line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceSpan {
    pub file: String,
    pub line: usize,
    pub column: usize,
    pub raw_line: String,
}

/// Logical/modal state derived strictly from OpenSBP interpretation.
///
/// A known `ProgramState` never implies physical trust in `MachineState`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProgramState {
    pub unit: LengthUnit,
    pub distance_mode: DistanceMode,
    pub move_speed_xy_mm_min: Option<f64>,
    pub move_speed_z_mm_min: Option<f64>,
    pub jog_speed_xy_mm_min: Option<f64>,
    pub jog_speed_z_mm_min: Option<f64>,
    pub logical_position_mm: Point3Mm,
    pub spindle_commanded_on: bool,
    pub spindle_rpm_commanded: Option<f64>,
    pub logical_outputs: BTreeMap<u8, bool>,
    pub variables: BTreeMap<String, f64>,
}

impl Default for ProgramState {
    fn default() -> Self {
        Self {
            unit: LengthUnit::Millimetres,
            distance_mode: DistanceMode::Absolute,
            move_speed_xy_mm_min: None,
            move_speed_z_mm_min: None,
            jog_speed_xy_mm_min: None,
            jog_speed_z_mm_min: None,
            logical_position_mm: Point3Mm::default(),
            spindle_commanded_on: false,
            spindle_rpm_commanded: None,
            logical_outputs: BTreeMap::new(),
            variables: BTreeMap::new(),
        }
    }
}

/// Connection lifecycle observed on the hardware controller link.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ControllerConnection {
    Disconnected,
    Connecting,
    ConnectedReadOnly,
    ConnectedActive,
    Faulted,
}

/// Information reported directly by the V2xx controller protocol.
///
/// Optional fields remain `None` until protocol evidence confirms they exist.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ControllerState {
    pub connection: ControllerConnection,
    pub firmware_version: Option<String>,
    pub reported_position_mm: Option<Point3Mm>,
    pub reported_inputs: BTreeMap<u8, bool>,
    pub reported_outputs: BTreeMap<u8, bool>,
    pub buffer_depth: Option<u32>,
    pub held_confirmed: Option<bool>,
}

impl Default for ControllerState {
    fn default() -> Self {
        Self {
            connection: ControllerConnection::Disconnected,
            firmware_version: None,
            reported_position_mm: None,
            reported_inputs: BTreeMap::new(),
            reported_outputs: BTreeMap::new(),
            buffer_depth: None,
            held_confirmed: None,
        }
    }
}

/// Physical trust status of a machine coordinate or reference.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrustLevel {
    #[default]
    Unknown,
    Trusted,
    Invalidated {
        reason: String,
    },
}

/// Method used to establish the vertical Z reference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ZReferenceSurface {
    StockTop,
    Spoilboard,
}

/// Method used to establish the Z zero physically.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ZEstablishmentMethod {
    ManualShimOrPaper,
    MotorizedZPlate,
}

/// Physical trust model maintained by FabSBP about the real ShopBot.
///
/// Tracks per-axis homing trust explicitly (e.g., X and Y have proximity
/// switches while Z has no upper home switch).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MachineState {
    pub homed_axes: BTreeMap<Axis, TrustLevel>,
    /// Combined XY work-origin trust (`Trusted` strictly when BOTH `x_work_origin_trust` and `y_work_origin_trust` are `Trusted`).
    pub xy_work_origin_trust: TrustLevel,
    /// Per-axis X work-origin trust (`AUD-103`).
    #[serde(default)]
    pub x_work_origin_trust: TrustLevel,
    /// Per-axis Y work-origin trust (`AUD-103`).
    #[serde(default)]
    pub y_work_origin_trust: TrustLevel,
    pub z_reference_trust: TrustLevel,
    pub z_reference_surface: Option<ZReferenceSurface>,
    pub z_establishment_method: Option<ZEstablishmentMethod>,
    pub tool_confirmed: bool,
    pub fixture_confirmed: bool,
    pub spindle_physically_stopped_known: bool,
    pub estop_active: Option<bool>,
}

impl MachineState {
    /// Synchronizes combined `xy_work_origin_trust` from independent X and Y origin trusts (`AUD-103`).
    pub fn sync_xy_work_origin_trust(&mut self) {
        self.xy_work_origin_trust = match (&self.x_work_origin_trust, &self.y_work_origin_trust) {
            (TrustLevel::Trusted, TrustLevel::Trusted) => TrustLevel::Trusted,
            (TrustLevel::Invalidated { reason }, _) | (_, TrustLevel::Invalidated { reason }) => {
                TrustLevel::Invalidated {
                    reason: reason.clone(),
                }
            }
            _ => TrustLevel::Unknown,
        };
    }

    /// Marks both X and Y work origins as `Trusted` together.
    pub fn trust_xy_work_origin(&mut self) {
        self.x_work_origin_trust = TrustLevel::Trusted;
        self.y_work_origin_trust = TrustLevel::Trusted;
        self.xy_work_origin_trust = TrustLevel::Trusted;
    }

    /// Marks strictly one horizontal work-origin axis (`X` or `Y`) as `Trusted`, preserving the other (`AUD-103`).
    pub fn trust_work_origin_axis(&mut self, axis: Axis) {
        match axis {
            Axis::X => self.x_work_origin_trust = TrustLevel::Trusted,
            Axis::Y => self.y_work_origin_trust = TrustLevel::Trusted,
            Axis::Z => {}
        }
        self.sync_xy_work_origin_trust();
    }
}

impl Default for MachineState {
    fn default() -> Self {
        let mut homed_axes = BTreeMap::new();
        homed_axes.insert(Axis::X, TrustLevel::Unknown);
        homed_axes.insert(Axis::Y, TrustLevel::Unknown);
        homed_axes.insert(Axis::Z, TrustLevel::Unknown);
        Self {
            homed_axes,
            xy_work_origin_trust: TrustLevel::Unknown,
            x_work_origin_trust: TrustLevel::Unknown,
            y_work_origin_trust: TrustLevel::Unknown,
            z_reference_trust: TrustLevel::Unknown,
            z_reference_surface: None,
            z_establishment_method: None,
            tool_confirmed: false,
            fixture_confirmed: false,
            spindle_physically_stopped_known: false,
            estop_active: None,
        }
    }
}

/// Evaluation status of an individual job-setup prerequisite.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SetupCheckStatus {
    /// Prerequisite is not required by the active profile/job.
    NotRequired,
    /// Prerequisite is physically proven satisfied.
    Satisfied,
    /// Prerequisite still requires an operator or machine setup step.
    Pending { reason: String },
    /// Prerequisite is invalidated or incompatible with the profile.
    Blocked { reason: String },
}

impl SetupCheckStatus {
    /// Returns `true` if this check allows execution to proceed.
    pub fn allows_execution(&self) -> bool {
        matches!(self, Self::NotRequired | Self::Satisfied)
    }
}

/// Readiness of the current job setup anchored in `MachineState`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobSetupState {
    pub profile_id: Option<String>,
    pub profile_revision: Option<u32>,
    pub homing: SetupCheckStatus,
    pub xy_origin: SetupCheckStatus,
    pub z_reference: SetupCheckStatus,
    pub tool_and_fixture: SetupCheckStatus,
    pub accessory_interlocks: SetupCheckStatus,
    pub blocking_reasons: Vec<String>,
}

impl JobSetupState {
    /// Returns `true` only when every prerequisite is satisfied with zero blockers.
    pub fn is_ready(&self) -> bool {
        self.homing.allows_execution()
            && self.xy_origin.allows_execution()
            && self.z_reference.allows_execution()
            && self.tool_and_fixture.allows_execution()
            && self.accessory_interlocks.allows_execution()
            && self.blocking_reasons.is_empty()
    }
}

impl Default for JobSetupState {
    fn default() -> Self {
        Self {
            profile_id: None,
            profile_revision: None,
            homing: SetupCheckStatus::Pending {
                reason: "référencement XY non évalué".to_string(),
            },
            xy_origin: SetupCheckStatus::Pending {
                reason: "origine travail XY non évaluée".to_string(),
            },
            z_reference: SetupCheckStatus::Pending {
                reason: "référence Z non évaluée".to_string(),
            },
            tool_and_fixture: SetupCheckStatus::Pending {
                reason: "outil et bridage non confirmés".to_string(),
            },
            accessory_interlocks: SetupCheckStatus::NotRequired,
            blocking_reasons: vec!["Aucun profil ni prérequis de tâche évalué".to_string()],
        }
    }
}

/// Stateful execution lifecycle including pause and manual intervention.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ExecutionLifecycle {
    Idle,
    Loaded,
    PreflightFailed,
    Running,
    PauseRequested,
    PauseConfirmed,
    ManualIntervention,
    ResumePreparation,
    Completed,
    Aborted,
    Faulted,
}

/// Progress within a compiled `ExecutionPlan`.
///
/// Explicitly separates transmitted, acknowledged, and physically confirmed
/// events; none are conflated without protocol proof.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionState {
    pub lifecycle: ExecutionLifecycle,
    pub job_id: Option<String>,
    pub plan_hash: Option<String>,
    pub last_sent_event: Option<EventId>,
    pub last_acknowledged_event: Option<EventId>,
    pub last_confirmed_event: Option<EventId>,
    pub total_events: u64,
}

impl Default for ExecutionState {
    fn default() -> Self {
        Self {
            lifecycle: ExecutionLifecycle::Idle,
            job_id: None,
            plan_hash: None,
            last_sent_event: None,
            last_acknowledged_event: None,
            last_confirmed_event: None,
            total_events: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_machine_state_is_untrusted_and_setup_is_not_ready() {
        let machine = MachineState::default();
        assert_eq!(machine.homed_axes.get(&Axis::X), Some(&TrustLevel::Unknown));
        assert_eq!(machine.xy_work_origin_trust, TrustLevel::Unknown);
        assert_eq!(machine.z_reference_trust, TrustLevel::Unknown);

        let setup = JobSetupState::default();
        assert!(!setup.is_ready());
    }

    #[test]
    fn event_id_formats_deterministically() {
        assert_eq!(EventId(1).to_string(), "E000001");
        assert_eq!(EventId(1829).to_string(), "E001829");
    }

    #[test]
    fn unit_conversion_to_mm_is_exact() {
        assert!((LengthUnit::Inches.to_mm(1.0) - 25.4).abs() < f64::EPSILON);
        assert!((LengthUnit::Millimetres.to_mm(12.5) - 12.5).abs() < f64::EPSILON);
    }
}
