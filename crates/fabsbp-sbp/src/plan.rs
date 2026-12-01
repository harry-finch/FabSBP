//! Semantic `ExecutionPlan` model, deterministic hashing, and logical state replay.

use fabsbp_core::{
    DistanceMode, EventId, LengthUnit, Point3Mm, ProgramState, SourceSpan, ZReferenceSurface,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Compiler schema version included in the deterministic plan hash.
pub const SBP_COMPILER_VERSION: &str = "fabsbp-sbp-0.2";

/// Structured spindle intent extracted from OpenSBP (`TR`, `C6`, `C7`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum SpindleIntent {
    SetSpeed { rpm: f64 },
    Start,
    Stop,
}

/// Structured workshop setup hook recognized from standard ShopBot `C*` / `CN` calls.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SetupHookKind {
    /// `C2` — Motorized Z-plate zeroing intent (requires dedicated safety gate).
    AutoZeroZPlate,
    /// `C3` — XY proximity-switch homing intent.
    HomeXySwitches,
    /// `C9` — Manual tool-change / tool verification intent (`&Tool`).
    ToolChangeCheck,
    /// `CN, 90` — Load machine variables reference (`Custom90.sbc`).
    LoadMachineVariables,
}

/// Typed semantic events emitted into an `ExecutionPlan`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ExecutionEventKind {
    SetUnit {
        unit: LengthUnit,
    },
    AssertUnit {
        expected: LengthUnit,
    },
    SetDistanceMode {
        mode: DistanceMode,
    },
    SetVariable {
        name: String,
        value: f64,
    },
    SetMetadata {
        key: String,
        value: String,
    },
    SetSpeeds {
        move_xy_mm_min: Option<f64>,
        move_z_mm_min: Option<f64>,
        jog_xy_mm_min: Option<f64>,
        jog_z_mm_min: Option<f64>,
    },
    LinearMove {
        target_mm: Point3Mm,
        feed_xy_mm_min: Option<f64>,
        feed_z_mm_min: Option<f64>,
    },
    RapidMove {
        target_mm: Point3Mm,
        jog_xy_mm_min: Option<f64>,
        jog_z_mm_min: Option<f64>,
    },
    ArcMove {
        target_mm: Point3Mm,
        center_offset_xy_mm: (f64, f64),
        clockwise: bool,
        feed_xy_mm_min: Option<f64>,
    },
    SpindleIntent(SpindleIntent),
    OutputIntent {
        output: u8,
        active: bool,
    },
    ProgrammedPause {
        duration_seconds: Option<f64>,
        message: Option<String>,
    },
    SetupHookIntent {
        hook: SetupHookKind,
    },
    ProgramEnd,
}

/// Single traceable event inside an [`ExecutionPlan`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExecutionEvent {
    pub id: EventId,
    pub span: SourceSpan,
    pub kind: ExecutionEventKind,
}

/// 3D geometric bounding box of all motion targets in millimetres.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BoundingBox3Mm {
    pub min: Point3Mm,
    pub max: Point3Mm,
}

impl BoundingBox3Mm {
    pub fn expand(&mut self, p: Point3Mm) {
        self.min.x = self.min.x.min(p.x);
        self.min.y = self.min.y.min(p.y);
        self.min.z = self.min.z.min(p.z);
        self.max.x = self.max.x.max(p.x);
        self.max.y = self.max.y.max(p.y);
        self.max.z = self.max.z.max(p.z);
    }
}

/// Non-fatal compilation warning with source location.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompileWarning {
    pub code: String,
    pub line: usize,
    pub message: String,
}

/// Declared setup hints extracted from standard OpenSBP post-processor headers
/// (e.g. VCarve `&PWZorigin`, `&PWSafeZ`, `&PWMaterial`, `&Tool`).
///
/// These hints describe job intent only; they NEVER prove physical setup state.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct JobMetadataHints {
    pub declared_unit: Option<LengthUnit>,
    pub declared_z_surface: Option<ZReferenceSurface>,
    pub declared_safe_z_mm: Option<f64>,
    pub declared_material_thickness_mm: Option<f64>,
    pub declared_tool_number: Option<u32>,
}

/// Aggregate counters useful for CLI inspection and UI pre-run summaries.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanSummary {
    pub total_events: usize,
    pub linear_moves: usize,
    pub rapid_moves: usize,
    pub arc_moves: usize,
    pub spindle_intents: usize,
    pub output_intents: usize,
    pub pauses: usize,
    pub setup_hooks: usize,
}

/// Deterministic compiled execution plan produced from an OpenSBP source file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExecutionPlan {
    pub compiler_version: String,
    pub source_file: String,
    pub source_sha256: String,
    pub plan_sha256: String,
    pub initial_state: ProgramState,
    pub metadata_hints: JobMetadataHints,
    pub events: Vec<ExecutionEvent>,
    pub bounds_mm: Option<BoundingBox3Mm>,
    pub warnings: Vec<CompileWarning>,
    pub summary: PlanSummary,
}

impl ExecutionPlan {
    /// Applies one semantic event's pure logical effect to a `ProgramState`.
    ///
    /// Never performs physical I/O; used both during compilation and for
    /// deterministic recovery state reconstruction.
    pub fn apply_event_to_program_state(state: &mut ProgramState, kind: &ExecutionEventKind) {
        match kind {
            ExecutionEventKind::SetUnit { unit }
            | ExecutionEventKind::AssertUnit { expected: unit } => state.unit = *unit,
            ExecutionEventKind::SetDistanceMode { mode } => state.distance_mode = *mode,
            ExecutionEventKind::SetVariable { name, value } => {
                state.variables.insert(name.clone(), *value);
            }
            ExecutionEventKind::SetSpeeds {
                move_xy_mm_min,
                move_z_mm_min,
                jog_xy_mm_min,
                jog_z_mm_min,
            } => {
                if let Some(v) = move_xy_mm_min {
                    state.move_speed_xy_mm_min = Some(*v);
                }
                if let Some(v) = move_z_mm_min {
                    state.move_speed_z_mm_min = Some(*v);
                }
                if let Some(v) = jog_xy_mm_min {
                    state.jog_speed_xy_mm_min = Some(*v);
                }
                if let Some(v) = jog_z_mm_min {
                    state.jog_speed_z_mm_min = Some(*v);
                }
            }
            ExecutionEventKind::LinearMove { target_mm, .. }
            | ExecutionEventKind::RapidMove { target_mm, .. }
            | ExecutionEventKind::ArcMove { target_mm, .. } => {
                state.logical_position_mm = *target_mm;
            }
            ExecutionEventKind::SpindleIntent(intent) => match intent {
                SpindleIntent::SetSpeed { rpm } => state.spindle_rpm_commanded = Some(*rpm),
                SpindleIntent::Start => state.spindle_commanded_on = true,
                SpindleIntent::Stop => state.spindle_commanded_on = false,
            },
            ExecutionEventKind::OutputIntent { output, active } => {
                state.logical_outputs.insert(*output, *active);
            }
            ExecutionEventKind::SetMetadata { .. }
            | ExecutionEventKind::ProgrammedPause { .. }
            | ExecutionEventKind::SetupHookIntent { .. }
            | ExecutionEventKind::ProgramEnd => {}
        }
    }

    /// Deterministically reconstructs the logical `ProgramState` required right
    /// before executing `events[event_index]` (or the final state when
    /// `event_index == events.len()`).
    pub fn reconstruct_program_state_before(&self, event_index: usize) -> Option<ProgramState> {
        if event_index > self.events.len() {
            return None;
        }
        let mut state = self.initial_state.clone();
        for ev in &self.events[..event_index] {
            Self::apply_event_to_program_state(&mut state, &ev.kind);
        }
        Some(state)
    }

    /// Looks up all compiled events originating from a 1-based source line number.
    pub fn events_for_source_line(&self, line: usize) -> Vec<&ExecutionEvent> {
        self.events.iter().filter(|e| e.span.line == line).collect()
    }
}

/// Computes a lowercase hex SHA-256 digest of raw bytes.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

/// Computes a deterministic SHA-256 fingerprint for a compiled event list.
pub fn compute_plan_sha256(events: &[ExecutionEvent]) -> String {
    let canonical = serde_json::to_vec(&(SBP_COMPILER_VERSION, events))
        .expect("execution events serialize deterministically");
    sha256_hex(&canonical)
}
