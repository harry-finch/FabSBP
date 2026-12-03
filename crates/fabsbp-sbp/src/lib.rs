//! OpenSBP frontend parser, stateful interpreter, and deterministic `ExecutionPlan` compiler (`M5` / `R-006`).

pub mod expr;
pub mod plan;
pub mod timing;

use fabsbp_core::{
    DistanceMode, EventId, LengthUnit, Point3Mm, ProgramState, SourceSpan, ZReferenceSurface,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::expr::{eval_expr, ExprError};
pub use crate::plan::{
    BoundingBox3Mm, CompileWarning, ExecutionEvent, ExecutionEventKind, ExecutionPlan,
    JobMetadataHints, PlanSummary, SetupHookKind, SpindleIntent, SBP_COMPILER_VERSION,
};
pub use crate::timing::{
    compute_runtime_eta, estimate_plan_timeline, format_duration_hms, JobTimeline,
    RuntimeEtaSnapshot, TimelineEntry, TimelineSegmentClass, TimingAssumptions,
};

/// Initial empty program state helper for offline tooling.
pub fn initial_program_state() -> ProgramState {
    ProgramState::default()
}

/// Structured compilation error pointing to an exact OpenSBP source line.
#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize, Deserialize)]
#[error("[{code}] ligne {line} : {message}")]
pub struct CompileError {
    pub code: String,
    pub line: usize,
    pub message: String,
    pub raw_line: String,
}

/// Collection of all fatal diagnostics encountered while compiling an OpenSBP file.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("échec de compilation OpenSBP ({} erreur(s))", .errors.len())]
pub struct CompileFailure {
    pub errors: Vec<CompileError>,
}

/// Strips trailing OpenSBP comments (`'`) while respecting quoted strings.
fn strip_comment(line: &str) -> &str {
    let mut in_quotes = false;
    for (idx, ch) in line.char_indices() {
        match ch {
            '"' => in_quotes = !in_quotes,
            '\'' if !in_quotes => return &line[..idx],
            _ => {}
        }
    }
    line
}

/// Splits comma-separated arguments while preserving quoted strings and empty modal slots.
fn split_csv_args(input: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    for ch in input.chars() {
        match ch {
            '"' => {
                in_quotes = !in_quotes;
                current.push(ch);
            }
            ',' if !in_quotes => {
                parts.push(current.trim().to_string());
                current.clear();
            }
            _ => current.push(ch),
        }
    }
    parts.push(current.trim().to_string());
    parts
}

/// Recognizes the canonical VCarve / PartWorks unit-check header:
/// `IF %(25)=0 THEN GOTO UNIT_ERROR` (expects metric mm) or
/// `IF %(25)=1 THEN GOTO UNIT_ERROR` (expects inches).
fn match_unit_guard(trimmed: &str) -> Option<LengthUnit> {
    let compact: String = trimmed
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| c.to_ascii_uppercase())
        .collect();
    if compact == "IF%(25)=0THENGOTOUNIT_ERROR" {
        Some(LengthUnit::Millimetres)
    } else if compact == "IF%(25)=1THENGOTOUNIT_ERROR" {
        Some(LengthUnit::Inches)
    } else {
        None
    }
}

struct Compiler {
    file: String,
    state: ProgramState,
    hints: JobMetadataHints,
    events: Vec<ExecutionEvent>,
    warnings: Vec<CompileWarning>,
    errors: Vec<CompileError>,
    bounds: Option<BoundingBox3Mm>,
    summary: PlanSummary,
    next_event_id: u64,
    ended: bool,
    in_unit_error_handler: bool,
}

impl Compiler {
    fn new(file: String, initial_state: ProgramState) -> Self {
        Self {
            file,
            state: initial_state,
            hints: JobMetadataHints::default(),
            events: Vec::new(),
            warnings: Vec::new(),
            errors: Vec::new(),
            bounds: None,
            summary: PlanSummary::default(),
            next_event_id: 1,
            ended: false,
            in_unit_error_handler: false,
        }
    }

    fn push_error(&mut self, code: &str, line: usize, raw: &str, message: String) {
        self.errors.push(CompileError {
            code: code.to_string(),
            line,
            message,
            raw_line: raw.to_string(),
        });
    }

    fn emit(&mut self, line: usize, raw: &str, kind: ExecutionEventKind) {
        let start_mm = self.state.logical_position_mm;
        ExecutionPlan::apply_event_to_program_state(&mut self.state, &kind);

        match &kind {
            ExecutionEventKind::SetUnit { unit }
            | ExecutionEventKind::AssertUnit { expected: unit } => {
                self.hints.declared_unit = Some(*unit);
            }
            ExecutionEventKind::LinearMove { target_mm, .. } => {
                self.summary.linear_moves += 1;
                self.record_point(*target_mm);
            }
            ExecutionEventKind::RapidMove { target_mm, .. } => {
                self.summary.rapid_moves += 1;
                self.record_point(*target_mm);
            }
            ExecutionEventKind::ArcMove {
                target_mm,
                center_offset_xy_mm,
                clockwise,
                ..
            } => {
                self.summary.arc_moves += 1;
                self.record_arc_bounds(start_mm, *target_mm, *center_offset_xy_mm, *clockwise);
            }
            ExecutionEventKind::SpindleIntent(_) => self.summary.spindle_intents += 1,
            ExecutionEventKind::OutputIntent { .. } => self.summary.output_intents += 1,
            ExecutionEventKind::ProgrammedPause { .. } => self.summary.pauses += 1,
            ExecutionEventKind::SetupHookIntent { .. } => self.summary.setup_hooks += 1,
            ExecutionEventKind::SetDistanceMode { .. }
            | ExecutionEventKind::SetVariable { .. }
            | ExecutionEventKind::SetMetadata { .. }
            | ExecutionEventKind::SetSpeeds { .. }
            | ExecutionEventKind::ProgramEnd => {}
        }

        let id = EventId(self.next_event_id);
        self.next_event_id += 1;
        self.events.push(ExecutionEvent {
            id,
            span: SourceSpan {
                file: self.file.clone(),
                line,
                column: 1,
                raw_line: raw.to_string(),
            },
            kind,
        });
        self.summary.total_events = self.events.len();
    }

    fn record_point(&mut self, p: Point3Mm) {
        match &mut self.bounds {
            Some(bbox) => bbox.expand(p),
            None => self.bounds = Some(BoundingBox3Mm { min: p, max: p }),
        }
    }

    /// Expands `self.bounds` with the exact analytical extrema of an XY arc (`AUD-002`):
    /// start, end, and any cardinal angle (`0, π/2, π, 3π/2`) traversed along the sweep.
    fn record_arc_bounds(
        &mut self,
        start_mm: Point3Mm,
        target_mm: Point3Mm,
        center_offset_xy_mm: (f64, f64),
        clockwise: bool,
    ) {
        self.record_point(start_mm);
        self.record_point(target_mm);

        let radius = center_offset_xy_mm.0.hypot(center_offset_xy_mm.1);
        if radius <= 1e-6 {
            return;
        }
        let cx = start_mm.x + center_offset_xy_mm.0;
        let cy = start_mm.y + center_offset_xy_mm.1;
        let a0 = (start_mm.y - cy).atan2(start_mm.x - cx);
        let a1 = (target_mm.y - cy).atan2(target_mm.x - cx);
        let mut sweep = if clockwise {
            (a0 - a1).rem_euclid(std::f64::consts::TAU)
        } else {
            (a1 - a0).rem_euclid(std::f64::consts::TAU)
        };
        if sweep <= 1e-6 {
            sweep = std::f64::consts::TAU;
        }

        let cardinals = [
            0.0_f64,
            std::f64::consts::FRAC_PI_2,
            std::f64::consts::PI,
            3.0 * std::f64::consts::FRAC_PI_2,
        ];
        for theta in cardinals {
            let dist = if clockwise {
                (a0 - theta).rem_euclid(std::f64::consts::TAU)
            } else {
                (theta - a0).rem_euclid(std::f64::consts::TAU)
            };
            if sweep >= std::f64::consts::TAU - 1e-6 || dist <= sweep + 1e-9 {
                let frac = (dist / sweep).clamp(0.0, 1.0);
                let z = start_mm.z + (target_mm.z - start_mm.z) * frac;
                self.record_point(Point3Mm {
                    x: cx + radius * theta.cos(),
                    y: cy + radius * theta.sin(),
                    z,
                });
            }
        }
    }

    fn eval_optional_arg(
        &mut self,
        args: &[String],
        idx: usize,
        line: usize,
        raw: &str,
    ) -> Result<Option<f64>, ()> {
        let Some(slot) = args.get(idx) else {
            return Ok(None);
        };
        if slot.is_empty() {
            return Ok(None);
        }
        match eval_expr(slot, &self.state.variables) {
            Ok(v) if v.is_finite() => Ok(Some(v)),
            Ok(_) => {
                self.push_error(
                    "SBP-103",
                    line,
                    raw,
                    format!("valeur numérique non finie dans l'argument {}", idx + 1),
                );
                Err(())
            }
            Err(err) => {
                let code = match err {
                    ExprError::UndefinedVariable(_) => "SBP-104",
                    ExprError::DivisionByZero => "SBP-105",
                    _ => "SBP-102",
                };
                self.push_error(code, line, raw, err.to_string());
                Err(())
            }
        }
    }

    fn resolve_axis(&self, current_mm: f64, arg: Option<f64>) -> f64 {
        match arg {
            None => current_mm,
            Some(v) => {
                let mm = self.state.unit.to_mm(v);
                match self.state.distance_mode {
                    DistanceMode::Absolute => mm,
                    DistanceMode::Relative => current_mm + mm,
                }
            }
        }
    }

    fn compile_line(&mut self, line_num: usize, raw_line: &str) {
        let trimmed = strip_comment(raw_line).trim();
        if trimmed.is_empty() {
            return;
        }
        if self.ended {
            // Standard VCarve / PartWorks unit-error trailer (`UNIT_ERROR: / CN, 91 / END`)
            if trimmed.eq_ignore_ascii_case("UNIT_ERROR:") {
                self.in_unit_error_handler = true;
                return;
            }
            if self.in_unit_error_handler {
                return;
            }
            self.warnings.push(CompileWarning {
                code: "SBP-W01".to_string(),
                line: line_num,
                message: "instruction présente après END ignorée dans le plan".to_string(),
            });
            return;
        }

        // Canonical VCarve/PartWorks unit assertion (`IF %(25)=0 THEN GOTO UNIT_ERROR`)
        if let Some(expected_unit) = match_unit_guard(trimmed) {
            self.emit(
                line_num,
                raw_line,
                ExecutionEventKind::AssertUnit {
                    expected: expected_unit,
                },
            );
            return;
        }

        // User variable assignment: &NAME = <expr | metadata text>
        if let Some(rest) = trimmed.strip_prefix('&') {
            self.compile_assignment(line_num, raw_line, rest);
            return;
        }

        // Extract leading mnemonic (before first comma or whitespace)
        let split_pos = trimmed
            .find(|c: char| c == ',' || c.is_whitespace())
            .unwrap_or(trimmed.len());
        let mnemonic = trimmed[..split_pos].to_ascii_uppercase();
        let tail = trimmed[split_pos..].trim();
        let args = if let Some(after_comma) = tail.strip_prefix(',') {
            split_csv_args(after_comma)
        } else if tail.is_empty() {
            Vec::new()
        } else {
            split_csv_args(tail)
        };

        // Explicit rejection of out-of-scope dynamic control flow / labels / sensor branches
        if mnemonic.ends_with(':')
            || matches!(
                mnemonic.as_str(),
                "GOTO" | "GOSUB" | "RETURN" | "INPUT" | "IF" | "ON" | "SUB"
            )
        {
            self.push_error(
                "SBP-201",
                line_num,
                raw_line,
                format!(
                    "construction dynamique '{mnemonic}' hors périmètre déterministe de M5 (rejet explicite)"
                ),
            );
            return;
        }

        self.dispatch_command(&mnemonic, &args, line_num, raw_line);
    }

    fn compile_assignment(&mut self, line_num: usize, raw_line: &str, rest: &str) {
        let Some((lhs, rhs)) = rest.split_once('=') else {
            self.push_error(
                "SBP-101",
                line_num,
                raw_line,
                "affectation de variable attendue au format `&NOM = expression`".to_string(),
            );
            return;
        };
        let var_name = lhs.trim().to_ascii_uppercase();
        let rhs_trimmed = rhs.trim();
        if var_name.is_empty()
            || !var_name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_')
        {
            self.push_error(
                "SBP-101",
                line_num,
                raw_line,
                format!("nom de variable utilisateur invalide : '&{var_name}'"),
            );
            return;
        }

        // Known PartWorks/VCarve textual metadata variables (e.g. `&PWZorigin = Table Surface`)
        if var_name == "PWZORIGIN" || var_name == "TOOLNAME" || rhs_trimmed.starts_with('"') {
            let clean_val = rhs_trimmed.trim_matches('"').trim().to_string();
            if var_name == "PWZORIGIN" {
                let lower = clean_val.to_ascii_lowercase();
                if lower.contains("material") || lower.contains("top") {
                    self.hints.declared_z_surface = Some(ZReferenceSurface::StockTop);
                } else if lower.contains("table")
                    || lower.contains("bed")
                    || lower.contains("spoil")
                {
                    self.hints.declared_z_surface = Some(ZReferenceSurface::Spoilboard);
                }
            }
            self.emit(
                line_num,
                raw_line,
                ExecutionEventKind::SetMetadata {
                    key: var_name,
                    value: clean_val,
                },
            );
            return;
        }

        match eval_expr(rhs_trimmed, &self.state.variables) {
            Ok(value) if value.is_finite() => {
                if var_name == "PWSAFEZ" {
                    self.hints.declared_safe_z_mm = Some(self.state.unit.to_mm(value));
                } else if var_name == "PWMATERIAL" {
                    self.hints.declared_material_thickness_mm = Some(self.state.unit.to_mm(value));
                } else if var_name == "TOOL" && value >= 0.0 && value.fract().abs() < 1e-9 {
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    {
                        self.hints.declared_tool_number = Some(value as u32);
                    }
                }
                self.emit(
                    line_num,
                    raw_line,
                    ExecutionEventKind::SetVariable {
                        name: var_name,
                        value,
                    },
                );
            }
            Ok(_) => self.push_error(
                "SBP-103",
                line_num,
                raw_line,
                "valeur non finie affectée à une variable".to_string(),
            ),
            Err(err) => self.push_error("SBP-102", line_num, raw_line, err.to_string()),
        }
    }

    fn dispatch_command(&mut self, mnemonic: &str, args: &[String], line: usize, raw: &str) {
        match mnemonic {
            "SA" => self.emit(
                line,
                raw,
                ExecutionEventKind::SetDistanceMode {
                    mode: DistanceMode::Absolute,
                },
            ),
            "SR" => self.emit(
                line,
                raw,
                ExecutionEventKind::SetDistanceMode {
                    mode: DistanceMode::Relative,
                },
            ),
            "VD" => self.compile_vd(args, line, raw),
            "SF" => self.compile_sf(args, line),
            "MS" => self.compile_speeds(args, line, raw, false),
            "JS" => self.compile_speeds(args, line, raw, true),
            "VS" => self.compile_vs(args, line, raw),
            "M2" | "M3" | "MX" | "MY" | "MZ" => {
                self.compile_motion(mnemonic, args, line, raw, false);
            }
            "J2" | "J3" | "JX" | "JY" | "JZ" => {
                self.compile_motion(mnemonic, args, line, raw, true);
            }
            "MH" => self.compile_home_xy_move(line, raw, false),
            "JH" => self.compile_home_xy_move(line, raw, true),
            "CG" => self.compile_arc(args, line, raw),
            "TR" => self.compile_tr(args, line, raw),
            "SO" => self.compile_so(args, line, raw),
            "PAUSE" => self.compile_pause(args, line, raw),
            "CN" => self.compile_cn(args, line, raw),
            "C2" => self.emit(
                line,
                raw,
                ExecutionEventKind::SetupHookIntent {
                    hook: SetupHookKind::AutoZeroZPlate,
                },
            ),
            "C3" => self.emit(
                line,
                raw,
                ExecutionEventKind::SetupHookIntent {
                    hook: SetupHookKind::HomeXySwitches,
                },
            ),
            "C6" => self.emit(
                line,
                raw,
                ExecutionEventKind::SpindleIntent(SpindleIntent::Start),
            ),
            "C7" => self.emit(
                line,
                raw,
                ExecutionEventKind::SpindleIntent(SpindleIntent::Stop),
            ),
            "C9" => self.emit(
                line,
                raw,
                ExecutionEventKind::SetupHookIntent {
                    hook: SetupHookKind::ToolChangeCheck,
                },
            ),
            "END" => {
                self.emit(line, raw, ExecutionEventKind::ProgramEnd);
                self.ended = true;
            }
            _ => self.push_error(
                "SBP-202",
                line,
                raw,
                format!("commande OpenSBP inconnue ou non prise en charge : '{mnemonic}'"),
            ),
        }
    }

    fn compile_cn(&mut self, args: &[String], line: usize, raw: &str) {
        let Ok(Some(num)) = self.eval_optional_arg(args, 0, line, raw) else {
            self.push_error(
                "SBP-112",
                line,
                raw,
                "CN requiert un numéro de routine personnalisé".to_string(),
            );
            return;
        };
        if (num - 90.0).abs() < 1e-9 {
            self.emit(
                line,
                raw,
                ExecutionEventKind::SetupHookIntent {
                    hook: SetupHookKind::LoadMachineVariables,
                },
            );
        } else {
            self.push_error(
                "SBP-202",
                line,
                raw,
                format!("routine personnalisée CN,{num} non prise en charge explicitement en M5"),
            );
        }
    }

    fn compile_vd(&mut self, args: &[String], line: usize, raw: &str) {
        // In official OpenSBP, `VD, , , <units>` uses the 3rd parameter (index 2): 0 = inches, 1 = mm.
        if let Ok(Some(unit_flag)) = self.eval_optional_arg(args, 2, line, raw) {
            if (unit_flag - 1.0).abs() < 1e-9 {
                self.emit(
                    line,
                    raw,
                    ExecutionEventKind::SetUnit {
                        unit: LengthUnit::Millimetres,
                    },
                );
            } else if unit_flag.abs() < 1e-9 {
                self.emit(
                    line,
                    raw,
                    ExecutionEventKind::SetUnit {
                        unit: LengthUnit::Inches,
                    },
                );
            } else {
                self.push_error(
                    "SBP-106",
                    line,
                    raw,
                    format!("drapeau d'unité VD invalide ({unit_flag}, attendu 0=pouces ou 1=mm)"),
                );
            }
        }
    }

    fn compile_sf(&mut self, args: &[String], line: usize) {
        if let Some(arg) = args.first() {
            if arg == "0" {
                self.warnings.push(CompileWarning {
                    code: "SBP-W02".to_string(),
                    line,
                    message: "SF,0 demandé dans le fichier source : FabSBP ne désactive jamais silencieusement les limites matérielles".to_string(),
                });
            }
        }
    }

    fn compile_speeds(&mut self, args: &[String], line: usize, raw: &str, is_jog: bool) {
        let Ok(xy_raw) = self.eval_optional_arg(args, 0, line, raw) else {
            return;
        };
        let Ok(z_raw) = self.eval_optional_arg(args, 1, line, raw) else {
            return;
        };
        let to_mm_min = |v: f64| self.state.unit.to_mm(v) * 60.0;
        let xy = xy_raw.map(to_mm_min);
        let z = z_raw.map(to_mm_min);

        if xy.is_some_and(|v| v <= 0.0) || z.is_some_and(|v| v <= 0.0) {
            self.push_error(
                "SBP-107",
                line,
                raw,
                "les vitesses d'avance ou de déplacement doivent être strictement positives"
                    .to_string(),
            );
            return;
        }

        let kind = if is_jog {
            ExecutionEventKind::SetSpeeds {
                move_xy_mm_min: None,
                move_z_mm_min: None,
                jog_xy_mm_min: xy,
                jog_z_mm_min: z,
            }
        } else {
            ExecutionEventKind::SetSpeeds {
                move_xy_mm_min: xy,
                move_z_mm_min: z,
                jog_xy_mm_min: None,
                jog_z_mm_min: None,
            }
        };
        self.emit(line, raw, kind);
    }

    fn compile_vs(&mut self, args: &[String], line: usize, raw: &str) {
        let Ok(m_xy) = self.eval_optional_arg(args, 0, line, raw) else {
            return;
        };
        let Ok(m_z) = self.eval_optional_arg(args, 1, line, raw) else {
            return;
        };
        let Ok(j_xy) = self.eval_optional_arg(args, 4, line, raw) else {
            return;
        };
        let Ok(j_z) = self.eval_optional_arg(args, 5, line, raw) else {
            return;
        };
        let to_mm_min = |v: f64| self.state.unit.to_mm(v) * 60.0;
        self.emit(
            line,
            raw,
            ExecutionEventKind::SetSpeeds {
                move_xy_mm_min: m_xy.map(to_mm_min),
                move_z_mm_min: m_z.map(to_mm_min),
                jog_xy_mm_min: j_xy.map(to_mm_min),
                jog_z_mm_min: j_z.map(to_mm_min),
            },
        );
    }

    fn compile_motion(
        &mut self,
        mnemonic: &str,
        args: &[String],
        line: usize,
        raw: &str,
        is_rapid: bool,
    ) {
        let cur = self.state.logical_position_mm;
        let target = match mnemonic {
            "MX" | "JX" => {
                let Ok(x) = self.eval_optional_arg(args, 0, line, raw) else {
                    return;
                };
                Point3Mm {
                    x: self.resolve_axis(cur.x, x),
                    ..cur
                }
            }
            "MY" | "JY" => {
                let Ok(y) = self.eval_optional_arg(args, 0, line, raw) else {
                    return;
                };
                Point3Mm {
                    y: self.resolve_axis(cur.y, y),
                    ..cur
                }
            }
            "MZ" | "JZ" => {
                let Ok(z) = self.eval_optional_arg(args, 0, line, raw) else {
                    return;
                };
                Point3Mm {
                    z: self.resolve_axis(cur.z, z),
                    ..cur
                }
            }
            "M2" | "J2" => {
                let Ok(x) = self.eval_optional_arg(args, 0, line, raw) else {
                    return;
                };
                let Ok(y) = self.eval_optional_arg(args, 1, line, raw) else {
                    return;
                };
                Point3Mm {
                    x: self.resolve_axis(cur.x, x),
                    y: self.resolve_axis(cur.y, y),
                    z: cur.z,
                }
            }
            _ => {
                let Ok(x) = self.eval_optional_arg(args, 0, line, raw) else {
                    return;
                };
                let Ok(y) = self.eval_optional_arg(args, 1, line, raw) else {
                    return;
                };
                let Ok(z) = self.eval_optional_arg(args, 2, line, raw) else {
                    return;
                };
                Point3Mm {
                    x: self.resolve_axis(cur.x, x),
                    y: self.resolve_axis(cur.y, y),
                    z: self.resolve_axis(cur.z, z),
                }
            }
        };

        let kind = if is_rapid {
            ExecutionEventKind::RapidMove {
                target_mm: target,
                jog_xy_mm_min: self.state.jog_speed_xy_mm_min,
                jog_z_mm_min: self.state.jog_speed_z_mm_min,
            }
        } else {
            ExecutionEventKind::LinearMove {
                target_mm: target,
                feed_xy_mm_min: self.state.move_speed_xy_mm_min,
                feed_z_mm_min: self.state.move_speed_z_mm_min,
            }
        };
        self.emit(line, raw, kind);
    }

    fn compile_home_xy_move(&mut self, line: usize, raw: &str, is_rapid: bool) {
        let target = Point3Mm {
            x: 0.0,
            y: 0.0,
            z: self.state.logical_position_mm.z,
        };
        let kind = if is_rapid {
            ExecutionEventKind::RapidMove {
                target_mm: target,
                jog_xy_mm_min: self.state.jog_speed_xy_mm_min,
                jog_z_mm_min: self.state.jog_speed_z_mm_min,
            }
        } else {
            ExecutionEventKind::LinearMove {
                target_mm: target,
                feed_xy_mm_min: self.state.move_speed_xy_mm_min,
                feed_z_mm_min: self.state.move_speed_z_mm_min,
            }
        };
        self.emit(line, raw, kind);
    }

    fn compile_arc(&mut self, args: &[String], line: usize, raw: &str) {
        // Real ShopBot/VCarve form: `CG, [diam], end_x, end_y, I, J, T, dir[, plunge]`
        // Compact form:             `CG, [diam], end_x, end_y, I, J, dir[, plunge]`
        let cur = self.state.logical_position_mm;
        let Ok(end_x) = self.eval_optional_arg(args, 1, line, raw) else {
            return;
        };
        let Ok(end_y) = self.eval_optional_arg(args, 2, line, raw) else {
            return;
        };
        let Ok(center_i) = self.eval_optional_arg(args, 3, line, raw) else {
            return;
        };
        let Ok(center_j) = self.eval_optional_arg(args, 4, line, raw) else {
            return;
        };

        let has_mode_flag = args.get(5).is_some_and(|s| {
            s.eq_ignore_ascii_case("T")
                || s.eq_ignore_ascii_case("O")
                || s.eq_ignore_ascii_case("I")
        });
        let dir_idx = if has_mode_flag { 6 } else { 5 };
        let plunge_idx = if has_mode_flag { 7 } else { 6 };

        let Ok(dir) = self.eval_optional_arg(args, dir_idx, line, raw) else {
            return;
        };
        let Ok(plunge) = self.eval_optional_arg(args, plunge_idx, line, raw) else {
            return;
        };

        let (Some(i_val), Some(j_val)) = (center_i, center_j) else {
            self.push_error(
                "SBP-108",
                line,
                raw,
                "CG requiert les décalages de centre I et J (arguments 4 et 5)".to_string(),
            );
            return;
        };

        let target = Point3Mm {
            x: self.resolve_axis(cur.x, end_x),
            y: self.resolve_axis(cur.y, end_y),
            z: match plunge {
                Some(dz) => cur.z - self.state.unit.to_mm(dz).abs(),
                None => cur.z,
            },
        };
        let clockwise = dir.unwrap_or(1.0) >= 0.0;
        let offset_mm = (self.state.unit.to_mm(i_val), self.state.unit.to_mm(j_val));

        self.emit(
            line,
            raw,
            ExecutionEventKind::ArcMove {
                target_mm: target,
                center_offset_xy_mm: offset_mm,
                clockwise,
                feed_xy_mm_min: self.state.move_speed_xy_mm_min,
            },
        );
    }

    fn compile_tr(&mut self, args: &[String], line: usize, raw: &str) {
        let Ok(Some(rpm)) = self.eval_optional_arg(args, 0, line, raw) else {
            self.push_error(
                "SBP-109",
                line,
                raw,
                "TR requiert une consigne de vitesse broche (tr/min)".to_string(),
            );
            return;
        };
        if rpm <= 0.0 {
            self.push_error(
                "SBP-109",
                line,
                raw,
                format!("vitesse broche TR invalide ({rpm} tr/min)"),
            );
            return;
        }
        self.emit(
            line,
            raw,
            ExecutionEventKind::SpindleIntent(SpindleIntent::SetSpeed { rpm }),
        );
    }

    fn compile_so(&mut self, args: &[String], line: usize, raw: &str) {
        let Ok(Some(out_num)) = self.eval_optional_arg(args, 0, line, raw) else {
            self.push_error(
                "SBP-110",
                line,
                raw,
                "SO requiert un numéro de sortie numérique".to_string(),
            );
            return;
        };
        let Ok(Some(out_val)) = self.eval_optional_arg(args, 1, line, raw) else {
            self.push_error(
                "SBP-110",
                line,
                raw,
                "SO requiert un état de sortie (0 ou 1)".to_string(),
            );
            return;
        };
        if !(1.0..=16.0).contains(&out_num) || (out_num.fract()).abs() > 1e-9 {
            self.push_error(
                "SBP-110",
                line,
                raw,
                format!("numéro de sortie SO invalide ({out_num}, attendu entier 1..=16)"),
            );
            return;
        }
        let active = if (out_val - 1.0).abs() < 1e-9 {
            true
        } else if out_val.abs() < 1e-9 {
            false
        } else {
            self.push_error(
                "SBP-110",
                line,
                raw,
                format!("état de sortie SO invalide ({out_val}, attendu 0 ou 1)"),
            );
            return;
        };

        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let output = out_num as u8;
        self.emit(
            line,
            raw,
            ExecutionEventKind::OutputIntent { output, active },
        );
    }

    fn compile_pause(&mut self, args: &[String], line: usize, raw: &str) {
        let Some(first) = args.first().filter(|s| !s.is_empty()) else {
            self.emit(
                line,
                raw,
                ExecutionEventKind::ProgrammedPause {
                    duration_seconds: None,
                    message: None,
                },
            );
            return;
        };
        if first.starts_with('"') && first.ends_with('"') && first.len() >= 2 {
            let msg = first[1..first.len() - 1].to_string();
            self.emit(
                line,
                raw,
                ExecutionEventKind::ProgrammedPause {
                    duration_seconds: None,
                    message: Some(msg),
                },
            );
            return;
        }
        if let Ok(Some(secs)) = self.eval_optional_arg(args, 0, line, raw) {
            if secs < 0.0 {
                self.push_error(
                    "SBP-111",
                    line,
                    raw,
                    "une durée PAUSE ne peut pas être négative".to_string(),
                );
                return;
            }
            self.emit(
                line,
                raw,
                ExecutionEventKind::ProgrammedPause {
                    duration_seconds: Some(secs),
                    message: None,
                },
            );
        }
    }
}

/// Compiles OpenSBP source text into a deterministic, traceable [`ExecutionPlan`].
pub fn compile_sbp(
    source_file: impl Into<String>,
    source: &str,
) -> Result<ExecutionPlan, CompileFailure> {
    let file = source_file.into();
    let initial_state = ProgramState::default();
    let mut compiler = Compiler::new(file.clone(), initial_state.clone());

    for (idx, raw_line) in source.lines().enumerate() {
        compiler.compile_line(idx + 1, raw_line);
    }

    if !compiler.errors.is_empty() {
        return Err(CompileFailure {
            errors: compiler.errors,
        });
    }

    let source_sha256 = plan::sha256_hex(source.as_bytes());
    let plan_sha256 = plan::compute_plan_sha256(&compiler.events);

    Ok(ExecutionPlan {
        compiler_version: SBP_COMPILER_VERSION.to_string(),
        source_file: file,
        source_sha256,
        plan_sha256,
        initial_state,
        metadata_hints: compiler.hints,
        events: compiler.events,
        bounds_mm: compiler.bounds,
        warnings: compiler.warnings,
        summary: compiler.summary,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE_METRIC: &str =
        include_str!("../../../tests/fixtures/sbp/synthetic/01-contour-metrique.sbp");
    const FIXTURE_INCHES: &str =
        include_str!("../../../tests/fixtures/sbp/synthetic/02-poche-pouces-relatif.sbp");
    const REAL_CONTOUR_1: &str = include_str!("../../../tests/fixtures/sbp/atelier/contour-1.sbp");
    const REAL_TR9: &str = include_str!("../../../tests/fixtures/sbp/atelier/tr9.sbp");
    const REAL_TROPHEE: &str = include_str!("../../../tests/fixtures/sbp/atelier/trophee.sbp");

    #[test]
    fn metric_fixture_compiles_deterministically_with_exact_bounds_and_replay() {
        let plan_a = compile_sbp("01-contour-metrique.sbp", FIXTURE_METRIC).expect("compile A");
        let plan_b = compile_sbp("01-contour-metrique.sbp", FIXTURE_METRIC).expect("compile B");
        assert_eq!(plan_a, plan_b);
        assert_eq!(plan_a.plan_sha256, plan_b.plan_sha256);

        let bounds = plan_a.bounds_mm.expect("motion bounds present");
        assert!((bounds.min.x - 0.0).abs() < 1e-6);
        assert!((bounds.max.x - 100.0).abs() < 1e-6);
        assert!((bounds.min.y - 0.0).abs() < 1e-6);
        // CG,,50,50,-25,0,-1 (CCW semicircle R=25 from (100,50) to (50,50)) bulges to Y = 75.0 mm (AUD-002).
        assert!((bounds.max.y - 75.0).abs() < 1e-6);
        assert!((bounds.min.z - (-6.0)).abs() < 1e-6);
        assert!((bounds.max.z - 20.0).abs() < 1e-6);

        assert_eq!(plan_a.summary.pauses, 1);
        assert_eq!(plan_a.summary.arc_moves, 1);
        assert_eq!(plan_a.summary.spindle_intents, 3);

        let pause_idx = plan_a
            .events
            .iter()
            .position(|e| matches!(e.kind, ExecutionEventKind::ProgrammedPause { .. }))
            .expect("pause event present");
        let state_before_pause = plan_a
            .reconstruct_program_state_before(pause_idx)
            .expect("state reconstructs");
        assert!(state_before_pause.spindle_commanded_on);
        assert_eq!(state_before_pause.spindle_rpm_commanded, Some(16000.0));
        assert_eq!(state_before_pause.variables.get("SAFEZ"), Some(&20.0));
    }

    #[test]
    fn inch_and_relative_fixture_converts_to_mm_and_recognizes_setup_hooks() {
        let plan = compile_sbp("02-poche-pouces-relatif.sbp", FIXTURE_INCHES).expect("compile");
        assert_eq!(plan.summary.setup_hooks, 2);
        assert_eq!(plan.summary.output_intents, 2);

        let bounds = plan.bounds_mm.expect("bounds");
        assert!((bounds.max.x - 50.8).abs() < 1e-6);
        assert!((bounds.min.z - (-6.35)).abs() < 1e-6);
    }

    #[test]
    fn real_workshop_vcarve_files_compile_cleanly_and_extract_z_surface_hints() {
        let contour = compile_sbp("contour-1.sbp", REAL_CONTOUR_1).expect("contour-1 compiles");
        assert_eq!(
            contour.metadata_hints.declared_z_surface,
            Some(ZReferenceSurface::StockTop)
        );
        assert_eq!(contour.metadata_hints.declared_safe_z_mm, Some(6.0));
        assert_eq!(
            contour.metadata_hints.declared_material_thickness_mm,
            Some(10.0)
        );
        assert_eq!(contour.metadata_hints.declared_tool_number, Some(1));
        assert!(contour.warnings.is_empty());

        let tr9 = compile_sbp("tr9.sbp", REAL_TR9).expect("tr9 compiles");
        assert_eq!(
            tr9.metadata_hints.declared_z_surface,
            Some(ZReferenceSurface::Spoilboard)
        );
        assert_eq!(tr9.metadata_hints.declared_safe_z_mm, Some(24.0));
        assert!(tr9.summary.arc_moves > 10, "TR9 must contain CG arcs");
        assert!(tr9.warnings.is_empty());

        let trophee = compile_sbp("trophee.sbp", REAL_TROPHEE).expect("trophee compiles");
        assert_eq!(
            trophee.metadata_hints.declared_z_surface,
            Some(ZReferenceSurface::StockTop)
        );
        let bounds = trophee.bounds_mm.expect("trophee bounds");
        assert!((bounds.min.z - (-19.200_001)).abs() < 1e-4);
        assert!(trophee.warnings.is_empty());
    }

    #[test]
    fn explicitly_rejects_unknown_commands_and_dynamic_control_flow() {
        let bad = "SA\nGOTO LOOP_START\nON INP(1)=1 GOTO STOP\nFOOBAR, 1, 2\n";
        let err = compile_sbp("bad.sbp", bad).unwrap_err();
        assert_eq!(err.errors.len(), 3);
        assert_eq!(err.errors[0].code, "SBP-201");
        assert_eq!(err.errors[0].line, 2);
        assert_eq!(err.errors[1].code, "SBP-201");
        assert_eq!(err.errors[1].line, 3);
        assert_eq!(err.errors[2].code, "SBP-202");
        assert_eq!(err.errors[2].line, 4);
    }

    #[test]
    fn timeline_and_runtime_eta_scale_cutting_only_and_use_plan_not_lines() {
        // 100 mm linear cut at 10 mm/s (10 s) + 1000 mm cut at 10 mm/s (100 s) + PAUSE 5 s
        let src = "SA\nVD,,,1\nMS,10,10\nM2,100,0\nM2,1100,0\nPAUSE 5\nEND\n";
        let plan = compile_sbp("eta.sbp", src).expect("compiles");
        let assumptions = TimingAssumptions {
            segment_overhead_s: 0.0,
            ..TimingAssumptions::default()
        };
        let tl = estimate_plan_timeline(&plan, assumptions);
        assert!((tl.total_cutting_s - 110.0).abs() < 1e-6);
        assert!((tl.total_dwell_s - 5.0).abs() < 1e-6);
        assert!((tl.total_planned_s - 115.0).abs() < 1e-6);

        // After first move (event idx 3): 10s / 115s = 8.69%, NOT 4/7 lines (57%)!
        let first_move_idx = plan
            .events
            .iter()
            .position(|e| matches!(e.kind, ExecutionEventKind::LinearMove { .. }))
            .unwrap();
        let eta_50 = compute_runtime_eta(&tl, Some(first_move_idx), 10.0, 12.0, 50, None);
        assert!((eta_50.progress_pct - (10.0 / 115.0) * 100.0).abs() < 1e-4);
        // Remaining = 100 s cutting scaled at 50% -> 200 s, plus 5 s unscaled dwell = 205 s.
        assert!((eta_50.planned_total_s - 115.0).abs() < 1e-6);
        assert!((eta_50.remaining_planned_s - 105.0).abs() < 1e-6);
        assert!((eta_50.remaining_adjusted_s - 205.0).abs() < 1e-6);
        assert!((eta_50.paused_s - 12.0).abs() < 1e-6);
    }

    #[test]
    fn real_workshop_files_produce_realistic_positive_timelines() {
        let tr9 = compile_sbp("tr9.sbp", REAL_TR9).expect("tr9 compiles");
        let tl = estimate_plan_timeline(&tr9, TimingAssumptions::default());
        assert!(tl.total_planned_s > 60.0, "tr9 must take > 1 min");
        assert!(tl.cutting_distance_mm > 5_000.0, "tr9 cuts > 5 m");
        assert!((tl.entries.last().unwrap().cumulative_progress_pct - 100.0).abs() < 1e-6);
    }

    #[test]
    #[allow(clippy::similar_names)]
    fn arc_move_bounds_include_intermediate_cardinal_extrema_and_full_circles() {
        // 1. CW semicircle from (20,20) to (40,20) with center offset (+10,0) -> bulges to Y=30!
        let cw_src = "SA\nVD,,,1\nMS,20,10\nJ2,20,20\nCG,,40,20,10,0,T,1\n";
        let cw_plan = compile_sbp("cw-semi.sbp", cw_src).expect("cw semicircle compiles");
        let cw_b = cw_plan.bounds_mm.expect("bounds");
        assert!((cw_b.min.x - 20.0).abs() < 1e-6);
        assert!((cw_b.max.x - 40.0).abs() < 1e-6);
        assert!((cw_b.min.y - 20.0).abs() < 1e-6);
        assert!(
            (cw_b.max.y - 30.0).abs() < 1e-6,
            "CW semicircle must include Y=30 bulge, got {}",
            cw_b.max.y
        );

        // 2. CCW semicircle from (20,20) to (40,20) with center offset (+10,0) -> bulges to Y=10!
        let ccw_src = "SA\nVD,,,1\nMS,20,10\nJ2,20,20\nCG,,40,20,10,0,T,-1\n";
        let ccw_plan = compile_sbp("ccw-semi.sbp", ccw_src).expect("ccw semicircle compiles");
        let ccw_b = ccw_plan.bounds_mm.expect("bounds");
        assert!(
            (ccw_b.min.y - 10.0).abs() < 1e-6,
            "CCW semicircle must include Y=10 bulge, got {}",
            ccw_b.min.y
        );
        assert!((ccw_b.max.y - 20.0).abs() < 1e-6);

        // 3. Full circle returning to start (20,20) with center (30,20), R=10 -> X=[20,40], Y=[10,30]!
        let full_src = "SA\nVD,,,1\nMS,20,10\nJ2,20,20\nCG,,20,20,10,0,T,1\n";
        let full_plan = compile_sbp("full-circle.sbp", full_src).expect("full circle compiles");
        let full_b = full_plan.bounds_mm.expect("bounds");
        assert!((full_b.min.x - 20.0).abs() < 1e-6);
        assert!((full_b.max.x - 40.0).abs() < 1e-6);
        assert!((full_b.min.y - 10.0).abs() < 1e-6);
        assert!((full_b.max.y - 30.0).abs() < 1e-6);
    }

    #[test]
    fn runtime_eta_prefix_sums_match_direct_suffix_summation_at_every_step() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/sbp/synthetic/01-contour-metrique.sbp");
        let raw = std::fs::read_to_string(&path).expect("fixture readable");
        let plan = compile_sbp("01-contour-metrique.sbp", &raw).expect("compiles");
        let timeline = estimate_plan_timeline(&plan, TimingAssumptions::default());

        let override_pct = 70_u16;
        let cal = 1.15_f64;

        for completed in [None]
            .into_iter()
            .chain((0..timeline.entries.len()).map(Some))
        {
            let eta = compute_runtime_eta(&timeline, completed, 1.0, 0.0, override_pct, Some(cal));
            let next_idx = completed.map_or(0, |idx| idx + 1);
            let mut expected_planned = 0.0_f64;
            let mut expected_adj = 0.0_f64;
            for entry in timeline.entries.iter().skip(next_idx) {
                expected_planned += entry.planned_duration_s;
                expected_adj += match entry.class {
                    TimelineSegmentClass::CuttingMove => {
                        entry.planned_duration_s * (100.0 / f64::from(override_pct)) * cal
                    }
                    TimelineSegmentClass::RapidMove => entry.planned_duration_s * cal,
                    TimelineSegmentClass::DwellOrSpindle
                    | TimelineSegmentClass::ModalOrMetadata => entry.planned_duration_s,
                };
            }
            assert!(
                (eta.remaining_planned_s - expected_planned).abs() < 1e-9,
                "remaining_planned_s mismatch at {completed:?}: {} vs {expected_planned}",
                eta.remaining_planned_s
            );
            assert!(
                (eta.remaining_adjusted_s - expected_adj).abs() < 1e-9,
                "remaining_adjusted_s mismatch at {completed:?}: {} vs {expected_adj}",
                eta.remaining_adjusted_s
            );
        }
    }
}
