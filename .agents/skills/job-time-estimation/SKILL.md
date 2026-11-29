---
name: job-time-estimation
description: Implement or review FabSBP job progress, elapsed time, planned duration, remaining-time ETA, runtime calibration, and timeline visualization data.
---

# Job progress and time estimation

Use for elapsed/remaining time and job timeline features.

## Principle

Do not estimate progress from source-line count.

Base progress on the compiled execution plan and the best available confirmed execution position.

## Planned estimate

Estimate duration from relevant event semantics:

- motion length,
- requested speed,
- acceleration model if available,
- arcs,
- dwell,
- spindle wait,
- pauses/tool changes where predictable.

The first model may be approximate, but assumptions must be explicit.

## Runtime ETA

Maintain:

- actual elapsed wall time,
- confirmed plan progress,
- remaining planned duration,
- optional empirical correction factor.

Feed override and long pauses should affect ETA appropriately. Keep original planned duration separate from runtime-adjusted ETA. During a pause, distinguish remaining execution time from elapsed wall-clock/paused time where useful.

## Timeline

Expose operation/event intervals so the UI can show:

- total duration,
- elapsed,
- remaining,
- current operation,
- expected next operation,
- timeline/scrubbing during preview.

Read `references/eta-model.md`.

## Safety

ETA is informational. Do not let timing estimates alter machine motion semantics.
