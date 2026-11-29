---
name: recovery-journal
description: Design or implement durable FabSBP execution logging, checkpoints, crash recovery, state reconciliation, and safe resume planning.
---

# Durable journal and recovery

Use for all crash/interruption recovery features.

## Principle

Recovery is state restoration, not "jump to last source line".

Persist enough information to answer:

- which exact job was running,
- which compiled execution plan version,
- which event was last durably known at each stage,
- what ProgramState was active,
- what ControllerState was last observed,
- what MachineState remains trusted,
- what operator verification is required.

## Durable job identity

Persist hashes/version identifiers for:

- SBP source,
- compiled ExecutionPlan,
- machine profile,
- parser/interpreter version,
- application version where relevant.

Refuse automatic resume if identity-critical inputs changed unexpectedly.

## Journal

Prefer append-oriented durable events plus explicit checkpoints.

SQLite/WAL is a reasonable candidate, but architecture choice requires project review.

Do not block motion streaming on slow synchronous disk writes.

## Recovery planner

Generate a `RecoveryPlan`; do not execute it implicitly.

Recovery may include:

- restoring logical/modal state,
- checking actual controller state,
- requiring operator confirmation,
- safe-Z movement,
- positioning to a recovery entry point,
- spindle/output re-establishment,
- controlled re-entry,
- overlap/re-cut before the interruption point,
- continuation of remaining execution events.

Read `references/recovery-safety.md`.

## Trust rule

After power loss, axis movement while unpowered, uncertain homing, tool change, or stock movement, exact automatic resume may be unsafe even if the source line is known.

Degrade to guided recovery and explicit operator confirmation.
