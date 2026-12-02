//! Lightweight 2D/3D toolpath geometry extractor for the desktop UI preview (`M9.2` / `M9.4`).
//!
//! Pure data transformation from `ExecutionPlan` (`M5`) + `JobTimeline` (`M7`), with
//! zero GUI or WebGL dependencies in `fabsbp-daemon`.

use fabsbp_core::{Point3Mm, ZReferenceSurface};
use fabsbp_sbp::{ExecutionEventKind, ExecutionPlan, JobTimeline};
use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;

/// Single line segment in work coordinates (`mm`) ready for 2D SVG or 3D WebGL preview.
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
}

/// Complete compiled preview payload sent once per loaded `.sbp` file over local IPC.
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
    pub segments: Vec<PreviewSegment>,
}

#[allow(clippy::cast_possible_truncation)]
fn to_f32(v: f64) -> f32 {
    v as f32
}

/// Builds a compact 2D/3D preview geometry from a compiled `ExecutionPlan` and its `JobTimeline`.
pub fn build_job_preview(
    plan: &ExecutionPlan,
    timeline: &JobTimeline,
    source_path: Option<String>,
) -> JobPreviewDto {
    let mut segments = Vec::with_capacity(plan.events.len());
    let mut pos = Point3Mm::default();

    for (idx, ev) in plan.events.iter().enumerate() {
        let ev_idx = u32::try_from(idx).unwrap_or(u32::MAX);
        match &ev.kind {
            ExecutionEventKind::LinearMove { target_mm, .. } => {
                push_seg(&mut segments, pos, *target_mm, false, ev_idx);
                pos = *target_mm;
            }
            ExecutionEventKind::RapidMove { target_mm, .. } => {
                push_seg(&mut segments, pos, *target_mm, true, ev_idx);
                pos = *target_mm;
            }
            ExecutionEventKind::ArcMove {
                target_mm,
                center_offset_xy_mm,
                clockwise,
                ..
            } => {
                push_arc_segments(
                    &mut segments,
                    pos,
                    *target_mm,
                    *center_offset_xy_mm,
                    *clockwise,
                    ev_idx,
                );
                pos = *target_mm;
            }
            _ => {}
        }
    }

    let (bounds_min_mm, bounds_max_mm) = plan.bounds_mm.map_or(([0.0; 3], [0.0; 3]), |b| {
        ([b.min.x, b.min.y, b.min.z], [b.max.x, b.max.y, b.max.z])
    });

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
        segments,
    }
}

fn push_seg(
    segments: &mut Vec<PreviewSegment>,
    from: Point3Mm,
    to: Point3Mm,
    is_rapid: bool,
    event_index: u32,
) {
    let dist = (to.x - from.x).hypot(to.y - from.y).hypot(to.z - from.z);
    if dist < 1e-5 {
        return;
    }
    segments.push(PreviewSegment {
        x0: to_f32(from.x),
        y0: to_f32(from.y),
        z0: to_f32(from.z),
        x1: to_f32(to.x),
        y1: to_f32(to.y),
        z1: to_f32(to.z),
        is_rapid,
        event_index,
    });
}

fn push_arc_segments(
    segments: &mut Vec<PreviewSegment>,
    start: Point3Mm,
    end: Point3Mm,
    center_offset: (f64, f64),
    clockwise: bool,
    event_index: u32,
) {
    let cx = start.x + center_offset.0;
    let cy = start.y + center_offset.1;
    let radius = center_offset.0.hypot(center_offset.1);
    if radius < 1e-4 {
        push_seg(segments, start, end, false, event_index);
        return;
    }

    let a0 = (start.y - cy).atan2(start.x - cx);
    let a1 = (end.y - cy).atan2(end.x - cx);
    let mut sweep = if clockwise { a0 - a1 } else { a1 - a0 };
    if sweep <= 1e-6 {
        sweep += TAU;
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let steps = ((sweep / (TAU / 24.0)).ceil() as usize).clamp(4, 32);
    let mut prev = start;
    for i in 1..=steps {
        let next = if i == steps {
            end
        } else {
            #[allow(clippy::cast_precision_loss)]
            let frac = (i as f64) / (steps as f64);
            let angle = if clockwise {
                a0 - sweep * frac
            } else {
                a0 + sweep * frac
            };
            Point3Mm {
                x: cx + radius * angle.cos(),
                y: cy + radius * angle.sin(),
                z: start.z + (end.z - start.z) * frac,
            }
        };
        push_seg(segments, prev, next, false, event_index);
        prev = next;
    }
}
