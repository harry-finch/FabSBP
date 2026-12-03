//! Deterministic plan-based job duration, progress, runtime ETA, and timeline model (`M7` / `R-008`).
//!
//! Progress is always derived from the compiled `ExecutionPlan` (motion geometry, speeds, arcs,
//! dwells), never from `.sbp` source-line counts. Timing estimates are strictly informational and
//! never alter machine motion semantics.

use crate::plan::{ExecutionEventKind, ExecutionPlan, SpindleIntent};
use fabsbp_core::{EventId, Point3Mm};
use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;

/// Explicit kinematic assumptions used to estimate planned durations.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TimingAssumptions {
    /// Fallback XY cutting feed (`mm/min`) when not yet set by `MS`/`VS`.
    pub default_cut_feed_xy_mm_min: f64,
    /// Fallback Z cutting/plunge feed (`mm/min`).
    pub default_cut_feed_z_mm_min: f64,
    /// Fallback XY rapid/jog speed (`mm/min`) — ShopBot PRS workshop `VS` = `9144 mm/min`.
    pub default_rapid_xy_mm_min: f64,
    /// Fallback Z rapid/jog speed (`mm/min`) — ShopBot PRS workshop `VS` = `4572 mm/min`.
    pub default_rapid_z_mm_min: f64,
    /// Spindle spin-up dwell assumed on `SpindleIntent::Start` (`seconds`).
    pub spindle_warmup_s: f64,
    /// Conservative per-segment accel/decel cornering overhead (`seconds`).
    pub segment_overhead_s: f64,
}

impl Default for TimingAssumptions {
    fn default() -> Self {
        Self {
            default_cut_feed_xy_mm_min: 1_500.0,
            default_cut_feed_z_mm_min: 600.0,
            default_rapid_xy_mm_min: 9_144.0,
            default_rapid_z_mm_min: 4_572.0,
            spindle_warmup_s: 2.0,
            segment_overhead_s: 0.025,
        }
    }
}

/// High-level motion/operation class for timeline display and feed-override scaling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimelineSegmentClass {
    CuttingMove,
    RapidMove,
    DwellOrSpindle,
    ModalOrMetadata,
}

/// Single event interval on the compiled execution timeline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TimelineEntry {
    pub event_id: EventId,
    pub source_line: usize,
    pub class: TimelineSegmentClass,
    pub label: String,
    pub distance_mm: f64,
    pub planned_duration_s: f64,
    pub cumulative_s: f64,
    #[serde(default)]
    pub cumulative_cutting_s: f64,
    #[serde(default)]
    pub cumulative_rapid_s: f64,
    #[serde(default)]
    pub cumulative_dwell_s: f64,
    pub cumulative_progress_pct: f64,
}

/// Complete planned timeline derived from an `ExecutionPlan`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JobTimeline {
    pub assumptions: TimingAssumptions,
    pub total_planned_s: f64,
    pub total_cutting_s: f64,
    pub total_rapid_s: f64,
    pub total_dwell_s: f64,
    pub cutting_distance_mm: f64,
    pub rapid_distance_mm: f64,
    pub entries: Vec<TimelineEntry>,
}

/// Runtime ETA snapshot keeping original planned duration distinct from live adjusted ETA.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RuntimeEtaSnapshot {
    pub progress_pct: f64,
    pub planned_total_s: f64,
    pub elapsed_active_s: f64,
    pub paused_s: f64,
    pub remaining_planned_s: f64,
    pub remaining_adjusted_s: f64,
    pub feed_override_pct: u16,
    pub calibration_factor: f64,
    pub current_operation: Option<String>,
    pub next_operation: Option<String>,
}

/// Estimates the complete planned duration and per-event timeline of an `ExecutionPlan`.
pub fn estimate_plan_timeline(plan: &ExecutionPlan, assumptions: TimingAssumptions) -> JobTimeline {
    let mut cursor = TimelineCursor::new(assumptions);
    let mut entries = Vec::with_capacity(plan.events.len());

    for ev in &plan.events {
        let (class, label, distance_mm, duration_s) = cursor.step(&ev.kind);
        cursor.total_planned_s += duration_s;
        entries.push(TimelineEntry {
            event_id: ev.id,
            source_line: ev.span.line,
            class,
            label,
            distance_mm,
            planned_duration_s: duration_s,
            cumulative_s: cursor.total_planned_s,
            cumulative_cutting_s: cursor.total_cutting_s,
            cumulative_rapid_s: cursor.total_rapid_s,
            cumulative_dwell_s: cursor.total_dwell_s,
            cumulative_progress_pct: 0.0,
        });
    }

    if cursor.total_planned_s > 0.0 {
        for entry in &mut entries {
            entry.cumulative_progress_pct = (entry.cumulative_s / cursor.total_planned_s) * 100.0;
        }
    }

    JobTimeline {
        assumptions,
        total_planned_s: cursor.total_planned_s,
        total_cutting_s: cursor.total_cutting_s,
        total_rapid_s: cursor.total_rapid_s,
        total_dwell_s: cursor.total_dwell_s,
        cutting_distance_mm: cursor.cutting_distance_mm,
        rapid_distance_mm: cursor.rapid_distance_mm,
        entries,
    }
}

struct TimelineCursor {
    assumptions: TimingAssumptions,
    pos: Point3Mm,
    cut_xy: f64,
    cut_z: f64,
    rapid_xy: f64,
    rapid_z: f64,
    total_planned_s: f64,
    total_cutting_s: f64,
    total_rapid_s: f64,
    total_dwell_s: f64,
    cutting_distance_mm: f64,
    rapid_distance_mm: f64,
}

impl TimelineCursor {
    fn new(assumptions: TimingAssumptions) -> Self {
        Self {
            assumptions,
            pos: Point3Mm::default(),
            cut_xy: assumptions.default_cut_feed_xy_mm_min,
            cut_z: assumptions.default_cut_feed_z_mm_min,
            rapid_xy: assumptions.default_rapid_xy_mm_min,
            rapid_z: assumptions.default_rapid_z_mm_min,
            total_planned_s: 0.0,
            total_cutting_s: 0.0,
            total_rapid_s: 0.0,
            total_dwell_s: 0.0,
            cutting_distance_mm: 0.0,
            rapid_distance_mm: 0.0,
        }
    }

    fn step(&mut self, kind: &ExecutionEventKind) -> (TimelineSegmentClass, String, f64, f64) {
        match kind {
            ExecutionEventKind::SetSpeeds {
                move_xy_mm_min,
                move_z_mm_min,
                jog_xy_mm_min,
                jog_z_mm_min,
            } => {
                self.update_speeds(
                    *move_xy_mm_min,
                    *move_z_mm_min,
                    *jog_xy_mm_min,
                    *jog_z_mm_min,
                );
                (
                    TimelineSegmentClass::ModalOrMetadata,
                    "Réglage vitesses".to_owned(),
                    0.0,
                    0.0,
                )
            }
            ExecutionEventKind::LinearMove {
                target_mm,
                feed_xy_mm_min,
                feed_z_mm_min,
            } => self.step_linear(*target_mm, *feed_xy_mm_min, *feed_z_mm_min),
            ExecutionEventKind::RapidMove {
                target_mm,
                jog_xy_mm_min,
                jog_z_mm_min,
            } => self.step_rapid(*target_mm, *jog_xy_mm_min, *jog_z_mm_min),
            ExecutionEventKind::ArcMove {
                target_mm,
                center_offset_xy_mm,
                clockwise,
                feed_xy_mm_min,
            } => self.step_arc(
                *target_mm,
                *center_offset_xy_mm,
                *clockwise,
                *feed_xy_mm_min,
            ),
            ExecutionEventKind::ProgrammedPause {
                duration_seconds, ..
            } => {
                let dur = duration_seconds.unwrap_or(0.0).max(0.0);
                self.total_dwell_s += dur;
                (
                    TimelineSegmentClass::DwellOrSpindle,
                    "Pause programmée".to_owned(),
                    0.0,
                    dur,
                )
            }
            ExecutionEventKind::SpindleIntent(SpindleIntent::Start) => {
                let dur = self.assumptions.spindle_warmup_s;
                self.total_dwell_s += dur;
                (
                    TimelineSegmentClass::DwellOrSpindle,
                    "Démarrage broche".to_owned(),
                    0.0,
                    dur,
                )
            }
            ExecutionEventKind::SpindleIntent(SpindleIntent::Stop) => (
                TimelineSegmentClass::DwellOrSpindle,
                "Arrêt broche".to_owned(),
                0.0,
                0.0,
            ),
            ExecutionEventKind::SpindleIntent(SpindleIntent::SetSpeed { .. })
            | ExecutionEventKind::SetUnit { .. }
            | ExecutionEventKind::AssertUnit { .. }
            | ExecutionEventKind::SetDistanceMode { .. }
            | ExecutionEventKind::SetVariable { .. }
            | ExecutionEventKind::SetMetadata { .. }
            | ExecutionEventKind::OutputIntent { .. }
            | ExecutionEventKind::SetupHookIntent { .. }
            | ExecutionEventKind::ProgramEnd => (
                TimelineSegmentClass::ModalOrMetadata,
                "Commande modale".to_owned(),
                0.0,
                0.0,
            ),
        }
    }

    fn update_speeds(
        &mut self,
        move_xy: Option<f64>,
        move_z: Option<f64>,
        jog_xy: Option<f64>,
        jog_z: Option<f64>,
    ) {
        if let Some(v) = move_xy {
            self.cut_xy = v.max(1.0);
        }
        if let Some(v) = move_z {
            self.cut_z = v.max(1.0);
        }
        if let Some(v) = jog_xy {
            self.rapid_xy = v.max(1.0);
        }
        if let Some(v) = jog_z {
            self.rapid_z = v.max(1.0);
        }
    }

    fn step_linear(
        &mut self,
        target: Point3Mm,
        feed_xy: Option<f64>,
        feed_z: Option<f64>,
    ) -> (TimelineSegmentClass, String, f64, f64) {
        let fxy = feed_xy.unwrap_or(self.cut_xy).max(1.0);
        let fz = feed_z.unwrap_or(self.cut_z).max(1.0);
        let (dist, dur) = linear_segment_time(
            self.pos,
            target,
            fxy,
            fz,
            self.assumptions.segment_overhead_s,
        );
        self.pos = target;
        self.cutting_distance_mm += dist;
        self.total_cutting_s += dur;
        (
            TimelineSegmentClass::CuttingMove,
            "Usinage linéaire".to_owned(),
            dist,
            dur,
        )
    }

    fn step_rapid(
        &mut self,
        target: Point3Mm,
        jog_xy: Option<f64>,
        jog_z: Option<f64>,
    ) -> (TimelineSegmentClass, String, f64, f64) {
        let rxy = jog_xy.unwrap_or(self.rapid_xy).max(1.0);
        let rz = jog_z.unwrap_or(self.rapid_z).max(1.0);
        let (dist, dur) = linear_segment_time(
            self.pos,
            target,
            rxy,
            rz,
            self.assumptions.segment_overhead_s,
        );
        self.pos = target;
        self.rapid_distance_mm += dist;
        self.total_rapid_s += dur;
        (
            TimelineSegmentClass::RapidMove,
            "Déplacement rapide".to_owned(),
            dist,
            dur,
        )
    }

    fn step_arc(
        &mut self,
        target: Point3Mm,
        center_offset: (f64, f64),
        clockwise: bool,
        feed_xy: Option<f64>,
    ) -> (TimelineSegmentClass, String, f64, f64) {
        let fxy = feed_xy.unwrap_or(self.cut_xy).max(1.0);
        let dist = arc_length_mm(self.pos, target, center_offset, clockwise);
        let dz = (target.z - self.pos.z).abs();
        let t_xy = dist / (fxy / 60.0);
        let t_z = dz / (self.cut_z / 60.0);
        let overhead = if dist > 1e-6 {
            self.assumptions.segment_overhead_s
        } else {
            0.0
        };
        let dur = t_xy.max(t_z) + overhead;
        self.pos = target;
        self.cutting_distance_mm += dist;
        self.total_cutting_s += dur;
        (
            TimelineSegmentClass::CuttingMove,
            "Arc circulaire (CG)".to_owned(),
            dist,
            dur,
        )
    }
}

/// Computes live runtime ETA from confirmed event progress, active elapsed time, pauses,
/// and active `feed_override_pct` (affecting only remaining cutting segments).
pub fn compute_runtime_eta(
    timeline: &JobTimeline,
    completed_event_index: Option<usize>,
    elapsed_active_s: f64,
    paused_s: f64,
    feed_override_pct: u16,
    empirical_calibration: Option<f64>,
) -> RuntimeEtaSnapshot {
    let clamped_override = f64::from(feed_override_pct.clamp(10, 200));
    let calibration_factor = empirical_calibration.unwrap_or(1.0).clamp(0.5, 2.0);

    let next_idx = completed_event_index.map_or(0, |idx| idx + 1);
    let completed_entry = completed_event_index.and_then(|idx| timeline.entries.get(idx));
    let completed_planned_s = completed_entry.map_or(0.0, |entry| entry.cumulative_s);

    let progress_pct = if timeline.total_planned_s > 0.0 {
        ((completed_planned_s / timeline.total_planned_s) * 100.0).clamp(0.0, 100.0)
    } else {
        0.0
    };

    // True `O(1)` remaining-time calculation via per-category prefix sums (`INT-AUDIT-02.4`):
    // zero suffix traversal per event, making full simulation strictly `O(N)`.
    let (done_cut_s, done_rapid_s, done_dwell_s) = match completed_entry {
        Some(e) => (
            e.cumulative_cutting_s,
            e.cumulative_rapid_s,
            e.cumulative_dwell_s,
        ),
        None => (0.0, 0.0, 0.0),
    };
    let rem_cut_s = (timeline.total_cutting_s - done_cut_s).max(0.0);
    let rem_rapid_s = (timeline.total_rapid_s - done_rapid_s).max(0.0);
    let rem_dwell_s = (timeline.total_dwell_s - done_dwell_s).max(0.0);
    let remaining_planned_s = (timeline.total_planned_s - completed_planned_s).max(0.0);
    let remaining_adjusted_s = rem_cut_s * (100.0 / clamped_override) * calibration_factor
        + rem_rapid_s * calibration_factor
        + rem_dwell_s;

    let current_operation = timeline.entries.get(next_idx).map(|e| e.label.clone());
    let next_operation = timeline.entries.get(next_idx + 1).map(|e| e.label.clone());

    RuntimeEtaSnapshot {
        progress_pct,
        planned_total_s: timeline.total_planned_s,
        elapsed_active_s: elapsed_active_s.max(0.0),
        paused_s: paused_s.max(0.0),
        remaining_planned_s,
        remaining_adjusted_s,
        feed_override_pct: feed_override_pct.clamp(10, 200),
        calibration_factor,
        current_operation,
        next_operation,
    }
}

/// Formats seconds into `MM:SS` or `HH:MM:SS` for operator display.
pub fn format_duration_hms(seconds: f64) -> String {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let total = seconds.max(0.0).round() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h:02}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

fn linear_segment_time(
    from: Point3Mm,
    to: Point3Mm,
    feed_xy_mm_min: f64,
    feed_z_mm_min: f64,
    overhead_s: f64,
) -> (f64, f64) {
    let dx = to.x - from.x;
    let dy = to.y - from.y;
    let dz = to.z - from.z;
    let d_xy = dx.hypot(dy);
    let dist_3d = d_xy.hypot(dz);
    if dist_3d < 1e-6 {
        return (0.0, 0.0);
    }
    let t_xy = d_xy / (feed_xy_mm_min / 60.0);
    let t_z = dz.abs() / (feed_z_mm_min / 60.0);
    (dist_3d, t_xy.max(t_z) + overhead_s)
}

fn arc_length_mm(
    start: Point3Mm,
    end: Point3Mm,
    center_offset: (f64, f64),
    clockwise: bool,
) -> f64 {
    let cx = start.x + center_offset.0;
    let cy = start.y + center_offset.1;
    let radius = center_offset.0.hypot(center_offset.1);
    if radius < 1e-6 {
        return (end.x - start.x).hypot(end.y - start.y);
    }
    let a0 = (start.y - cy).atan2(start.x - cx);
    let a1 = (end.y - cy).atan2(end.x - cx);
    let mut sweep = if clockwise { a0 - a1 } else { a1 - a0 };
    if sweep <= 1e-6 {
        sweep += TAU;
    }
    let xy_arc = radius * sweep;
    xy_arc.hypot(end.z - start.z)
}
