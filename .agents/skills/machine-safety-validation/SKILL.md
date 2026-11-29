---
name: machine-safety-validation
description: Define safety gates, preflight checks, hardware test checkpoints, failure injection, and validation procedures for FabSBP machine-control work.
---

# Machine safety and validation

Use whenever a task could affect real hardware or controller behavior.

## Safety progression

Do not skip stages:

1. pure unit tests,
2. protocol fixtures/replay,
3. simulated/fake controller,
4. passive hardware connection,
5. read-only live queries,
6. benign I/O test if authorized,
7. constrained single-axis motion,
8. constrained multi-axis motion,
9. streamed toolpath without cutting,
10. cutting sacrificial material,
11. broader production validation.

Every step requires acceptance before the next.

## Hardware checkpoints

Before a motion milestone confirm:

- machine area clear,
- tool/spindle state understood,
- emergency stop accessible,
- speed limited,
- axis/soft-limit assumptions reviewed,
- operator present,
- expected movement explicitly stated.

## Failure injection

Before production use, test relevant failures in safe conditions:

- UI disconnect,
- daemon restart,
- USB disconnect,
- controller timeout,
- malformed/unsupported command,
- pause,
- abort,
- journal interruption,
- stale recovery data.

Read `references/preflight-checklist.md`.

## Claims

Never claim "safe" generically.

State exactly which checks have been implemented and validated.
