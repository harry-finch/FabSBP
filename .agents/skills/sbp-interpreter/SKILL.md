---
name: sbp-interpreter
description: Implement or review the OpenSBP parser, variables, modal state, command semantics, source mapping, and compilation into FabSBP execution events.
---

# OpenSBP parser and interpreter

Use for parsing or interpreting SBP source.

## Principle

Do not execute source text directly as the canonical runtime model.

Prefer:

```text
SBP source
  ↓
parser
  ↓
interpreter / semantic analysis
  ↓
ExecutionPlan + source mapping
```

## Requirements

Preserve traceability from execution events back to source:

- source file,
- source line/position,
- command,
- generated event IDs.

Model stateful semantics explicitly.

Potential state includes:

- units,
- speeds,
- variables,
- coordinate/mode state,
- output expectations,
- other OpenSBP modal/persistent behavior.

Verify actual semantics from authoritative documentation and compatibility tests.

## Recovery requirement

For any event index, the system should eventually be able to reconstruct the logical program state required to resume interpretation correctly.

Use checkpoints/snapshots or deterministic logical replay.

Do not assume the file prologue contains all important state; state can change later.

Read `references/execution-event-model.md`.

## Safety

Parsing success is not permission to execute a command.

Unknown/unsupported commands must remain explicit and must not silently degrade into no-ops if that could alter machine behavior.
