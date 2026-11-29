# Recovery safety model

## Failure classes

At minimum distinguish:

1. UI failure while execution core remains alive.
2. Execution process failure while controller remains powered.
3. Host/USB failure while controller/machine remain powered.
4. Controller/machine power loss.
5. Emergency stop or physical intervention.
6. Stock/tool position changed after interruption.

Each class changes what state can still be trusted.

## Recovery points

Classify candidate recovery points, for example:

- safe,
- caution,
- unsafe.

Examples of useful safe boundaries:

- at safe Z,
- before/after an operation,
- after explicit synchronization,
- after tool change completion,
- after a pass completes.

For mid-path interruption, a recovery planner may intentionally re-enter slightly before the interruption point if process-safe.

## Never automatically replay

Potential examples:

- prompts already acknowledged,
- tool-change actions,
- zeroing routines,
- physical probing,
- output toggles with hazardous consequences,

unless the recovery plan explicitly determines they are required and obtains necessary confirmation.

## Resume UI

Default to safest recommended recovery.

Advanced mode may expose lower-level options, but must clearly state trust assumptions.
