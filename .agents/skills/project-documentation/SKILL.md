---
name: project-documentation
description: Maintain FabSBP STATUS, DEVLOG, ROADMAP, architecture, protocol research notes, ADRs, test evidence, and milestone handoff documentation.
---

# FabSBP documentation

Documentation is mandatory because protocol knowledge, safety assumptions, and recovery semantics must remain auditable.

## Expected documentation areas

Prefer a structure conceptually similar to:

```text
docs/
  README.md
  ROADMAP.md
  STATUS.md
  DEVLOG.md
  ARCHITECTURE.md
  SAFETY.md
  TESTING.md
  protocol/
  sbp/
  recovery/
  hardware/
  adr/
```

Adapt rather than duplicate equivalent existing docs.

## Important distinctions

- `STATUS`: current state / next action.
- `DEVLOG`: chronological engineering work.
- `ROADMAP`: milestone scope and acceptance gates.
- `ARCHITECTURE`: stable boundaries and models.
- `protocol/`: evidence-based V2xx findings.
- `SAFETY`: explicit safety model and hardware-stage gates.
- `recovery/`: trust model, failure classes, resume strategy.
- `adr/`: significant decisions.

Use `assets/ADR-TEMPLATE.md`.

## Evidence discipline

For protocol research and hardware behavior, distinguish:

- confirmed,
- strongly inferred,
- hypothesis,
- unknown.

Never rewrite an uncertainty as fact merely because an implementation was built around it.
