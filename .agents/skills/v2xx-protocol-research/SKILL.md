---
name: v2xx-protocol-research
description: Research and document the ShopBot V2xx hardware, USB/serial transport, protocol, buffering, acknowledgements, status, and safe reverse-engineering experiments.
---

# V2xx protocol research

Use this skill during the exploratory phase. It does NOT authorize motion.

## Safety rule

Until a milestone explicitly authorizes motion:

- do not send movement commands,
- do not toggle spindle outputs,
- do not issue commands with uncertain side effects,
- prefer passive observation,
- prefer offline/static analysis,
- prefer read-only interrogation only after its safety is established.

## Research workflow

1. Identify exact hardware:
   - board model,
   - firmware,
   - USB identifiers,
   - driver,
   - ShopBot software version.
2. Inventory existing public documentation and open-source ShopBot/FabMo material.
3. Inspect host-side software dependencies, ports/devices, and drivers.
4. Observe communication passively where legally and technically appropriate.
5. Build a protocol notebook:
   - framing,
   - message types,
   - ACK/NACK semantics,
   - checksums,
   - flow control,
   - buffering,
   - status messages,
   - disconnect behavior.
6. Classify every protocol fact:
   - `CONFIRMED`,
   - `STRONGLY_INFERRED`,
   - `HYPOTHESIS`,
   - `UNKNOWN`.
7. Never infer "executed" from "received" without evidence.

Read `references/research-checklist.md`.

## Critical research question

Determine whether the host can know:

> which motion/event has actually been consumed or executed by the controller

as opposed to merely acknowledged or buffered.

Also investigate, without assuming support:

- whether current machine/tool position can be queried or streamed,
- how pause/hold interacts with the motion buffer,
- whether a confirmed stopped/held state exists,
- whether jogging/manual moves can occur after a hold,
- whether a dynamic feed/speed override exists and whether it affects buffered or only future motion.

These capabilities directly determine recovery precision and interactive runtime UX.

## Output

Maintain reproducible notes with:

- evidence,
- capture/test method,
- observed bytes/messages,
- interpretation confidence,
- unanswered questions.

Do not convert hypotheses into driver code.
