# Pause, intervention, feed override, and live telemetry

## Programmed pause vs operator pause

Keep the cause explicit.

A programmed pause may exist for:

- inspection,
- clamp change,
- manual intervention,
- process synchronization,
- tool-related action.

An operator pause may happen at an arbitrary point.

The safe controls available after pause can differ by pause cause and physical state.

## Pause-entry checkpoint

Capture as much as the system can reliably know:

- execution event/source mapping,
- ProgramState,
- controller queue/buffer state,
- controller-reported position if available,
- machine/work coordinate trust,
- spindle/output expectations,
- active tool metadata,
- feed override,
- timestamp.

## Intervention session

Manual actions must be journaled.

Examples:

- jog X/Y/Z,
- re-zero an axis,
- probe,
- tool confirmation/change,
- output/spindle action where explicitly permitted.

Changing work zero is more consequential than temporary jogging. Do not let it silently change the meaning of all remaining job coordinates.

## Resume

If the machine has not moved and state remains compatible, resume may be simple.

If it moved, build a resume plan that can include:

- verify position trust,
- move to safe Z,
- restore XY to the intended re-entry position,
- restore/revalidate work zero,
- restore safe process state,
- controlled Z re-entry,
- optional overlap/re-cut,
- continue the original plan.

## Feed override

UI should normally expose:

- current percentage prominently,
- +/- steps,
- reset to 100%,
- configured safe range,
- effective value if controller-confirmed.

Every change should be logged.

ETA should account for the effective override without rewriting the original ExecutionPlan.

## Preview overlays

Useful runtime overlays include:

- current tool position,
- trail/executed path,
- remaining path,
- machine zero/home marker,
- work zero marker,
- machine envelope,
- stock/job extents.

The UI must distinguish machine zero/home from work zero using both labels and symbols, not color alone.
