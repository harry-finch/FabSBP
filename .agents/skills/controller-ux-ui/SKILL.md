---
name: controller-ux-ui
description: Design, implement, or review FabSBP operator UX/UI for jogging, zeroing, job control, progress, recovery, alarms, diagnostics, and expert/basic modes.
---

# FabSBP operator UX/UI

Use for the machine-control UI.

## Priority order

1. machine state comprehension,
2. error prevention,
3. recovery clarity,
4. efficient operator workflow,
5. accessibility,
6. visual design quality and consistency.
7. visual polish.

## Always make visible when relevant

- connection state,
- machine state,
- job state,
- machine coordinates,
- work coordinates,
- spindle/output state,
- current operation,
- elapsed/remaining time,
- warnings/alarms,
- position trust/homing trust,
- current tool/spindle position on the job preview when telemetry permits,
- machine zero/home and work-zero markers on the preview,
- active feed override when running.

## Coordinate UX

Clearly distinguish:

- machine position,
- work position,
- work zero,
- machine home.

Do not hide coordinate trust after a crash/power loss.

## Job controls

Routine controls should be obvious:

- load,
- jog,
- zero,
- run,
- pause,
- resume,
- stop/abort.

Distinguish controlled pause/stop from emergency stop.

A confirmed programmed pause should be designed as a useful operator state, not a dead screen. When the execution/safety layers permit it, the UI may expose a clearly labeled manual-intervention mode with jogging and other explicitly allowed actions. Use `$interactive-runtime-control` for its semantics.

## Recovery UX

Recovery must communicate:

- where the interruption occurred,
- what is trusted,
- what is unknown,
- recommended resume point,
- required operator checks,
- overlap/re-entry behavior.

Default to guided safe recovery.

Read `references/operator-interface.md`.

Use `$interactive-runtime-control` whenever the UI affects a running or paused job, feed override, or live position telemetry.

## Modes

Provide a deliberate Beginner/Operator mode and an Expert/Diagnostic mode when useful.

Beginner/Operator mode should favor:

- plain-language labels,
- contextual explanations,
- tooltips/help for unfamiliar controls,
- progressive disclosure of advanced parameters,
- safe defaults.

Expert/Diagnostic mode may expose lower-level controller, protocol, buffer, I/O, event, and recovery detail.

Safety-critical state must never disappear merely because the UI is simplified.
