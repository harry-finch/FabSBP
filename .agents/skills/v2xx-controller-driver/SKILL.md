---
name: v2xx-controller-driver
description: Implement or review the Rust driver for a ShopBot V2xx controller after protocol behavior has been sufficiently established.
---

# V2xx Rust controller driver

Use only after protocol research has produced documented, reviewable facts and the current milestone authorizes driver work.

## Boundary

The driver is a transport/controller adapter, not the job interpreter.

It should expose typed operations/events rather than leaking raw byte protocols throughout the application.

## Development stages

Prefer staged capability levels:

1. device discovery only,
2. connection/handshake,
3. read-only controller identity/status,
4. read-only inputs/state,
5. non-motion benign outputs only if explicitly authorized,
6. single-axis constrained motion,
7. queued motion,
8. pause/abort/disconnect behavior.

Do not jump stages.

## Rules

- Unknown protocol behavior must fail closed.
- Every outbound message type should have a documented source/evidence.
- Keep raw captures/fixtures for parser tests when legally appropriate.
- Separate ACK/accepted/queued/executed semantics in types.
- Treat disconnects, timeouts, sequence mismatches, and buffer ambiguity as first-class errors.

Read `references/driver-state-model.md`.

Use `$machine-safety-validation` for any hardware-affecting stage.
