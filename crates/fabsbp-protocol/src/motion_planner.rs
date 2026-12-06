//! Unified offline & V2xx motion planner supporting:
//! - `R-033`: Planned feed-rate map, real slowdown causes, and chip-load calculation (`mm/tooth`).
//! - `R-034`: Explicit contour modes (`Legacy`, `ExactStop`, `Blended { max_deviation_mm }`),
//!   separate arc chord tolerance, pre-execution resolution/envelope validation, and exact
//!   encoded-vs-reference contour deviation measurement.
//! - `R-035`: Per-axis velocity/acceleration look-ahead across arbitrarily long continuous chains
//!   (no 180/181 batch boundary drop), tangent line–arc continuity with centripetal `v²/R` axis
//!   projection, and isolated `Trapezoidal` vs `SCurve` jerk-limited plan comparison.

use crate::live_dry_run::{
    arc_ramps, cutting_run_len, effective_live_feed_mm_s, encode_dry_run_steps_offline,
    historical_chain, polyline_ramps, reconstruct_trajectory_from_blocks, DecodedTrajectory,
    LiveDryRunStep, MotionRamp,
};
use crate::live_manual::{
    pack_stream_192, push_interpolated_segment_steps, MANUAL_MAX_SPEED_XY_MM_S,
    MANUAL_MAX_SPEED_Z_MM_S, MANUAL_START_SPEED_MM_S, V2XX_MIN_ENCODABLE_SPEED_MM_S,
};
use crate::stepgen::{mm_to_steps, steps_to_mm, STEPS_PER_MM_XY, V2XX_CUT_BLOCK_LEN};
use crate::v2xx::{decode_step_stream, verify_motion_block};
use crate::ProtocolError;
use fabsbp_core::Point3Mm;
use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;

/// Ramp acceleration profile (`R-035`: S-curve is evaluated separately with all other settings fixed).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RampProfile {
    Trapezoidal,
    SCurve { max_jerk_mm_s3: f64 },
}

/// Per-axis kinematic limits used by the look-ahead planner (`R-035`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AxisDynamics {
    pub max_speed_mm_s: [f64; 3],
    pub max_accel_mm_s2: [f64; 3],
    pub ramp_profile: RampProfile,
}

impl Default for AxisDynamics {
    fn default() -> Self {
        Self {
            max_speed_mm_s: [
                MANUAL_MAX_SPEED_XY_MM_S,
                MANUAL_MAX_SPEED_XY_MM_S,
                MANUAL_MAX_SPEED_Z_MM_S,
            ],
            max_accel_mm_s2: [320.0, 320.0, 200.0],
            ramp_profile: RampProfile::Trapezoidal,
        }
    }
}

/// Explicit contour fidelity mode (`R-034`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum ContourMode {
    /// Preserves historical behavior for existing projects.
    #[default]
    Legacy,
    /// Visits every programmed vertex within axis resolution (`±1` step) with corner stop.
    ExactStop,
    /// Allows geometric corner blending on admissible junctions up to `max_deviation_mm`.
    Blended { max_deviation_mm: f64 },
}

impl ContourMode {
    #[must_use]
    pub fn journal_tag(self) -> String {
        match self {
            Self::Legacy => "legacy".to_owned(),
            Self::ExactStop => "exact_stop".to_owned(),
            Self::Blended { .. } => "blended".to_owned(),
        }
    }

    #[must_use]
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn tolerance_um(self) -> Option<u32> {
        match self {
            Self::Blended { max_deviation_mm }
                if max_deviation_mm.is_finite() && max_deviation_mm > 0.0 =>
            {
                Some((max_deviation_mm * 1000.0).round() as u32)
            }
            _ => None,
        }
    }
}

/// Separate geometric settings for arc discretization and junction blending (`R-034`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ContourConfig {
    pub mode: ContourMode,
    /// Maximum chordal sagitta allowed when discretizing arcs (`mm`).
    pub arc_chord_tolerance_mm: f64,
    /// Optional machine envelope `(X, Y, Z)` in `mm` for pre-execution bounds checks.
    pub envelope_mm: Option<[f64; 3]>,
}

impl Default for ContourConfig {
    fn default() -> Self {
        Self {
            mode: ContourMode::Legacy,
            arc_chord_tolerance_mm: 0.02,
            envelope_mm: None,
        }
    }
}

impl ContourConfig {
    #[must_use]
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn chord_tolerance_um(self) -> Option<u32> {
        (self.arc_chord_tolerance_mm.is_finite() && self.arc_chord_tolerance_mm > 0.0)
            .then(|| (self.arc_chord_tolerance_mm * 1000.0).round() as u32)
    }
}

/// Minimum contour deviation physically achievable at XY step resolution (`sqrt(2) / (2 * 78.74) ≈ 0.009 mm`).
#[must_use]
pub fn min_resolvable_contour_tolerance_mm() -> f64 {
    (2.0_f64.sqrt() / (2.0 * STEPS_PER_MM_XY)).max(0.009)
}

/// Validates contour tolerances against machine step resolution and working envelope before execution (`R-034`).
#[must_use]
pub fn validate_contour_config(
    config: &ContourConfig,
    path_bounds_mm: Option<(Point3Mm, Point3Mm)>,
) -> Vec<String> {
    let mut issues = Vec::new();
    let min_res = min_resolvable_contour_tolerance_mm();

    if !config.arc_chord_tolerance_mm.is_finite() || config.arc_chord_tolerance_mm < min_res {
        issues.push(format!(
            "Flèche d’arc demandée ({:.4} mm) impossible à la résolution du profil (minimum réalisable : {:.3} mm).",
            config.arc_chord_tolerance_mm, min_res
        ));
    }

    if let ContourMode::Blended { max_deviation_mm } = config.mode {
        if !max_deviation_mm.is_finite() || max_deviation_mm < min_res {
            issues.push(format!(
                "Tolérance de contour demandée ({max_deviation_mm:.4} mm) impossible à la résolution du profil (minimum réalisable : {min_res:.3} mm)."
            ));
        }
    }

    if let (Some(env), Some((bmin, bmax))) = (config.envelope_mm, path_bounds_mm) {
        let eps = 0.01;
        if bmin.x < -eps
            || bmax.x > env[0] + eps
            || bmin.y < -eps
            || bmax.y > env[1] + eps
            || bmin.z < -env[2] - eps
            || bmax.z > env[2] + eps
        {
            issues.push(format!(
                "Trajectoire incompatible avec l’enveloppe machine ({:.0} × {:.0} × {:.1} mm).",
                env[0], env[1], env[2]
            ));
        }
    }

    issues
}

/// Explicit cause of a local feed slowdown (`R-033`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SlowdownCause {
    None,
    Ramp,
    AxisCeiling,
    Junction,
    ChainingLimit,
    ProgrammedStop,
    Undetermined,
}

/// Semantic move kind in the planned feed map (`R-033`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlannedMoveKind {
    Cut,
    Rapid,
    Pause,
}

/// One planned motion or pause segment carrying exact planned speed and slowdown cause (`R-033` / `R-035`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlannedSegment {
    pub event_index: usize,
    pub source_line: usize,
    pub kind: PlannedMoveKind,
    pub start_mm: Point3Mm,
    pub end_mm: Point3Mm,
    pub length_mm: f64,
    pub programmed_feed_mm_min: Option<f64>,
    pub entry_feed_mm_min: f64,
    pub cruise_feed_mm_min: f64,
    pub exit_feed_mm_min: f64,
    pub local_planned_feed_mm_min: Option<f64>,
    pub slowdown_cause: SlowdownCause,
    pub duration_s: f64,
    pub axis_speed_mm_s: [f64; 3],
    pub axis_accel_mm_s2: [f64; 3],
}

/// Complete planned motion output usable both for UI feed-map preview (`R-033`) and V2xx encoding (`R-034`/`R-035`).
#[derive(Debug, Clone, PartialEq)]
pub struct PlannedMotion {
    pub segments: Vec<PlannedSegment>,
    pub total_duration_s: f64,
    pub min_junction_feed_mm_min: Option<f64>,
    pub max_axis_speed_mm_s: [f64; 3],
    pub max_axis_accel_mm_s2: [f64; 3],
    pub warnings: Vec<String>,
}

/// Computes indicative chip load (`mm/tooth`) on cutting moves (`R-033`).
///
/// Formula: `local_feed_mm_min / (rpm * flutes)`.
/// Returns `None` whenever feed, RPM, or flute count is absent, non-positive, or non-finite.
#[must_use]
pub fn chip_load_mm_per_tooth(
    local_feed_mm_min: Option<f64>,
    rpm: Option<f64>,
    flutes: Option<u8>,
) -> Option<f64> {
    let feed = local_feed_mm_min?;
    let speed_rpm = rpm?;
    let teeth = flutes?;
    if !feed.is_finite() || feed <= 0.0 || !speed_rpm.is_finite() || speed_rpm <= 0.0 || teeth == 0
    {
        return None;
    }
    Some(feed / (speed_rpm * f64::from(teeth)))
}

#[derive(Debug, Clone)]
struct GeomElem {
    event_index: usize,
    source_line: usize,
    kind: PlannedMoveKind,
    start_mm: Point3Mm,
    end_mm: Point3Mm,
    len_mm: f64,
    unit: [f64; 3],
    programmed_feed_mm_s: Option<f64>,
    /// Curvature radius in XY (`mm`) if this element belongs to an arc or corner fillet.
    radius_mm: Option<f64>,
    /// Unit normal vector in XY pointing toward the center of curvature (for axis projection of `v²/R`).
    normal_xy: Option<[f64; 2]>,
    /// Whether an exact stop is forced immediately BEFORE this element.
    hard_stop_before: bool,
    /// Whether an exact stop is forced immediately AFTER this element.
    hard_stop_after: bool,
    /// Pause duration if `kind == Pause`.
    pause_duration_s: f64,
}

fn dist3(a: Point3Mm, b: Point3Mm) -> f64 {
    (b.x - a.x).hypot(b.y - a.y).hypot(b.z - a.z)
}

fn unit3(a: Point3Mm, b: Point3Mm) -> ([f64; 3], f64) {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let dz = b.z - a.z;
    let len = dx.hypot(dy).hypot(dz);
    if len < 1e-9 {
        ([0.0, 0.0, 0.0], 0.0)
    } else {
        ([dx / len, dy / len, dz / len], len)
    }
}

fn lerp3(a: Point3Mm, b: Point3Mm, t: f64) -> Point3Mm {
    Point3Mm {
        x: a.x + (b.x - a.x) * t,
        y: a.y + (b.y - a.y) * t,
        z: a.z + (b.z - a.z) * t,
    }
}

fn quad_bezier3(p0: Point3Mm, p1: Point3Mm, p2: Point3Mm, t: f64) -> Point3Mm {
    let u = 1.0 - t;
    Point3Mm {
        x: u * u * p0.x + 2.0 * u * t * p1.x + t * t * p2.x,
        y: u * u * p0.y + 2.0 * u * t * p1.y + t * t * p2.y,
        z: u * u * p0.z + 2.0 * u * t * p1.z + t * t * p2.z,
    }
}

/// Minimum distance required to ramp from `v0` to `v1` under given acceleration and ramp profile.
fn min_ramp_distance(v0: f64, v1: f64, accel: f64, ramp: RampProfile) -> f64 {
    let dv = (v1 - v0).abs();
    if dv < 1e-9 || accel <= 1e-9 {
        return 0.0;
    }
    match ramp {
        RampProfile::Trapezoidal => (v1 * v1 - v0 * v0).abs() / (2.0 * accel),
        RampProfile::SCurve { max_jerk_mm_s3 } => {
            let j = max_jerk_mm_s3.max(1.0);
            let t_ramp = if dv <= (accel * accel) / j {
                2.0 * (dv / j).sqrt()
            } else {
                dv / accel + accel / j
            };
            0.5 * (v0 + v1) * t_ramp
        }
    }
}

/// Maximum reachable speed `v_target >= v_base` over distance `dist` under `accel` and `ramp`.
fn max_reachable_speed(v_base: f64, dist: f64, accel: f64, ramp: RampProfile) -> f64 {
    if dist <= 1e-9 || accel <= 1e-9 {
        return v_base;
    }
    let trap_v = v_base.mul_add(v_base, 2.0 * accel * dist).sqrt();
    match ramp {
        RampProfile::Trapezoidal => trap_v,
        RampProfile::SCurve { .. } => {
            let mut lo = v_base;
            let mut hi = trap_v;
            for _ in 0..22 {
                let mid = 0.5 * (lo + hi);
                if min_ramp_distance(v_base, mid, accel, ramp) <= dist {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            lo
        }
    }
}

/// Effective average velocity and duration of a segment with `(v_in, v_cruise, v_out)`.
fn segment_timing(
    len_mm: f64,
    v_in: f64,
    v_cruise: f64,
    v_out: f64,
    accel: f64,
    ramp: RampProfile,
) -> (f64, f64, bool) {
    if len_mm <= 1e-9 {
        return (0.0, v_in, false);
    }
    let vc = v_cruise
        .max(v_in)
        .max(v_out)
        .max(V2XX_MIN_ENCODABLE_SPEED_MM_S);
    let d_up = min_ramp_distance(v_in, vc, accel, ramp);
    let d_dn = min_ramp_distance(vc, v_out, accel, ramp);
    if d_up + d_dn <= len_mm {
        let t_up = if d_up > 1e-9 {
            2.0 * d_up / (v_in + vc)
        } else {
            0.0
        };
        let t_dn = if d_dn > 1e-9 {
            2.0 * d_dn / (vc + v_out)
        } else {
            0.0
        };
        let d_flat = (len_mm - d_up - d_dn).max(0.0);
        let t_flat = d_flat / vc;
        let dur = (t_up + t_flat + t_dn).max(1e-6);
        let ramp_limited = d_flat < 0.05 * len_mm && (v_in < vc - 0.1 || v_out < vc - 0.1);
        (dur, len_mm / dur, ramp_limited)
    } else {
        // Triangular/S-curve peak below cruise velocity: solve peak v_peak in [max(v_in,v_out)..=vc].
        let mut lo = v_in.max(v_out).min(vc);
        let mut hi = vc;
        for _ in 0..20 {
            let mid = 0.5 * (lo + hi);
            let d_tot = min_ramp_distance(v_in, mid, accel, ramp)
                + min_ramp_distance(mid, v_out, accel, ramp);
            if d_tot <= len_mm {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let v_peak = lo;
        let d1 = min_ramp_distance(v_in, v_peak, accel, ramp).min(len_mm);
        let d2 = (len_mm - d1).max(0.0);
        let t1 = if d1 > 1e-9 {
            2.0 * d1 / (v_in + v_peak).max(1e-6)
        } else {
            0.0
        };
        let t2 = if d2 > 1e-9 {
            2.0 * d2 / (v_peak + v_out).max(1e-6)
        } else {
            0.0
        };
        let dur = (t1 + t2).max(1e-6);
        (dur, len_mm / dur, true)
    }
}

fn axis_velocity_cap(unit: [f64; 3], max_speed: [f64; 3]) -> f64 {
    let mut cap = f64::INFINITY;
    for k in 0..3 {
        let u = unit[k].abs();
        if u > 1e-6 {
            cap = cap.min(max_speed[k] / u);
        }
    }
    cap
}

fn axis_accel_cap(unit: [f64; 3], max_accel: [f64; 3]) -> f64 {
    let mut cap = f64::INFINITY;
    for k in 0..3 {
        let u = unit[k].abs();
        if u > 1e-6 {
            cap = cap.min(max_accel[k] / u);
        }
    }
    cap
}

fn centripetal_speed_cap(radius_mm: f64, normal_xy: Option<[f64; 2]>, max_accel: [f64; 3]) -> f64 {
    let r = radius_mm.max(1e-4);
    let a_norm = match normal_xy {
        Some([nx, ny]) => {
            let mut cap = max_accel[0].min(max_accel[1]);
            if nx.abs() > 1e-6 {
                cap = cap.min(max_accel[0] / nx.abs());
            }
            if ny.abs() > 1e-6 {
                cap = cap.min(max_accel[1] / ny.abs());
            }
            cap
        }
        None => max_accel[0].min(max_accel[1]),
    };
    (a_norm * r).sqrt()
}

/// Expands `LiveDryRunStep` into geometric elements with arc chord discretization and optional corner blending.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    clippy::too_many_lines
)]
fn expand_geometry(
    start_mm: Point3Mm,
    steps: &[LiveDryRunStep],
    override_pct: u16,
    contour: &ContourConfig,
) -> Vec<GeomElem> {
    let mut raw_elems: Vec<GeomElem> = Vec::with_capacity(steps.len());
    let mut cur = start_mm;
    let scale = f64::from(override_pct.clamp(25, 150)) / 100.0;
    let mut pending_hard_stop = true;

    for step in steps {
        match step {
            LiveDryRunStep::Linear {
                event_index,
                source_line,
                target_steps,
                feed_mm_s,
                is_rapid,
            } => {
                let end = steps_to_mm(*target_steps);
                let (unit, len) = unit3(cur, end);
                if len < 1e-5 {
                    continue;
                }
                let prog = if *is_rapid {
                    *feed_mm_s
                } else {
                    (*feed_mm_s * scale).max(V2XX_MIN_ENCODABLE_SPEED_MM_S)
                };
                raw_elems.push(GeomElem {
                    event_index: *event_index,
                    source_line: *source_line,
                    kind: if *is_rapid {
                        PlannedMoveKind::Rapid
                    } else {
                        PlannedMoveKind::Cut
                    },
                    start_mm: cur,
                    end_mm: end,
                    len_mm: len,
                    unit,
                    programmed_feed_mm_s: Some(prog),
                    radius_mm: None,
                    normal_xy: None,
                    hard_stop_before: pending_hard_stop || *is_rapid,
                    hard_stop_after: *is_rapid,
                    pause_duration_s: 0.0,
                });
                pending_hard_stop = *is_rapid;
                cur = end;
            }
            LiveDryRunStep::Arc {
                event_index,
                source_line,
                target_machine_mm,
                center_offset_xy_mm,
                clockwise,
                feed_mm_s,
            } => {
                let cx = cur.x + center_offset_xy_mm.0;
                let cy = cur.y + center_offset_xy_mm.1;
                let radius = center_offset_xy_mm.0.hypot(center_offset_xy_mm.1);
                let prog = (*feed_mm_s * scale).max(V2XX_MIN_ENCODABLE_SPEED_MM_S);

                if radius < 1e-4 {
                    let (unit, len) = unit3(cur, *target_machine_mm);
                    if len >= 1e-5 {
                        raw_elems.push(GeomElem {
                            event_index: *event_index,
                            source_line: *source_line,
                            kind: PlannedMoveKind::Cut,
                            start_mm: cur,
                            end_mm: *target_machine_mm,
                            len_mm: len,
                            unit,
                            programmed_feed_mm_s: Some(prog),
                            radius_mm: None,
                            normal_xy: None,
                            hard_stop_before: pending_hard_stop,
                            hard_stop_after: false,
                            pause_duration_s: 0.0,
                        });
                        pending_hard_stop = false;
                    }
                    cur = *target_machine_mm;
                    continue;
                }

                let a0 = (cur.y - cy).atan2(cur.x - cx);
                let a1 = (target_machine_mm.y - cy).atan2(target_machine_mm.x - cx);
                let is_full_circle = mm_to_steps(cur) == mm_to_steps(*target_machine_mm);
                let sweep = if is_full_circle {
                    TAU
                } else {
                    let mut s = if *clockwise { a0 - a1 } else { a1 - a0 };
                    while s <= 1e-6 {
                        s += TAU;
                    }
                    s
                };

                let chord_tol = contour.arc_chord_tolerance_mm.clamp(0.002, radius * 0.5);
                let cos_half = (1.0 - chord_tol / radius).clamp(-1.0, 1.0);
                let max_dtheta = (2.0 * cos_half.acos()).max(1e-3);
                let segs = ((sweep / max_dtheta).ceil() as usize).clamp(8, 2048);

                let mut prev = cur;
                for i in 1..=segs {
                    let frac = (i as f64) / (segs as f64);
                    let angle_mid = if *clockwise {
                        a0 - sweep * ((i as f64 - 0.5) / (segs as f64))
                    } else {
                        a0 + sweep * ((i as f64 - 0.5) / (segs as f64))
                    };
                    let next = if i == segs {
                        *target_machine_mm
                    } else {
                        let angle = if *clockwise {
                            a0 - sweep * frac
                        } else {
                            a0 + sweep * frac
                        };
                        Point3Mm {
                            x: cx + radius * angle.cos(),
                            y: cy + radius * angle.sin(),
                            z: cur.z + (target_machine_mm.z - cur.z) * frac,
                        }
                    };
                    let (unit, len) = unit3(prev, next);
                    if len < 1e-6 {
                        continue;
                    }
                    let normal = [-angle_mid.cos(), -angle_mid.sin()];
                    raw_elems.push(GeomElem {
                        event_index: *event_index,
                        source_line: *source_line,
                        kind: PlannedMoveKind::Cut,
                        start_mm: prev,
                        end_mm: next,
                        len_mm: len,
                        unit,
                        programmed_feed_mm_s: Some(prog),
                        radius_mm: Some(radius),
                        normal_xy: Some(normal),
                        hard_stop_before: i == 1 && pending_hard_stop,
                        hard_stop_after: false,
                        pause_duration_s: 0.0,
                    });
                    prev = next;
                }
                pending_hard_stop = false;
                cur = *target_machine_mm;
            }
            LiveDryRunStep::Dwell {
                event_index,
                source_line,
                duration_s,
            } => {
                if let Some(last) = raw_elems.last_mut() {
                    last.hard_stop_after = true;
                }
                raw_elems.push(GeomElem {
                    event_index: *event_index,
                    source_line: *source_line,
                    kind: PlannedMoveKind::Pause,
                    start_mm: cur,
                    end_mm: cur,
                    len_mm: 0.0,
                    unit: [0.0, 0.0, 0.0],
                    programmed_feed_mm_s: None,
                    radius_mm: None,
                    normal_xy: None,
                    hard_stop_before: true,
                    hard_stop_after: true,
                    pause_duration_s: duration_s.max(0.0),
                });
                pending_hard_stop = true;
            }
            LiveDryRunStep::OperatorPause {
                event_index,
                source_line,
                ..
            } => {
                if let Some(last) = raw_elems.last_mut() {
                    last.hard_stop_after = true;
                }
                raw_elems.push(GeomElem {
                    event_index: *event_index,
                    source_line: *source_line,
                    kind: PlannedMoveKind::Pause,
                    start_mm: cur,
                    end_mm: cur,
                    len_mm: 0.0,
                    unit: [0.0, 0.0, 0.0],
                    programmed_feed_mm_s: None,
                    radius_mm: None,
                    normal_xy: None,
                    hard_stop_before: true,
                    hard_stop_after: true,
                    pause_duration_s: 0.0,
                });
                pending_hard_stop = true;
            }
            LiveDryRunStep::ReentryMove { target_steps, .. } => {
                if let Some(last) = raw_elems.last_mut() {
                    last.hard_stop_after = true;
                }
                cur = steps_to_mm(*target_steps);
                pending_hard_stop = true;
            }
            LiveDryRunStep::InhibitedOutput { .. }
            | LiveDryRunStep::SpindleSetSpeed { .. }
            | LiveDryRunStep::SpindleStart { .. }
            | LiveDryRunStep::SpindleStop { .. } => {
                if let Some(last) = raw_elems.last_mut() {
                    last.hard_stop_after = true;
                }
                pending_hard_stop = true;
            }
        }
    }

    let ContourMode::Blended { max_deviation_mm } = contour.mode else {
        return raw_elems;
    };

    // Reserve XY quantization margin so total encoded deviation stays <= max_deviation_mm (`R-034`).
    let step_margin = min_resolvable_contour_tolerance_mm();
    let effective_dev = (max_deviation_mm - step_margin).max(0.0);
    if effective_dev < 1e-4 || raw_elems.len() < 2 {
        return raw_elems;
    }

    // Apply C1 quadratic Bezier corner blending ONLY on admissible linear-linear cut junctions
    // (never across pauses, rapids, tool/output boundaries, or already-curved arcs).
    let mut blended: Vec<GeomElem> = Vec::with_capacity(raw_elems.len() + 16);
    let mut i = 0_usize;
    while i < raw_elems.len() {
        let cur_e = raw_elems[i].clone();
        if i + 1 < raw_elems.len()
            && cur_e.kind == PlannedMoveKind::Cut
            && cur_e.radius_mm.is_none()
            && !cur_e.hard_stop_after
        {
            let next_e = &raw_elems[i + 1];
            if next_e.kind == PlannedMoveKind::Cut
                && next_e.radius_mm.is_none()
                && !next_e.hard_stop_before
            {
                let cos_t = (cur_e.unit[0] * next_e.unit[0]
                    + cur_e.unit[1] * next_e.unit[1]
                    + cur_e.unit[2] * next_e.unit[2])
                    .clamp(-1.0, 1.0);
                let theta = cos_t.acos();
                if theta > 0.05 && theta < std::f64::consts::PI - 0.05 {
                    let sin_half = (0.5 * theta).sin().max(1e-4);
                    // Exact peak vertex-to-Bezier distance: d = (L / 2) * sin(theta / 2) <= effective_dev.
                    let trim = (2.0 * effective_dev / sin_half)
                        .min(0.45 * cur_e.len_mm)
                        .min(0.45 * next_e.len_mm);
                    if trim > 0.02 {
                        let p1 = cur_e.end_mm;
                        let q0 = lerp3(cur_e.start_mm, p1, 1.0 - trim / cur_e.len_mm);
                        let q2 = lerp3(p1, next_e.end_mm, trim / next_e.len_mm);
                        // Trim incoming segment.
                        let (u_in, l_in) = unit3(cur_e.start_mm, q0);
                        if l_in >= 1e-5 {
                            blended.push(GeomElem {
                                end_mm: q0,
                                len_mm: l_in,
                                unit: u_in,
                                ..cur_e.clone()
                            });
                        }
                        // Insert 6 smooth C1 Bezier fillet chords with exact minimum curvature radius.
                        let cos_half = (0.5 * theta).cos().max(1e-3);
                        let fillet_radius = (trim * cos_half * cos_half) / (2.0 * sin_half);
                        let fillet_feed =
                            match (cur_e.programmed_feed_mm_s, next_e.programmed_feed_mm_s) {
                                (Some(a), Some(b)) => Some(a.min(b)),
                                (a, b) => a.or(b),
                            };
                        let fillet_segs = 6_usize;
                        let mut prev_pt = q0;
                        let norm_vec = [
                            next_e.unit[0] - cur_e.unit[0],
                            next_e.unit[1] - cur_e.unit[1],
                        ];
                        let n_mag = norm_vec[0].hypot(norm_vec[1]);
                        let normal_xy = if n_mag > 1e-6 {
                            Some([norm_vec[0] / n_mag, norm_vec[1] / n_mag])
                        } else {
                            None
                        };
                        for k in 1..=fillet_segs {
                            let pt = quad_bezier3(q0, p1, q2, (k as f64) / (fillet_segs as f64));
                            let (uf, lf) = unit3(prev_pt, pt);
                            if lf >= 1e-6 {
                                blended.push(GeomElem {
                                    event_index: next_e.event_index,
                                    source_line: next_e.source_line,
                                    kind: PlannedMoveKind::Cut,
                                    start_mm: prev_pt,
                                    end_mm: pt,
                                    len_mm: lf,
                                    unit: uf,
                                    programmed_feed_mm_s: fillet_feed,
                                    radius_mm: Some(fillet_radius.max(0.05)),
                                    normal_xy,
                                    hard_stop_before: false,
                                    hard_stop_after: false,
                                    pause_duration_s: 0.0,
                                });
                            }
                            prev_pt = pt;
                        }
                        // Trim outgoing segment in place for the next iteration.
                        let (u_out, l_out) = unit3(q2, next_e.end_mm);
                        raw_elems[i + 1].start_mm = q2;
                        raw_elems[i + 1].len_mm = l_out;
                        raw_elems[i + 1].unit = u_out;
                        i += 1;
                        continue;
                    }
                }
            }
        }
        if cur_e.kind == PlannedMoveKind::Pause || cur_e.len_mm >= 1e-5 {
            blended.push(cur_e);
        }
        i += 1;
    }

    blended
}

/// Plans speeds, per-axis kinematics, and explicit slowdown causes for `steps` (`R-033`, `R-034`, `R-035`).
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn plan_motion_steps(
    start_mm: Point3Mm,
    steps: &[LiveDryRunStep],
    override_pct: u16,
    dynamics: &AxisDynamics,
    contour: &ContourConfig,
) -> PlannedMotion {
    let elems = expand_geometry(start_mm, steps, override_pct, contour);

    // Compute bounds for pre-execution contour validation.
    let bounds = if elems.is_empty() {
        None
    } else {
        let mut bmin = start_mm;
        let mut bmax = start_mm;
        for e in &elems {
            for p in [e.start_mm, e.end_mm] {
                bmin.x = bmin.x.min(p.x);
                bmin.y = bmin.y.min(p.y);
                bmin.z = bmin.z.min(p.z);
                bmax.x = bmax.x.max(p.x);
                bmax.y = bmax.y.max(p.y);
                bmax.z = bmax.z.max(p.z);
            }
        }
        Some((bmin, bmax))
    };
    let warnings = validate_contour_config(contour, bounds);

    if elems.is_empty() {
        return PlannedMotion {
            segments: Vec::new(),
            total_duration_s: 0.0,
            min_junction_feed_mm_min: None,
            max_axis_speed_mm_s: [0.0; 3],
            max_axis_accel_mm_s2: [0.0; 3],
            warnings,
        };
    }

    let n = elems.len();
    let mut v_cap = vec![V2XX_MIN_ENCODABLE_SPEED_MM_S; n];
    let mut a_cap = vec![dynamics.max_accel_mm_s2[0].min(dynamics.max_accel_mm_s2[1]); n];
    let mut base_cause = vec![SlowdownCause::None; n];

    for i in 0..n {
        let e = &elems[i];
        if e.kind == PlannedMoveKind::Pause {
            v_cap[i] = 0.0;
            a_cap[i] = 0.0;
            base_cause[i] = SlowdownCause::ProgrammedStop;
            continue;
        }
        let Some(prog) = e.programmed_feed_mm_s else {
            v_cap[i] = V2XX_MIN_ENCODABLE_SPEED_MM_S;
            base_cause[i] = SlowdownCause::Undetermined;
            continue;
        };
        let v_ax = axis_velocity_cap(e.unit, dynamics.max_speed_mm_s);
        let a_ax = axis_accel_cap(e.unit, dynamics.max_accel_mm_s2);
        a_cap[i] = a_ax;

        let v_curv = e.radius_mm.map_or(f64::INFINITY, |r| {
            centripetal_speed_cap(r, e.normal_xy, dynamics.max_accel_mm_s2)
        });

        let mut v = prog.max(V2XX_MIN_ENCODABLE_SPEED_MM_S);
        let mut cause = SlowdownCause::None;
        if v_ax < v - 1e-3 {
            v = v_ax;
            cause = SlowdownCause::AxisCeiling;
        }
        if v_curv < v - 1e-3 {
            v = v_curv;
            cause = SlowdownCause::Junction;
        }
        v_cap[i] = v.max(V2XX_MIN_ENCODABLE_SPEED_MM_S);
        base_cause[i] = cause;
    }

    // Junction velocity computation across the ENTIRE continuous chain (zero 180-segment batch artifact!).
    let mut v_junc = vec![0.0_f64; n + 1];
    let mut junc_cause = vec![SlowdownCause::None; n + 1];
    v_junc[0] = MANUAL_START_SPEED_MM_S.min(v_cap[0]);
    v_junc[n] = MANUAL_START_SPEED_MM_S.min(v_cap[n - 1]);
    junc_cause[0] = SlowdownCause::Ramp;
    junc_cause[n] = SlowdownCause::ProgrammedStop;

    let mut min_cut_junction_mm_s: Option<f64> = None;

    for i in 1..n {
        let prev = &elems[i - 1];
        let next = &elems[i];
        if prev.kind != PlannedMoveKind::Cut
            || next.kind != PlannedMoveKind::Cut
            || prev.hard_stop_after
            || next.hard_stop_before
        {
            v_junc[i] = MANUAL_START_SPEED_MM_S.min(v_cap[i - 1].min(v_cap[i]));
            junc_cause[i] = SlowdownCause::ProgrammedStop;
            continue;
        }

        let v_pair = v_cap[i - 1].min(v_cap[i]);
        let cos_t = (prev.unit[0] * next.unit[0]
            + prev.unit[1] * next.unit[1]
            + prev.unit[2] * next.unit[2])
            .clamp(-1.0, 1.0);
        let v_min_corner = MANUAL_START_SPEED_MM_S.min(v_pair);

        if matches!(contour.mode, ContourMode::ExactStop) && cos_t < 0.999 {
            v_junc[i] = v_min_corner;
            junc_cause[i] = SlowdownCause::Junction;
        } else if cos_t >= 0.996 {
            // Collinear segments or tangent line-arc junction: preserve full continuous speed!
            v_junc[i] = v_pair;
            junc_cause[i] = if v_pair < prev.programmed_feed_mm_s.unwrap_or(v_pair) - 1e-3 {
                base_cause[i - 1].max_priority(base_cause[i])
            } else {
                SlowdownCause::None
            };
        } else if cos_t <= 0.15 {
            v_junc[i] = v_min_corner;
            junc_cause[i] = SlowdownCause::Junction;
        } else {
            // Junction deviation bound using per-axis acceleration limits.
            let sin_half = ((1.0 - cos_t) * 0.5).max(0.0).sqrt();
            let a_junc = a_cap[i - 1].min(a_cap[i]);
            let jd_mm = match contour.mode {
                ContourMode::Blended { max_deviation_mm } => max_deviation_mm.max(0.02),
                ContourMode::Legacy | ContourMode::ExactStop => 0.05,
            };
            let v_jd = if sin_half > 1e-5 {
                let r_eff = jd_mm * (1.0 - sin_half) / sin_half;
                (a_junc * r_eff.max(0.05)).sqrt()
            } else {
                v_pair
            };
            let v_smooth = (v_pair * cos_t * cos_t).max(v_min_corner);
            let chosen = v_pair.min(v_jd.max(v_smooth)).max(v_min_corner);
            v_junc[i] = chosen;
            if chosen < v_pair - 1e-3 {
                junc_cause[i] = SlowdownCause::Junction;
            }
        }
    }

    // Backward look-ahead pass (braking for upcoming slowdowns & stops).
    for i in (0..n).rev() {
        if elems[i].kind == PlannedMoveKind::Pause {
            v_junc[i] = 0.0;
            continue;
        }
        let max_entry = max_reachable_speed(
            v_junc[i + 1],
            elems[i].len_mm,
            a_cap[i],
            dynamics.ramp_profile,
        );
        if max_entry < v_junc[i] - 1e-4 {
            v_junc[i] = max_entry.min(v_cap[i]);
            if junc_cause[i] == SlowdownCause::None {
                junc_cause[i] = SlowdownCause::Ramp;
            }
        } else {
            v_junc[i] = v_junc[i].min(v_cap[i]);
        }
    }

    // Forward look-ahead pass (acceleration from previous junctions).
    for i in 0..n {
        if elems[i].kind == PlannedMoveKind::Pause {
            v_junc[i + 1] = 0.0;
            continue;
        }
        let max_exit =
            max_reachable_speed(v_junc[i], elems[i].len_mm, a_cap[i], dynamics.ramp_profile);
        if max_exit < v_junc[i + 1] - 1e-4 {
            v_junc[i + 1] = max_exit.min(v_cap[i]);
            if junc_cause[i + 1] == SlowdownCause::None {
                junc_cause[i + 1] = SlowdownCause::Ramp;
            }
        } else {
            v_junc[i + 1] = v_junc[i + 1].min(v_cap[i]);
        }
    }

    let mut segments = Vec::with_capacity(n);
    let mut total_duration_s = 0.0_f64;
    let mut max_axis_speed = [0.0_f64; 3];
    let mut max_axis_accel = [0.0_f64; 3];

    for i in 0..n {
        let e = &elems[i];
        if e.kind == PlannedMoveKind::Pause {
            total_duration_s += e.pause_duration_s;
            segments.push(PlannedSegment {
                event_index: e.event_index,
                source_line: e.source_line,
                kind: PlannedMoveKind::Pause,
                start_mm: e.start_mm,
                end_mm: e.end_mm,
                length_mm: 0.0,
                programmed_feed_mm_min: None,
                entry_feed_mm_min: 0.0,
                cruise_feed_mm_min: 0.0,
                exit_feed_mm_min: 0.0,
                local_planned_feed_mm_min: None,
                slowdown_cause: SlowdownCause::ProgrammedStop,
                duration_s: e.pause_duration_s,
                axis_speed_mm_s: [0.0; 3],
                axis_accel_mm_s2: [0.0; 3],
            });
            continue;
        }

        if i > 0
            && elems[i - 1].kind == PlannedMoveKind::Cut
            && e.kind == PlannedMoveKind::Cut
            && !elems[i - 1].hard_stop_after
            && !e.hard_stop_before
        {
            min_cut_junction_mm_s = Some(match min_cut_junction_mm_s {
                Some(prev_min) => prev_min.min(v_junc[i]),
                None => v_junc[i],
            });
        }

        let (dur, avg_v, ramp_limited) = segment_timing(
            e.len_mm,
            v_junc[i],
            v_cap[i],
            v_junc[i + 1],
            a_cap[i],
            dynamics.ramp_profile,
        );
        total_duration_s += dur;

        let peak_v = v_cap[i].min(
            max_reachable_speed(v_junc[i], e.len_mm, a_cap[i], dynamics.ramp_profile).min(
                max_reachable_speed(v_junc[i + 1], e.len_mm, a_cap[i], dynamics.ramp_profile),
            ),
        );
        let mut ax_spd = [0.0; 3];
        let mut ax_acc = [0.0; 3];
        for k in 0..3 {
            ax_spd[k] = peak_v * e.unit[k].abs();
            let tang_a = a_cap[i] * e.unit[k].abs();
            let norm_a = if k < 2 {
                e.radius_mm.map_or(0.0, |r| {
                    let nk = e.normal_xy.map_or(1.0, |nxy| nxy[k].abs());
                    (peak_v * peak_v / r.max(1e-4)) * nk
                })
            } else {
                0.0
            };
            ax_acc[k] = tang_a.max(norm_a).min(dynamics.max_accel_mm_s2[k]);
            max_axis_speed[k] = max_axis_speed[k].max(ax_spd[k]);
            max_axis_accel[k] = max_axis_accel[k].max(ax_acc[k]);
        }

        let prog_mm_min = e.programmed_feed_mm_s.map(|v| v * 60.0);
        let cause = if e.kind == PlannedMoveKind::Rapid {
            SlowdownCause::None
        } else if let Some(prog_s) = e.programmed_feed_mm_s {
            if avg_v >= prog_s * 0.97 {
                SlowdownCause::None
            } else if base_cause[i] != SlowdownCause::None {
                base_cause[i]
            } else if e.hard_stop_after || junc_cause[i + 1] == SlowdownCause::ProgrammedStop {
                SlowdownCause::ProgrammedStop
            } else if junc_cause[i] == SlowdownCause::Junction
                || junc_cause[i + 1] == SlowdownCause::Junction
            {
                SlowdownCause::Junction
            } else if ramp_limited {
                SlowdownCause::Ramp
            } else {
                SlowdownCause::Undetermined
            }
        } else {
            SlowdownCause::Undetermined
        };

        segments.push(PlannedSegment {
            event_index: e.event_index,
            source_line: e.source_line,
            kind: e.kind,
            start_mm: e.start_mm,
            end_mm: e.end_mm,
            length_mm: e.len_mm,
            programmed_feed_mm_min: prog_mm_min,
            entry_feed_mm_min: v_junc[i] * 60.0,
            cruise_feed_mm_min: v_cap[i] * 60.0,
            exit_feed_mm_min: v_junc[i + 1] * 60.0,
            local_planned_feed_mm_min: Some(avg_v * 60.0),
            slowdown_cause: cause,
            duration_s: dur,
            axis_speed_mm_s: ax_spd,
            axis_accel_mm_s2: ax_acc,
        });
    }

    PlannedMotion {
        segments,
        total_duration_s,
        min_junction_feed_mm_min: min_cut_junction_mm_s.map(|v| v * 60.0),
        max_axis_speed_mm_s: max_axis_speed,
        max_axis_accel_mm_s2: max_axis_accel,
        warnings,
    }
}

impl SlowdownCause {
    const fn priority(self) -> u8 {
        match self {
            Self::None => 0,
            Self::Undetermined => 1,
            Self::ChainingLimit => 2,
            Self::Ramp => 3,
            Self::Junction => 4,
            Self::AxisCeiling => 5,
            Self::ProgrammedStop => 6,
        }
    }

    const fn max_priority(self, other: Self) -> Self {
        if self.priority() >= other.priority() {
            self
        } else {
            other
        }
    }
}

/// Builds the feed inspector from the ramps selected by the worker. Keeps motion barriers
/// and legacy chord geometry, without generating a byte or allocating per motor step.
#[allow(clippy::too_many_lines)]
pub fn plan_dry_run_preview(
    steps: &[LiveDryRunStep],
    override_pct: u16,
    dynamics: &AxisDynamics,
    contour: &ContourConfig,
) -> (Vec<PlannedSegment>, Option<f64>) {
    let legacy = uses_historical_encoder(dynamics, contour);
    let mut segments = Vec::new();
    let mut minimum: Option<f64> = None;
    let mut pos = [0; 3];
    let mut rest = steps;
    while let Some(step) = rest.first() {
        let run_len = if legacy { 0 } else { cutting_run_len(rest) };
        if run_len > 0 {
            let plan = plan_motion_steps(
                steps_to_mm(pos),
                &rest[..run_len],
                override_pct,
                dynamics,
                contour,
            );
            if let Some(value) = plan.min_junction_feed_mm_min {
                minimum = Some(minimum.map_or(value, |m| m.min(value)));
            }
            if let Some(last) = plan.segments.last() {
                pos = mm_to_steps(last.end_mm);
            }
            segments.extend(plan.segments);
            rest = &rest[run_len..];
            continue;
        }
        match *step {
            LiveDryRunStep::Linear {
                is_rapid: false, ..
            } => {
                let used = preview_historical_chain(
                    &mut pos,
                    rest,
                    override_pct,
                    dynamics,
                    &mut segments,
                    &mut minimum,
                );
                rest = &rest[used..];
                continue;
            }
            LiveDryRunStep::Arc {
                event_index,
                source_line,
                target_machine_mm,
                center_offset_xy_mm,
                clockwise,
                feed_mm_s,
            } => {
                let speed =
                    effective_live_feed_mm_s(feed_mm_s, override_pct, dynamics.max_speed_mm_s[0]);
                for ramp in arc_ramps(
                    pos,
                    target_machine_mm,
                    center_offset_xy_mm,
                    clockwise,
                    speed,
                    None,
                    None,
                ) {
                    segments.push(preview_ramp(
                        &mut pos,
                        ramp,
                        PlannedMoveKind::Cut,
                        event_index,
                        source_line,
                        feed_mm_s,
                    ));
                }
            }
            LiveDryRunStep::Linear {
                event_index,
                source_line,
                target_steps,
                feed_mm_s,
                is_rapid: true,
            } => {
                let delta = std::array::from_fn(|i| target_steps[i] - pos[i]);
                if delta != [0; 3] {
                    let ramp = crate::live_manual::linear_ramp(delta, feed_mm_s);
                    segments.push(preview_ramp(
                        &mut pos,
                        ramp,
                        PlannedMoveKind::Rapid,
                        event_index,
                        source_line,
                        feed_mm_s,
                    ));
                }
            }
            LiveDryRunStep::OperatorPause { .. } | LiveDryRunStep::Dwell { .. } => {
                segments.extend(
                    plan_motion_steps(
                        steps_to_mm(pos),
                        &rest[..1],
                        override_pct,
                        dynamics,
                        contour,
                    )
                    .segments,
                );
            }
            LiveDryRunStep::ReentryMove { target_steps, .. } => {
                pos = target_steps;
            }
            LiveDryRunStep::InhibitedOutput { .. }
            | LiveDryRunStep::SpindleSetSpeed { .. }
            | LiveDryRunStep::SpindleStart { .. }
            | LiveDryRunStep::SpindleStop { .. } => {}
        }
        rest = &rest[1..];
    }
    (segments, minimum)
}

fn preview_historical_chain(
    pos: &mut [i32; 3],
    rest: &[LiveDryRunStep],
    override_pct: u16,
    dynamics: &AxisDynamics,
    segments: &mut Vec<PlannedSegment>,
    minimum: &mut Option<f64>,
) -> usize {
    let chain = historical_chain(
        *pos,
        rest,
        override_pct,
        dynamics.max_speed_mm_s[0],
        dynamics.max_speed_mm_s[2],
    );
    let ramps = polyline_ramps(*pos, &chain);
    let mut ramps = ramps.into_iter().peekable();
    for step in &rest[..chain.len()] {
        let LiveDryRunStep::Linear {
            event_index,
            source_line,
            feed_mm_s,
            ..
        } = *step
        else {
            unreachable!()
        };
        if let Some((_, ramp)) = ramps.next_if(|(event, _)| *event == event_index) {
            if ramps.peek().is_some() {
                let value = ramp.exit * 60.0;
                *minimum = Some(minimum.map_or(value, |m| m.min(value)));
            }
            segments.push(preview_ramp(
                pos,
                ramp,
                PlannedMoveKind::Cut,
                event_index,
                source_line,
                feed_mm_s,
            ));
        }
    }
    chain.len()
}

fn preview_ramp(
    pos: &mut [i32; 3],
    ramp: MotionRamp,
    kind: PlannedMoveKind,
    event_index: usize,
    source_line: usize,
    programmed: f64,
) -> PlannedSegment {
    let start_mm = steps_to_mm(*pos);
    *pos = std::array::from_fn(|i| pos[i] + ramp.delta[i]);
    let end_mm = steps_to_mm(*pos);
    let (unit, length_mm) = unit3(start_mm, end_mm);
    let (duration_s, avg, _) = segment_timing(
        length_mm,
        ramp.entry,
        ramp.cruise,
        ramp.exit,
        ramp.accel,
        RampProfile::Trapezoidal,
    );
    PlannedSegment {
        event_index,
        source_line,
        kind,
        start_mm,
        end_mm,
        length_mm,
        programmed_feed_mm_min: Some(programmed * 60.0),
        entry_feed_mm_min: ramp.entry * 60.0,
        cruise_feed_mm_min: ramp.cruise * 60.0,
        exit_feed_mm_min: ramp.exit * 60.0,
        local_planned_feed_mm_min: Some(avg * 60.0),
        duration_s,
        slowdown_cause: if avg < ramp.cruise * 0.97 {
            SlowdownCause::Ramp
        } else {
            SlowdownCause::None
        },
        axis_speed_mm_s: unit.map(|u| u.abs() * ramp.cruise),
        axis_accel_mm_s2: unit.map(|u| u.abs() * ramp.accel),
    }
}

/// Encodes a `PlannedMotion` into gap-free `192 B` V2xx motion blocks (`R-034`, `R-035`).
///
/// In `ContourMode::Legacy` with default trapezoidal dynamics, delegates to the legacy encoder
/// so existing projects reproduce the exact reference trajectory.
#[allow(clippy::too_many_lines)]
pub fn encode_planned_motion_to_blocks(
    start_steps: [i32; 3],
    steps: &[LiveDryRunStep],
    override_pct: u16,
    dynamics: &AxisDynamics,
    contour: &ContourConfig,
) -> Result<(PlannedMotion, Vec<Vec<u8>>), ProtocolError> {
    let start_mm = steps_to_mm(start_steps);
    let plan = plan_motion_steps(start_mm, steps, override_pct, dynamics, contour);

    if uses_historical_encoder(dynamics, contour) {
        let chunks = encode_dry_run_steps_offline(
            start_steps,
            steps,
            override_pct,
            dynamics.max_speed_mm_s[0].min(dynamics.max_speed_mm_s[1]),
            dynamics.max_speed_mm_s[2],
        )?;
        let blocks = chunks.into_iter().flat_map(|c| c.blocks).collect();
        return Ok((plan, blocks));
    }

    let encoded = encode_cut_segments(start_steps, &plan.segments, dynamics, false)?;
    Ok((plan, encoded.blocks))
}

// Match the historical configuration exactly. A changed acceleration opts into the planner.
#[allow(clippy::float_cmp)]
pub(crate) fn uses_historical_encoder(dynamics: &AxisDynamics, contour: &ContourConfig) -> bool {
    matches!(contour.mode, ContourMode::Legacy)
        && contour.arc_chord_tolerance_mm == ContourConfig::default().arc_chord_tolerance_mm
        && dynamics.ramp_profile == RampProfile::Trapezoidal
        && dynamics.max_accel_mm_s2 == AxisDynamics::default().max_accel_mm_s2
        && (dynamics.max_speed_mm_s[0] - dynamics.max_speed_mm_s[1]).abs() < f64::EPSILON
}

/// Raw byte offsets locate the next unfinished chord even on a self-intersecting contour.
pub(crate) struct EncodedCut {
    pub blocks: Vec<Vec<u8>>,
    pub segment_ends: Vec<usize>,
}

impl EncodedCut {
    pub fn next_segment(&self, consumed: usize) -> usize {
        self.segment_ends.partition_point(|end| *end <= consumed)
    }

    pub fn block_events(&self, segments: &[PlannedSegment]) -> Vec<usize> {
        (1..=self.blocks.len())
            .map(|block| {
                let i = self.next_segment(block * (V2XX_CUT_BLOCK_LEN - 1) - 1);
                segments[i.min(segments.len() - 1)].event_index
            })
            .collect()
    }
}

pub(crate) fn encode_cut_segments(
    start_steps: [i32; 3],
    segments: &[PlannedSegment],
    dynamics: &AxisDynamics,
    from_hold: bool,
) -> Result<EncodedCut, ProtocolError> {
    let mut segment_ends = Vec::with_capacity(segments.len());
    let mut reachable_speed = if from_hold {
        V2XX_MIN_ENCODABLE_SPEED_MM_S
    } else {
        f64::INFINITY
    };
    let mut raw_stream = Vec::with_capacity(segments.len() * 64 + 128);
    raw_stream.extend_from_slice(&[0x74, 0x00]);
    let mut cur_steps = start_steps;
    let mut has_header = false;
    let mut last_dir = 0_u8;
    let mut last_reload = 0_u16;
    let mut emitted_any = false;

    for seg in segments {
        if seg.kind == PlannedMoveKind::Pause {
            segment_ends.push(raw_stream.len());
            continue;
        }
        let target_steps = mm_to_steps(seg.end_mm);
        let delta = [
            target_steps[0] - cur_steps[0],
            target_steps[1] - cur_steps[1],
            target_steps[2] - cur_steps[2],
        ];
        if delta == [0, 0, 0] {
            segment_ends.push(raw_stream.len());
            continue;
        }
        let (unit, length) = unit3(steps_to_mm(cur_steps), steps_to_mm(target_steps));
        let a_seg = axis_accel_cap(unit, dynamics.max_accel_mm_s2);
        let v_in = (seg.entry_feed_mm_min / 60.0).max(V2XX_MIN_ENCODABLE_SPEED_MM_S);
        let v_cr = (seg.cruise_feed_mm_min / 60.0).max(V2XX_MIN_ENCODABLE_SPEED_MM_S);
        let v_out = (seg.exit_feed_mm_min / 60.0).max(V2XX_MIN_ENCODABLE_SPEED_MM_S);

        // Enforce profile ceiling after override for safety (`AUD-108`).
        let cap_mm_s = axis_velocity_cap(unit, dynamics.max_speed_mm_s);
        let eff_cr = effective_live_feed_mm_s(v_cr, 100, cap_mm_s);

        let entry = v_in.min(eff_cr).min(reachable_speed);
        let exit = if from_hold {
            v_out
                .min(eff_cr)
                .min(entry.mul_add(entry, 2.0 * a_seg * length).sqrt())
        } else {
            v_out.min(eff_cr)
        };
        push_interpolated_segment_steps(
            &mut raw_stream,
            delta,
            entry,
            eff_cr,
            exit,
            a_seg,
            &mut has_header,
            &mut last_dir,
            &mut last_reload,
        );
        segment_ends.push(raw_stream.len());
        if from_hold {
            reachable_speed = exit;
        }
        cur_steps = target_steps;
        emitted_any = true;
    }

    if !emitted_any {
        return Ok(EncodedCut {
            blocks: Vec::new(),
            segment_ends,
        });
    }

    raw_stream.push(0x78);
    let blocks = pack_stream_192(&raw_stream)?;

    // Pre-USB verification of checksums and exact net step displacement.
    let mut concat = Vec::with_capacity(blocks.len() * (V2XX_CUT_BLOCK_LEN - 1));
    for block in &blocks {
        concat.extend_from_slice(verify_motion_block(block)?);
    }
    let decoded = decode_step_stream(&concat)?;
    let expected = [
        cur_steps[0] - start_steps[0],
        cur_steps[1] - start_steps[1],
        cur_steps[2] - start_steps[2],
    ];
    if !decoded.ended_cleanly || decoded.delta_steps != expected {
        return Err(ProtocolError::ConstrainedMotionBoundViolation(format!(
            "vérification plan V2xx pré-USB échouée : attendu {expected:?}, décodé {:?}",
            decoded.delta_steps
        )));
    }

    Ok(EncodedCut {
        blocks,
        segment_ends,
    })
}

/// Reference geometric primitive used to measure exact contour deviation (including between samples, `R-034`).
#[derive(Debug, Clone, Copy)]
pub enum ReferencePrimitive {
    Segment {
        start: Point3Mm,
        end: Point3Mm,
    },
    Arc {
        center_xy: (f64, f64),
        radius_mm: f64,
        start_angle: f64,
        sweep_rad: f64,
        clockwise: bool,
        z_start: f64,
        z_end: f64,
    },
}

/// Extracts exact analytic reference primitives from `LiveDryRunStep` (`R-034`).
#[must_use]
pub fn reference_primitives_from_steps(
    start_mm: Point3Mm,
    steps: &[LiveDryRunStep],
) -> Vec<ReferencePrimitive> {
    let mut prims = Vec::new();
    let mut cur = start_mm;
    for step in steps {
        match step {
            LiveDryRunStep::Linear {
                target_steps,
                is_rapid: false,
                ..
            } => {
                let end = steps_to_mm(*target_steps);
                if dist3(cur, end) >= 1e-5 {
                    prims.push(ReferencePrimitive::Segment { start: cur, end });
                }
                cur = end;
            }
            LiveDryRunStep::Linear {
                target_steps,
                is_rapid: true,
                ..
            }
            | LiveDryRunStep::ReentryMove { target_steps, .. } => {
                cur = steps_to_mm(*target_steps);
            }
            LiveDryRunStep::Arc {
                target_machine_mm,
                center_offset_xy_mm,
                clockwise,
                ..
            } => {
                let cx = cur.x + center_offset_xy_mm.0;
                let cy = cur.y + center_offset_xy_mm.1;
                let r = center_offset_xy_mm.0.hypot(center_offset_xy_mm.1);
                if r >= 1e-4 {
                    let a0 = (cur.y - cy).atan2(cur.x - cx);
                    let a1 = (target_machine_mm.y - cy).atan2(target_machine_mm.x - cx);
                    let sweep = if mm_to_steps(cur) == mm_to_steps(*target_machine_mm) {
                        TAU
                    } else {
                        let mut s = if *clockwise { a0 - a1 } else { a1 - a0 };
                        while s <= 1e-6 {
                            s += TAU;
                        }
                        s
                    };
                    prims.push(ReferencePrimitive::Arc {
                        center_xy: (cx, cy),
                        radius_mm: r,
                        start_angle: a0,
                        sweep_rad: sweep,
                        clockwise: *clockwise,
                        z_start: cur.z,
                        z_end: target_machine_mm.z,
                    });
                } else if dist3(cur, *target_machine_mm) >= 1e-5 {
                    prims.push(ReferencePrimitive::Segment {
                        start: cur,
                        end: *target_machine_mm,
                    });
                }
                cur = *target_machine_mm;
            }
            LiveDryRunStep::Dwell { .. }
            | LiveDryRunStep::OperatorPause { .. }
            | LiveDryRunStep::InhibitedOutput { .. }
            | LiveDryRunStep::SpindleSetSpeed { .. }
            | LiveDryRunStep::SpindleStart { .. }
            | LiveDryRunStep::SpindleStop { .. } => {}
        }
    }
    prims
}

fn point_to_segment_dist(point: Point3Mm, seg_start: Point3Mm, seg_end: Point3Mm) -> f64 {
    let dir_x = seg_end.x - seg_start.x;
    let dir_y = seg_end.y - seg_start.y;
    let dir_z = seg_end.z - seg_start.z;
    let len2 = dir_x * dir_x + dir_y * dir_y + dir_z * dir_z;
    if len2 < 1e-12 {
        return dist3(point, seg_start);
    }
    let proj = (((point.x - seg_start.x) * dir_x
        + (point.y - seg_start.y) * dir_y
        + (point.z - seg_start.z) * dir_z)
        / len2)
        .clamp(0.0, 1.0);
    let closest = Point3Mm {
        x: seg_start.x + proj * dir_x,
        y: seg_start.y + proj * dir_y,
        z: seg_start.z + proj * dir_z,
    };
    dist3(point, closest)
}

fn point_to_arc_dist(p: Point3Mm, prim: ReferencePrimitive) -> f64 {
    let ReferencePrimitive::Arc {
        center_xy: (cx, cy),
        radius_mm,
        start_angle,
        sweep_rad,
        clockwise,
        z_start,
        z_end,
    } = prim
    else {
        return f64::INFINITY;
    };
    let ang = (p.y - cy).atan2(p.x - cx);
    let mut delta = if clockwise {
        start_angle - ang
    } else {
        ang - start_angle
    };
    while delta < 0.0 {
        delta += TAU;
    }
    while delta >= TAU {
        delta -= TAU;
    }
    if delta <= sweep_rad + 1e-6 || (TAU - delta) <= 1e-6 {
        let frac = (delta / sweep_rad).clamp(0.0, 1.0);
        let q = Point3Mm {
            x: cx + radius_mm * ang.cos(),
            y: cy + radius_mm * ang.sin(),
            z: z_start + (z_end - z_start) * frac,
        };
        dist3(p, q)
    } else {
        let p0 = Point3Mm {
            x: cx + radius_mm * start_angle.cos(),
            y: cy + radius_mm * start_angle.sin(),
            z: z_start,
        };
        let end_angle = if clockwise {
            start_angle - sweep_rad
        } else {
            start_angle + sweep_rad
        };
        let p1 = Point3Mm {
            x: cx + radius_mm * end_angle.cos(),
            y: cy + radius_mm * end_angle.sin(),
            z: z_end,
        };
        dist3(p, p0).min(dist3(p, p1))
    }
}

fn point_to_reference_dist(p: Point3Mm, prims: &[ReferencePrimitive]) -> f64 {
    prims
        .iter()
        .map(|&pr| match pr {
            ReferencePrimitive::Segment { start, end } => point_to_segment_dist(p, start, end),
            ReferencePrimitive::Arc { .. } => point_to_arc_dist(p, pr),
        })
        .fold(f64::INFINITY, f64::min)
}

/// Measures the maximum total geometric deviation (`mm`) between a decoded V2xx step trajectory
/// (including midpoints between samples) and the analytic OpenSBP reference geometry (`R-034`).
#[must_use]
pub fn measure_max_contour_deviation_mm(
    decoded: &DecodedTrajectory,
    reference: &[ReferencePrimitive],
) -> f64 {
    if reference.is_empty() || decoded.samples.is_empty() {
        return 0.0;
    }
    let mut max_dev = 0.0_f64;
    for w in decoded.samples.windows(2) {
        let p0 = w[0].position_mm;
        let p1 = w[1].position_mm;
        let mid = lerp3(p0, p1, 0.5);
        max_dev = max_dev
            .max(point_to_reference_dist(p0, reference))
            .max(point_to_reference_dist(mid, reference))
            .max(point_to_reference_dist(p1, reference));
    }
    max_dev
}

/// Comparative benchmark report for a candidate motion plan (`R-035`).
#[derive(Debug, Clone, PartialEq)]
pub struct PlanComparisonEntry {
    pub label: String,
    pub min_junction_feed_mm_min: Option<f64>,
    pub planned_duration_s: f64,
    pub max_contour_deviation_mm: f64,
    pub max_axis_speed_mm_s: [f64; 3],
    pub max_axis_accel_mm_s2: [f64; 3],
    pub decoded_step_events: u32,
}

/// Compares multiple candidate `(label, AxisDynamics, ContourConfig)` plans on the exact same
/// OpenSBP geometry and returns their junction speed, duration, contour deviation, and axis peaks (`R-035`).
pub fn compare_motion_plans(
    start_steps: [i32; 3],
    steps: &[LiveDryRunStep],
    override_pct: u16,
    candidates: &[(&str, AxisDynamics, ContourConfig)],
) -> Result<Vec<PlanComparisonEntry>, ProtocolError> {
    let start_mm = steps_to_mm(start_steps);
    let reference = reference_primitives_from_steps(start_mm, steps);
    let mut report = Vec::with_capacity(candidates.len());

    for &(label, dynamics, contour) in candidates {
        let (plan, blocks) =
            encode_planned_motion_to_blocks(start_steps, steps, override_pct, &dynamics, &contour)?;
        let decoded = reconstruct_trajectory_from_blocks(start_steps, &blocks)?;
        let max_dev = measure_max_contour_deviation_mm(&decoded, &reference);
        report.push(PlanComparisonEntry {
            label: label.to_owned(),
            min_junction_feed_mm_min: plan.min_junction_feed_mm_min,
            planned_duration_s: plan.total_duration_s,
            max_contour_deviation_mm: max_dev,
            max_axis_speed_mm_s: plan.max_axis_speed_mm_s,
            max_axis_accel_mm_s2: plan.max_axis_accel_mm_s2,
            decoded_step_events: decoded.total_step_events,
        });
    }

    Ok(report)
}
