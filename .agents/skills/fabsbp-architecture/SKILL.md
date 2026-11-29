---
name: fabsbp-architecture
description: Review or change FabSBP architecture, crate boundaries, machine/control state models, execution pipelines, or process isolation.
---

# FabSBP architecture

Use this skill for structural decisions affecting more than one subsystem.

## Core architecture principles

FabSBP is machine-control software. Keep these concerns distinct:

- SBP parsing/interpreting,
- execution planning,
- machine/controller state,
- V2xx transport/driver,
- job execution,
- durable logging,
- recovery planning,
- UI.

Prefer a daemon/core architecture where UI failure does not automatically imply controller failure.

A target conceptual architecture is:

```text
Tauri/Svelte UI
      ↓
FabSBP core / machine daemon
      ├── SBP parser/interpreter
      ├── ExecutionPlan
      ├── JobRunner
      ├── Journal
      ├── RecoveryPlanner
      ├── TimeEstimator
      └── SafetyVerifier
              ↓
        V2xx controller driver
              ↓
        ShopBot controller
```

Do not assume this exact structure before repository design work; use it as a boundary guide.

## State separation

Distinguish at least:

- `ProgramState`: modal/logical SBP state.
- `ControllerState`: state reported by the V2xx.
- `MachineState`: what is physically trusted about the machine.
- `ExecutionState`: current job/event/checkpoint progress.

Do not collapse these into one structure just for convenience.

## Significant decisions

Use an ADR for decisions such as:

- process split / daemon model,
- event/IR model,
- persistence format,
- parser architecture,
- checkpoint model,
- protocol/transport architecture,
- recovery semantics.

Read `references/state-boundaries.md` when changing state models.
