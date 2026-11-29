# ETA model progression

## Level 0

Distance / requested velocity.

Useful only as a baseline.

## Level 1

Include:

- distinct rapid and cutting speeds,
- Z/plunge speeds,
- dwell,
- known spindle delays,
- known operation pauses.

## Level 2

Include a simplified acceleration profile if controller behavior is understood.

## Level 3

Calibrate estimates from historical actual job execution.

Keep planned and observed values separate so calibration remains inspectable.

Progress should reference execution events or plan time, not file line count.
