# FabSBP operator interface principles

## Visual quality is part of the product

FabSBP should not merely be functional. Aim for a coherent modern desktop application with deliberate typography, spacing, iconography, hierarchy, responsive layout, and consistent component behavior.

Do not trade machine-state clarity for visual minimalism.

## Primary dashboard

A good default workspace should make these answerable immediately:

- Is the controller connected?
- Is the machine idle/running/paused/faulted?
- Where is the tool in machine coordinates?
- Where is it in work coordinates?
- Where are machine zero/home and work zero on the preview?
- What job is loaded?
- Where is the tool on the toolpath right now?
- How far through the job are we?
- What happens next?
- What feed override is active?
- Is any state untrusted?
- Can the user safely start/resume/intervene?

## Preview

When data is available, display:

- source/job geometry,
- planned toolpath,
- already executed path,
- remaining path,
- current tool/spindle position,
- machine zero/home,
- work zero,
- machine envelope,
- stock/job bounds.

Use explicit symbols and labels for machine zero vs work zero; do not rely on color alone.

If the displayed position is interpolated from plan progress rather than controller-reported, do not present it as measured telemetry.

## Progress

Show:

- percentage based on plan progress,
- elapsed time,
- remaining execution time,
- current operation,
- job timeline when useful.

When paused, distinguish elapsed wall time, paused duration, and remaining execution time if this improves clarity.

Avoid source line count as the primary progress indicator.

## Feed override

Provide a live control when the controller/runtime supports it safely.

A strong default UI includes:

- current override percentage,
- decrement/increment actions,
- reset to 100%,
- clear configured limits,
- effective/controller-confirmed value if available.

Changes must be obvious, reversible, and journaled.

## Programmed pause / intervention

A programmed pause should become a useful machine state once the controller has actually stopped and the runtime has confirmed the pause.

The UI should clearly distinguish:

```text
PAUSE REQUESTED
PAUSED
MANUAL INTERVENTION
RESUME PREPARATION
RUNNING
```

When intervention is authorized, expose only controls safe for that pause context.

If jogging or another action moves the machine away from the original resume pose, do not offer a naive `Continue` button. Show that a resume/recovery plan is required and explain what FabSBP will restore or verify.

## Beginner/Operator mode

Optimize for occasional fablab users:

- clear wording,
- familiar concepts,
- contextual help,
- tooltips for icons and CNC terminology,
- short explanations of dangerous or ambiguous actions,
- advanced diagnostics hidden by default,
- guided pause/recovery workflows.

A tooltip should explain purpose and consequence, not merely repeat the button label.

Example:

`Feed override — changes cutting/translation speed for the running job without modifying the source file. Reset is 100%.`

## Expert/Diagnostic mode

May expose:

- controller firmware,
- protocol state,
- input/output monitor,
- buffer state if available,
- requested/effective feed override,
- event IDs,
- source mapping,
- journal data,
- pause/recovery checkpoints,
- raw diagnostic logs.

Do not expose unsafe raw protocol writes merely because expert mode exists.

## Recovery

Example conceptual presentation:

```text
JOB INTERRUPTED — 73.4%

Last confirmed execution event: E019842
Source line: 4218
Position trust: CONFIRMED / UNKNOWN
Work zero: TRUSTED / REQUIRES CHECK

Recommended recovery:
Resume from safe point R017, re-cutting 5 mm.

Required:
[ ] Confirm tool
[ ] Confirm stock has not moved
[ ] Re-home machine
...
```

## Control explanations

Controls that can be misunderstood should provide contextual help. Examples include:

- machine zero vs work zero,
- pause vs stop vs abort,
- feed override,
- jog increments,
- zeroing axes,
- position trust,
- resume/recovery modes.
