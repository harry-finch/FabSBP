---
name: interactive-runtime-control
description: Design or implement FabSBP live operator controls and telemetry during execution, including programmed pauses, manual intervention, feed override, and live tool-position tracking.
---

# Interactive runtime control

Use this skill for operator actions that modify or observe a job while the execution engine is active.

This includes:

- programmed pauses,
- operator-requested pauses,
- manual jogging during a confirmed pause,
- resuming after manual intervention,
- live feed override,
- live tool/spindle position telemetry,
- synchronization between controller state, ExecutionPlan progress, journal, and preview.

## Pause is a state transition, not a UI lock

A pause is complete only when the execution engine has evidence that motion has reached an appropriate stopped/held state and the relevant queue/buffer condition is understood.

Do not enable intervention controls merely because the user clicked Pause.

Distinguish at least:

- pause requested,
- controller hold/drain in progress,
- pause confirmed,
- manual intervention active,
- resume preparation,
- resumed.

Exact states must follow actual V2xx capabilities.

## Manual intervention during pause

When a confirmed pause permits manual control:

1. capture a pause-entry checkpoint,
2. preserve the intended resume pose/context,
3. log every manual jog and relevant state change,
4. keep hazardous outputs governed by their own safety policy,
5. never directly resume the original stream after the machine has moved away from the resume pose.

If the operator jogs, changes zero, changes tool, or otherwise changes physical state, the execution engine must reconcile that change before resume.

Preferred behavior:

```text
PauseCheckpoint
    ↓
ManualInterventionSession
    ↓
ResumePlanner
    ↓
restore/revalidate resume state
    ↓
continue ExecutionPlan
```

A simple `resume()` call is insufficient after intervention.

Read `references/pause-and-override.md`.

## Live feed override

Treat feed override as explicit runtime state.

Track, when supported:

- programmed feed,
- requested override percentage,
- effective/confirmed override if the controller reports it,
- scope/timing of the change,
- journal event,
- ETA impact.

Do not assume the V2xx supports a dynamic feed override until protocol research confirms how it works.

If an override can only affect future queued motions, expose that limitation accurately.

## Live position telemetry

The preview should eventually be able to display the current tool/spindle position.

Do not fabricate smooth live position from planned path when presenting it as measured controller position.

Distinguish visually/data-wise between:

- controller-reported position,
- last confirmed execution position,
- interpolated/display-only position,
- planned next position.

Use `$controller-ux-ui` for presentation and `$job-execution-engine` for lifecycle semantics.
