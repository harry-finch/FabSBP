//! Lightweight 2D/3D toolpath geometry & planned feed-map extractor (`M9.2` / `M9.4` / `R-033` / `R-034`).
//!
//! Pure data transformation from `ExecutionPlan` (`M5`) + `JobTimeline` (`M7`) + the V2xx
//! motion planner (`motion_planner`), with zero GUI or WebGL dependencies in `fabsbp-daemon`.

use crate::live_bridge::{compile_plan_to_dry_run_steps, dry_run_kinematics};
use fabsbp_core::{Point3Mm, ZReferenceSurface};
use fabsbp_profile::MachineProfile;
use fabsbp_protocol::motion_planner::{
    min_resolvable_contour_tolerance_mm, plan_dry_run_preview, validate_contour_config,
    ContourConfig, ContourMode, PlannedMoveKind, SlowdownCause,
};
use fabsbp_sbp::{ExecutionEventKind, ExecutionPlan, JobTimeline, SpindleIntent};
use serde::{Deserialize, Serialize};

/// Single planned segment in work coordinates (`mm`) carrying both 2D/3D preview geometry and
/// V2xx feed-map telemetry (`R-033`, `R-034`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PreviewSegment {
    pub x0: f32,
    pub y0: f32,
    pub z0: f32,
    pub x1: f32,
    pub y1: f32,
    pub z1: f32,
    pub is_rapid: bool,
    pub event_index: u32,
    pub source_line: u32,
    pub kind: PlannedMoveKind,
    pub programmed_feed_mm_min: Option<f64>,
    pub planned_feed_mm_min: Option<f64>,
    /// Modal programmed spindle speed (`TR`) active at this exact event (`R-033`).
    pub programmed_rpm: Option<u32>,
    pub slowdown_cause: SlowdownCause,
}

/// Complete compiled preview & planned feed-map payload sent over local IPC.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JobPreviewDto {
    pub source_file: String,
    pub source_path: Option<String>,
    pub compiler_version: String,
    pub total_events: usize,
    pub declared_z_surface: Option<ZReferenceSurface>,
    pub declared_safe_z_mm: Option<f64>,
    pub declared_material_thickness_mm: Option<f64>,
    pub bounds_min_mm: [f64; 3],
    pub bounds_max_mm: [f64; 3],
    pub planned_duration_s: f64,
    pub cutting_distance_mm: f64,
    pub rapid_distance_mm: f64,
    /// Profile identifier & revision used to compute the feed map (`R-033` invalidation check).
    pub feed_map_profile_id: String,
    pub feed_map_profile_revision: u32,
    pub feed_map_override_pct: u16,
    /// Programmed spindle speed from `TR` commands in `.sbp`, if present (`R-033`).
    pub spindle_rpm_programmed: Option<u32>,
    /// Active contour mode & tolerances associated with this preview (`R-034`).
    pub contour_mode: ContourMode,
    pub arc_chord_tolerance_mm: f64,
    pub max_announced_deviation_mm: f64,
    pub contour_warnings: Vec<String>,
    pub min_junction_feed_mm_min: Option<f64>,
    pub segments: Vec<PreviewSegment>,
}

#[allow(clippy::cast_possible_truncation)]
fn to_f32(v: f64) -> f32 {
    v as f32
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn extract_modal_rpm_by_event(plan: &ExecutionPlan) -> (Vec<Option<u32>>, Option<u32>) {
    let mut by_event = Vec::with_capacity(plan.events.len());
    let mut current: Option<u32> = None;
    let mut first_seen: Option<u32> = None;
    for ev in &plan.events {
        if let ExecutionEventKind::SpindleIntent(SpindleIntent::SetSpeed { rpm }) = &ev.kind {
            current = (rpm.is_finite() && rpm.round() >= 1.0).then(|| rpm.round() as u32);
            first_seen = first_seen.or(current);
        }
        by_event.push(current);
    }
    (by_event, first_seen)
}

fn programmed_feed(kind: &ExecutionEventKind, vertical: bool) -> Option<f64> {
    match kind {
        ExecutionEventKind::LinearMove {
            feed_xy_mm_min,
            feed_z_mm_min,
            ..
        } => {
            if vertical {
                *feed_z_mm_min
            } else {
                *feed_xy_mm_min
            }
        }
        ExecutionEventKind::ArcMove { feed_xy_mm_min, .. } => *feed_xy_mm_min,
        ExecutionEventKind::RapidMove {
            jog_xy_mm_min,
            jog_z_mm_min,
            ..
        } => {
            if vertical {
                *jog_z_mm_min
            } else {
                *jog_xy_mm_min
            }
        }
        _ => None,
    }
}

/// Builds the 2D/3D preview and V2xx planned feed map from a compiled `ExecutionPlan` (`R-033`, `R-034`).
pub fn build_job_preview(
    plan: &ExecutionPlan,
    timeline: &JobTimeline,
    source_path: Option<String>,
    profile: &MachineProfile,
    override_pct: u16,
    contour: &ContourConfig,
) -> JobPreviewDto {
    let (max_xy, max_z, dynamics) = dry_run_kinematics(profile);
    let steps = compile_plan_to_dry_run_steps(
        plan,
        Point3Mm::default(),
        Point3Mm::default(),
        max_xy,
        max_z,
    );
    let mut effective_contour = *contour;
    if effective_contour.envelope_mm.is_none() {
        effective_contour.envelope_mm = Some([
            profile.capabilities.envelope_mm.x_max_mm.value(),
            profile.capabilities.envelope_mm.y_max_mm.value(),
            profile.capabilities.envelope_mm.z_travel_mm.value(),
        ]);
    }
    let (planned, min_junction_feed_mm_min) =
        plan_dry_run_preview(&steps, override_pct, &dynamics, &effective_contour);
    let bounds = plan.bounds_mm.map(|bounds| (bounds.min, bounds.max));
    let contour_warnings = validate_contour_config(&effective_contour, bounds);

    let (rpm_by_event, first_programmed_rpm) = extract_modal_rpm_by_event(plan);

    let segments = planned
        .iter()
        .map(|seg| PreviewSegment {
            x0: to_f32(seg.start_mm.x),
            y0: to_f32(seg.start_mm.y),
            z0: to_f32(seg.start_mm.z),
            x1: to_f32(seg.end_mm.x),
            y1: to_f32(seg.end_mm.y),
            z1: to_f32(seg.end_mm.z),
            is_rapid: seg.kind == PlannedMoveKind::Rapid,
            event_index: u32::try_from(seg.event_index).unwrap_or(u32::MAX),
            source_line: u32::try_from(seg.source_line).unwrap_or(u32::MAX),
            kind: seg.kind,
            programmed_feed_mm_min: programmed_feed(
                &plan.events[seg.event_index].kind,
                (seg.start_mm.x - seg.end_mm.x).abs() < 1e-6
                    && (seg.start_mm.y - seg.end_mm.y).abs() < 1e-6,
            ),
            planned_feed_mm_min: seg.local_planned_feed_mm_min,
            programmed_rpm: rpm_by_event.get(seg.event_index).copied().flatten(),
            slowdown_cause: seg.slowdown_cause,
        })
        .collect();

    let (bounds_min_mm, bounds_max_mm) = plan.bounds_mm.map_or(([0.0; 3], [0.0; 3]), |b| {
        ([b.min.x, b.min.y, b.min.z], [b.max.x, b.max.y, b.max.z])
    });

    let max_announced_deviation_mm = match effective_contour.mode {
        ContourMode::Blended { max_deviation_mm } => max_deviation_mm,
        ContourMode::ExactStop | ContourMode::Legacy => min_resolvable_contour_tolerance_mm(),
    };

    JobPreviewDto {
        source_file: plan.source_file.clone(),
        source_path,
        compiler_version: plan.compiler_version.clone(),
        total_events: plan.events.len(),
        declared_z_surface: plan.metadata_hints.declared_z_surface,
        declared_safe_z_mm: plan.metadata_hints.declared_safe_z_mm,
        declared_material_thickness_mm: plan.metadata_hints.declared_material_thickness_mm,
        bounds_min_mm,
        bounds_max_mm,
        planned_duration_s: timeline.total_planned_s,
        cutting_distance_mm: timeline.cutting_distance_mm,
        rapid_distance_mm: timeline.rapid_distance_mm,
        feed_map_profile_id: profile.id.clone(),
        feed_map_profile_revision: profile.revision,
        feed_map_override_pct: override_pct.clamp(25, 150),
        spindle_rpm_programmed: first_programmed_rpm,
        contour_mode: effective_contour.mode,
        arc_chord_tolerance_mm: effective_contour.arc_chord_tolerance_mm,
        max_announced_deviation_mm,
        contour_warnings,
        min_junction_feed_mm_min,
        segments,
    }
}
