---
name: job-execution-engine
description: Implement or review FabSBP job planning, event streaming, controller queues, pause/resume/abort behavior, checkpoints, and machine execution state.
---

# Job execution engine

Use for the runtime that turns an `ExecutionPlan` into controlled machine actions.

## Design principles

- Execution must be deterministic with respect to a fixed plan and acknowledged external state.
- UI is not the execution engine.
- A UI crash should not inherently corrupt the execution model.
- Buffering must be explicit.
- Distinguish planned, queued, sent, acknowledged, and confirmed execution positions whenever the protocol supports those distinctions.

## Required concerns

Model:

- job lifecycle,
- controller lifecycle,
- queue/backpressure,
- pause request and confirmed pause,
- manual intervention session after confirmed pause,
- controlled stop,
- abort,
- disconnect,
- alarms,
- checkpoint emission,
- runtime feed override state where supported,
- live controller/tool-position telemetry,
- journal events.

Do not let a generic async task graph accidentally become the machine state machine.

Read `references/job-state-machine.md`.

Use `$interactive-runtime-control` for pause/intervention, feed override, and live telemetry semantics.

## Recovery integration

The engine must emit enough durable semantic progress information for `$recovery-journal`.

It must never report an event as physically executed solely because it was parsed or transmitted.

## Completion

Every lifecycle transition should have tests at the software/state-machine level before hardware validation.
