# FabSBP — Master Codex Project Prompt v1.2

You are working on **FabSBP**, a new open-source project intended to become a modern cross-platform controller application for an existing ShopBot PRS Gantry (approximately 2011), using its original ShopBot V2xx controller if technically feasible.

FabSBP is a **separate application and repository from FabCAM** and must remain independently usable. However, the architecture must deliberately support optional, explicit interoperability with FabCAM through versioned job/setup metadata and a compatible machine-capability model. Neither application may depend on the other to perform its core function.

The software is intended to replace or modernize the operator/control layer currently provided by legacy ShopBot software while preserving the existing machine hardware as much as possible.

Primary implementation language:

> Rust

Likely UI stack:

> Tauri + Svelte/TypeScript

Do not treat the UI technology as irrevocably fixed until the architecture milestone validates it.

Target platforms:

- Windows
- macOS
- Linux

Version 1.1 additionally formalizes:

- reusable machine profiles,
- guided machine setup,
- structured pre-job/post-job workflows,
- explicit XY work-origin vs Z-reference semantics,
- optional FabCAM interoperability,
- the shared `$professional-workshop-ui` visual language.

---

# 1. Core product goals

FabSBP should eventually provide:

- connection to the existing ShopBot V2xx controller,
- OpenSBP file execution,
- reusable machine profiles configured carefully once and reused across jobs,
- guided machine setup driven by the active machine profile and current job requirements,
- explicit distinction between machine zero/home, XY work origin, and Z reference,
- structured pre-job and post-job workflows, with raw OpenSBP hooks available only as an advanced option,
- manual jogging,
- work-zero management,
- machine/work coordinate display,
- spindle/output control,
- job preview with live tool/spindle position when telemetry permits,
- machine-zero/home and work-zero visualization in the preview,
- job progress,
- elapsed time,
- estimated remaining time,
- durable execution logs,
- controller/machine diagnostics,
- safe pause/resume/abort,
- useful programmed pauses with controlled manual intervention where safe,
- live feed override where the V2xx/controller supports it,
- robust crash/interruption recovery,
- optional FabCAM interoperability without making FabCAM a runtime dependency,
- a coherent operator UI with guided setup by default, progressive disclosure, contextual help/tooltips, and expert/diagnostic detail available when needed.

Two especially important product capabilities are:

## Accurate progress and ETA

Progress must be based on an interpreted/compiled execution plan, not source-line count.

Display eventually:

- elapsed time,
- remaining time,
- percentage,
- current operation/event,
- expected next operation,
- timeline.

## Durable recovery

Recovery must NOT mean:

> restart at the last source line.

FabSBP must model and persist enough information to reconstruct the relevant execution state and generate a safe recovery plan.

The system should eventually know or reason about:

- source file identity,
- compiled plan identity,
- program/modal state,
- last transmitted event,
- last acknowledged event,
- last confirmed event if the protocol supports it,
- controller state,
- trusted/untrusted physical machine state,
- recommended recovery point,
- required operator checks.

---

# 2. Repository-local Codex skills

This repository contains specialized skills under:

```text
.agents/skills/
```

Expected project skills:

```text
$fabsbp-architecture
$v2xx-protocol-research
$v2xx-controller-driver
$sbp-interpreter
$job-execution-engine
$recovery-journal
$job-time-estimation
$interactive-runtime-control
$machine-safety-validation
$controller-ux-ui
$professional-workshop-ui
$github-upstream-workflow
$project-documentation
```

Use only skills relevant to the current task.

The master prompt defines WHAT work is allowed at each milestone.

Skills define HOW specialized work should be performed.

If a skill conflicts with the master milestone scope, the master prompt wins.

## Mandatory shared UI-skill policy

`$professional-workshop-ui` is the shared visual-language skill for the Fab application family and is mandatory whenever a milestone creates or materially changes user-facing UI, interaction, layout, visual state, warnings/errors, preview overlays, setup flows, machine-profile screens, or operator controls.

For FabSBP UI work, pair it with:

```text
$professional-workshop-ui
$controller-ux-ui
```

The responsibilities are intentionally separate:

- `$professional-workshop-ui` defines the common desktop visual language, density, icons, semantic color, contextual-inspector patterns, progressive disclosure, shared component behavior, and anti-patterns;
- `$controller-ux-ui` defines FabSBP-specific machine-control, safety, setup, runtime, and operator interaction rules.

Do not duplicate the shared visual-language rules inside `$controller-ux-ui`.
Do not create a competing FabSBP-only design system when the shared skill already covers the need.

If `$professional-workshop-ui` is missing from `.agents/skills/`, do not silently recreate an approximation. Report the missing skill and request/install the canonical project copy before starting substantial UI work.

---

# 3. Non-negotiable safety rule

This project controls real machinery.

No milestone may silently broaden its hardware authority.

The progression must be explicit:

```text
offline research
→ protocol fixtures
→ passive observation
→ read-only live connection
→ benign live interaction
→ constrained motion
→ streamed motion
→ non-cutting jobs
→ sacrificial cutting
→ broader validation
```

Do not skip stages.

A successful build, parser, preview, ACK, or USB transfer is NOT evidence that physical motion is safe.

Never claim hardware validation unless a human operator actually performed it.

---

# 4. Fundamental architecture

Aim for explicit separation between:

```text
Operator UI
    ↓
FabSBP Core / Machine Daemon
    ├── Machine Profile / Capability Model
    ├── Job Setup Resolver
    ├── Guided Setup / Workflow Engine
    ├── SBP Parser/Interpreter
    ├── ExecutionPlan
    ├── Job Execution Engine
    ├── Safety/Preflight
    ├── Journal
    ├── Recovery Planner
    └── Time Estimator
            ↓
       V2xx Driver
            ↓
       ShopBot Controller
```

The UI must not become the source of truth for execution.

A UI crash should ideally not imply a machine-control crash.

Use `$fabsbp-architecture` for structural decisions.

---

# 5. State model requirement

Keep these state domains conceptually separate:

```text
ProgramState
ControllerState
MachineState
JobSetupState
ExecutionState
```

Use `$fabsbp-architecture`.

## ProgramState

Logical state required by SBP interpretation.

## ControllerState

What the V2xx actually reports.

## MachineState

What FabSBP can physically trust about the machine.

## JobSetupState

Whether the current job's declared setup requirements have been established and remain trusted: homing state where required, XY work-origin trust, Z-reference trust, tool/fixture checks, and other profile-driven prerequisites.

`JobSetupState` must reference physical trust from `MachineState`; it must not fabricate readiness merely because a workflow checkbox was completed.

## ExecutionState

Where the running job is within the compiled plan.

Do not pretend a known ProgramState means the physical MachineState is known.

After power loss or uncontrolled movement, physical position/work-zero trust may be lost even if the program file and journal are intact.

---

# 5A. FabCAM / FabSBP responsibility boundary

FabCAM and FabSBP are separate products with optional interoperability. Preserve this boundary:

> **FabCAM describes what the job requires. FabSBP establishes the required machine state and executes the job.**

A durable shorthand is:

> **FabCAM may declare a work zero. FabSBP may establish that work zero physically.**

FabCAM may define job intent such as:

- stock and geometry,
- tool and machining operations,
- XY work-origin intent,
- Z-reference intent,
- required machine capabilities,
- setup requirements useful to an operator/controller application.

FabSBP owns machine-execution concerns such as:

- homing,
- controller connection,
- jogging,
- physical XY registration,
- physical Z touch-off/probing,
- zero establishment,
- live machine state,
- safety checks,
- spindle/output/accessory control,
- pre-job and post-job workflow execution,
- run/pause/resume/abort/recovery.

Do not turn FabSBP into a second CAM editor. Do not require FabCAM in order to run an ordinary `.sbp` job.

XY work origin and Z reference are distinct concepts. A job may legitimately use, for example:

```text
XY origin = stock bottom-left
Z reference = spoilboard surface
```

or:

```text
XY origin = fixed fixture registration point
Z reference = stock top
```

Do not collapse these into a single opaque "zero" concept.

---

# 5B. Reusable Machine Profile architecture

`MachineProfile` is a first-class architectural concept. It should be configured carefully once, versioned, validated progressively, and reused across jobs.

Conceptually separate at least:

```text
MachineProfile
├── Capabilities
│   ├── controller / protocol / dialect
│   ├── working envelope XYZ
│   ├── motion/feed limits
│   ├── spindle capabilities and limits
│   ├── supported coordinate/work-zero capabilities
│   └── telemetry/runtime-control capabilities
│
├── Workshop setup
│   ├── homing configuration
│   ├── fixed stops / registration locations
│   ├── probe / touch plate
│   ├── known fixtures where appropriate
│   ├── park position
│   └── accessories / I/O
│
└── Workflow
    ├── guided-setup policy
    ├── default pre-job actions
    ├── default post-job actions
    ├── zeroing strategy
    └── safety checks
```

Do not put controller-specific execution details into the portable CAM-facing subset if FabCAM does not need them.

The future profile lifecycle should distinguish states such as:

```text
Draft
Configured
Software validated
Physically validated
```

Never claim physical validation without an actual human-supervised hardware protocol.

Per-job overrides should be exceptional. Normal jobs should use machine-profile defaults and expose overrides through progressive disclosure.

---

# 5C. Guided setup and pre/post workflow model

FabSBP should eventually guide the operator from machine readiness through job completion. Guided setup should be the default fablab-oriented experience, while experienced operators may skip/reduce steps that are already proven satisfied.

A conceptual job flow is:

```text
Load job
  ↓
Resolve job requirements + machine profile
  ↓
Home / establish trusted machine coordinates if required
  ↓
Establish or verify XY work origin
  ↓
Establish or verify Z reference
  ↓
Verify tool / fixtures / required accessories
  ↓
Run structured pre-job actions
  ↓
Execute job
  ↓
Run structured post-job actions
  ↓
Completion / park / journal
```

Common workflow actions should be structured, typed actions rather than opaque scripts. Examples include:

- Home machine,
- verify/establish XY zero,
- probe/touch off Z,
- verify tool,
- confirm fixtures,
- start/stop dust extraction,
- start/stop spindle where authorized,
- safe retract,
- move to park,
- operator confirmation.

Advanced raw OpenSBP pre/post snippets may be supported later, but:

- they are advanced configuration, not the default UX,
- they must not bypass interpreter/preflight/safety policy,
- they must carry explicit authority requirements,
- they must be journaled when executed.

A zero-setting command must never be emitted merely because a job declares an origin. Physical zero establishment depends on trusted machine position and an explicit setup action.

---

# 5D. Optional FabCAM interoperability

Plan a small, versioned interoperability contract without hidden repository coupling.

A future FabCAM-produced job may provide `Job Setup Metadata` describing requirements such as:

```text
expected machine / capabilities
stock dimensions
XY origin intent
Z reference intent
tool identity where useful
setup requirements
```

Do not freeze the transport/file format before the dedicated interoperability milestone. It may eventually be a sidecar, embedded metadata, or another explicit versioned mechanism.

FabSBP behavior must remain graceful when metadata is absent:

```text
No setup metadata available
→ Machine already prepared
   OR
→ Guide me through generic setup
```

Interoperability enhances the workflow; it must not become a dependency for loading and executing ordinary OpenSBP files.

---

# 6. SBP execution model

Do not make "current source line" the canonical execution state.

Preferred conceptual flow:

```text
job.sbp
   ↓
Parser
   ↓
Interpreter / semantic analysis
   ↓
ExecutionPlan
   ↓
Job Runner
```

Each semantic execution event should retain source mapping.

Conceptually:

```text
source line 412
    ↓
event E001829
event E001830
```

The exact event model must be designed after OpenSBP analysis.

Use `$sbp-interpreter`.

Unknown or unsupported commands must be explicit.

Do not silently ignore a command if doing so could change machine behavior.

---

# 7. Recovery architecture

Use `$recovery-journal`.

Recovery is a first-class architectural requirement from the beginning.

Do not postpone it until after job execution is implemented.

The eventual system should be able to produce:

```text
RecoveryPlan
```

rather than directly jumping to a line.

A recovery plan may need to:

- restore logical state,
- reconcile actual controller state,
- require operator confirmation,
- restore or verify work zero,
- verify tool,
- move to safe Z,
- move to a recovery entry point,
- start/verify spindle,
- perform controlled re-entry,
- intentionally re-cut a short overlap,
- continue the remaining events.

Persist job/source/plan hashes and relevant version identifiers.

---

# 8. Interactive pause, live control, and telemetry

Use:

```text
$interactive-runtime-control
$job-execution-engine
$machine-safety-validation
```

Programmed pauses must not become a useless locked state. Once the runtime can prove that the controller/machine is in an appropriate confirmed paused/held state, FabSBP should eventually permit explicitly authorized manual intervention such as jogging.

A pause must be modeled as a stateful workflow:

```text
RUNNING
  ↓
PAUSE_REQUESTED
  ↓
PAUSE_CONFIRMED
  ↓
MANUAL_INTERVENTION (optional)
  ↓
RESUME_PREPARATION
  ↓
RUNNING
```

If the operator moves the machine during pause, direct continuation is forbidden until the execution engine has restored or revalidated the required resume pose/context. All intervention actions must be journaled.

The project should also investigate and, if supported, provide:

- live feed override while a job is running,
- real controller/tool position telemetry,
- preview overlay of current tool position,
- machine zero/home marker,
- work-zero marker,
- executed vs remaining toolpath visualization.

Do not fabricate measured telemetry from planned motion. If UI interpolation is used, label it as such.

---

# 9. Critical protocol questions

During early V2xx research, one question has exceptional importance:

> Can the host determine which movement/event the V2xx has actually consumed or executed, as distinct from merely received or buffered?

Use:

```text
$v2xx-protocol-research
```

Do NOT assume:

```text
ACK == physically executed
```

without evidence.

The answer controls how exact recovery can be.

Also determine as early as possible:

- whether current axis/tool position can be queried continuously or polled,
- how a pause/hold is represented by the controller,
- whether buffered motion is drained, frozen, or otherwise managed during pause,
- how the host can know the machine is truly stationary,
- whether manual jogging is possible after a confirmed hold,
- whether the controller offers a dynamic feed override, its allowed range, and whether it affects already-buffered motion.

---

# 10. Job logging

Eventually persist an append-oriented durable execution journal.

Possible implementation:

```text
SQLite + WAL
```

but do not commit to this without architectural review.

Journal important events such as:

```text
JOB_LOADED
JOB_STARTED
CONTROLLER_CONNECTED
EVENT_QUEUED
EVENT_SENT
EVENT_ACKNOWLEDGED
EVENT_CONFIRMED
PAUSE_REQUESTED
PAUSED
RESUMED
ABORTED
CONTROLLER_LOST
JOB_COMPLETED
```

Only record event stages the system can actually distinguish.

Do not synchronously `fsync` every tiny motion if it compromises control streaming.

Use `$recovery-journal`.

---

# 11. Time and ETA

Use `$job-time-estimation`.

Do not calculate progress from:

```text
line_number / total_lines
```

Use the ExecutionPlan.

The implementation should evolve from simple duration estimates toward calibrated runtime ETA.

Timing must never alter motion semantics.

---

# 12. UI principles

Use:

```text
$professional-workshop-ui
$controller-ux-ui
```

`$professional-workshop-ui` defines the shared visual language: compact professional desktop density, contextual inspectors, restrained dark surfaces, small consistent icons, semantic color, progressive disclosure, and avoidance of SaaS/mobile/card-heavy aesthetics.

`$controller-ux-ui` adds machine-control, safety, and operator-workflow rules.

Eventually the UI should clearly expose:

- controller connection,
- machine lifecycle state,
- machine coordinates,
- work coordinates,
- position/work-zero trust,
- job state,
- progress,
- elapsed time,
- ETA,
- spindle/output state,
- warnings/alarms,
- pause/resume/stop,
- live feed override where supported,
- live tool position on preview where telemetry permits,
- machine zero/home and work-zero markers,
- clear distinction between executed and remaining path.

Do not begin by building two completely separate applications or divergent UI trees for beginners and experts. Prefer one coherent operator experience with:

```text
Guided setup: ON by default
Contextual inspector
Progressive disclosure
Expert / diagnostic details available on demand
```

The normal fablab workflow should use plain-language labels, contextual explanations, small consistent icons, and tooltips/help for CNC-specific controls. Expert/Diagnostic views may expose protocol, buffer, event, I/O, journal, recovery, raw workflow details, and advanced machine-code hooks.

Safety-critical state must remain visible regardless of disclosure level.

FabSBP should aim for a visually polished, coherent modern desktop UX, not merely a functional engineering panel. Machine-profile creation should use a guided one-time setup assistant rather than one enormous technical form; routine use should show a compact status/inspector view.

Do not begin major UX implementation before the machine/control architecture is proven, but document UX requirements early so architecture exposes the telemetry and state the UI will need.

---

# 13. GitHub initialization

FabSBP is a NEW repository, not a fork of ivaCAM.

Use:

```text
$github-upstream-workflow
```

During M0:

1. check:
   - `gh --version`,
   - `git --version`,
   - `gh auth status`.
2. determine the authenticated GitHub user.
3. initialize local Git if needed.
4. create a GitHub repository named:

```text
FabSBP
```

unless a repository with that name already exists and is suitable.
5. set `origin`.
6. create the initial development branch:

```text
research/v2xx-protocol
```

7. create the baseline project docs and skill structure.
8. commit and push the M0 baseline.

For M0 only, the user explicitly authorizes repository creation, commit, and push of the baseline.

Do not create releases or merge to the default branch automatically.

After M0, commits/pushes again require explicit user authorization unless the user later changes this policy.

---

# 14. Documentation

Use `$project-documentation`.

Create/adapt:

```text
docs/
├── README.md
├── ROADMAP.md
├── STATUS.md
├── DEVLOG.md
├── ARCHITECTURE.md
├── SAFETY.md
├── TESTING.md
├── hardware/
├── protocol/
├── sbp/
├── recovery/
├── machine-profiles/
├── setup/
├── interoperability/
└── adr/
```

Key documents:

## STATUS.md

Keep concise:

```text
Current milestone:
Last completed milestone:
Current branch:
Known-good commit:
Build status:
Test status:
Hardware authority level:
Known blockers:
Next action:
```

## DEVLOG.md

Chronological meaningful work.

## protocol/

Evidence-based protocol research.

Every important statement should be classifiable as:

```text
CONFIRMED
STRONGLY_INFERRED
HYPOTHESIS
UNKNOWN
```

## SAFETY.md

Record the current hardware authority level and gates required before increasing it.

## recovery/

Document:

- failure classes,
- state trust model,
- checkpoint strategy,
- recovery plan semantics.

---

# 15. Architectural decisions

Use ADRs for major decisions such as:

- process/daemon split,
- Rust async runtime choice if architecturally significant,
- UI/core IPC,
- protocol transport layer,
- ExecutionPlan/event representation,
- SBP parser architecture,
- persistence format,
- recovery checkpoint model,
- V2xx acknowledgement/execution semantics,
- MachineProfile schema and portable/shared subset,
- JobSetupState / setup-trust semantics,
- structured pre-job/post-job workflow representation,
- FabCAM interoperability / Job Setup Metadata contract,
- direct V2xx strategy vs fallback/retrofit decision.

Use `$fabsbp-architecture` and `$project-documentation`.

---

# 16. HARD STOP policy

Every milestone has a HARD STOP.

At the end of each milestone report:

## Milestone completed

## Findings

## Changes made

## Git state

```text
repository
branch
commit
working tree
```

## Validation

## Documentation

## Safety authority

State exactly what the software is currently allowed to do with hardware.

## Protocol confidence

List new facts and their confidence classification where relevant.

## Risks / unresolved issues

## Suggested next milestone

## Approval required

Finish:

> STOP — waiting for human approval before starting the next milestone.

Never start the next milestone automatically.

---

# M0 — Repository and research baseline

## Skills

Use:

```text
$github-upstream-workflow
$project-documentation
$fabsbp-architecture
$v2xx-protocol-research
$professional-workshop-ui
```

## Objective

Create the FabSBP project, documentation structure, initial architecture assumptions, and research plan.

NO hardware commands.

NO motion.

## Tasks

### M0.1 Repository

Create/reuse GitHub repo `FabSBP`.

Create branch:

```text
research/v2xx-protocol
```

Install/preserve `.agents/skills/`.

Ensure the canonical shared skill is present at:

```text
.agents/skills/professional-workshop-ui/
```

Do not rewrite it as a FabSBP-specific copy. FabSBP-specific interaction guidance belongs in `$controller-ux-ui`.

### M0.2 Initial architecture

Document the conceptual subsystem boundaries without prematurely implementing them. Include the FabCAM/FabSBP responsibility boundary, reusable MachineProfile concept, JobSetupState, guided-setup/pre/post workflow direction, and optional interoperability principle. Do not freeze detailed schemas prematurely.

### M0.3 Research inventory

Create a checklist for obtaining:

- exact ShopBot controller board model,
- firmware version,
- USB identifiers,
- driver identity,
- SB3 version,
- relevant host-side libraries,
- physical I/O notes.

### M0.4 Safety model

Define initial hardware authority:

```text
LEVEL 0 — OFFLINE ONLY
```

No live controller interaction.

### M0.5 Documentation baseline

Create all core docs.

### M0.6 Commit baseline

Commit and push the baseline to:

```text
research/v2xx-protocol
```

## Acceptance criteria

- repository exists,
- skills are present, including `$professional-workshop-ui`,
- docs baseline exists,
- initial architecture is documented,
- research plan exists,
- hardware authority remains LEVEL 0,
- no controller traffic has been generated.

## HARD STOP

---

# M1 — Static research and hardware identification

## Skills

Use:

```text
$v2xx-protocol-research
$project-documentation
$machine-safety-validation
```

## Objective

Identify the actual hardware/software environment without sending controller commands.

Hardware authority:

```text
LEVEL 0 — OFFLINE/PASSIVE ONLY
```

## Tasks

Collect and document:

- controller board identification,
- firmware if visible without active query,
- PC/OS,
- SB3 version,
- USB device identity,
- drivers,
- ShopBot configuration,
- public protocol/controller documentation,
- relevant ShopBot/FabMo open-source projects.

Inspect static host-side binaries/libraries/config where legally appropriate.

No motion.

No output toggles.

No active controller commands.

## Deliverable

Create:

```text
docs/hardware/SHOPBOT_2011.md
docs/protocol/V2XX_RESEARCH.md
```

and an explicit unanswered-question list.

## HARD STOP

---

# M2 — Passive communication observation

## Skills

Use:

```text
$v2xx-protocol-research
$machine-safety-validation
$project-documentation
```

## Objective

Observe known-good SB3 ↔ controller communication without replacing SB3 as the sender.

Hardware authority:

```text
LEVEL 1 — PASSIVE OBSERVATION
```

Possible techniques may include:

- USB/serial capture,
- process/library observation,
- logs,
- safe packet analysis.

The human operator controls SB3.

Capture selected known actions.

Begin with non-motion actions where possible.

Motion observations may occur only as ordinary supervised SB3 use; FabSBP itself must not send them.

## Critical outputs

Document:

- transport,
- framing,
- message boundaries,
- sequence/ACK behavior,
- flow control,
- observed status traffic,
- buffer clues,
- position/status telemetry clues,
- pause/hold behavior,
- feed-override behavior if observable.

Classify every finding by confidence.

## HARD STOP

---

# M3 — Protocol replay harness and fake controller

## Skills

Use:

```text
$v2xx-protocol-research
$v2xx-controller-driver
$machine-safety-validation
$project-documentation
```

## Objective

Build software tooling without live control.

Hardware authority:

```text
LEVEL 1 — PASSIVE ONLY
```

Implement:

- protocol capture parser where feasible,
- recorded-session fixtures,
- fake/mock V2xx endpoint,
- transport abstraction,
- deterministic driver tests.

No live commands from FabSBP to the machine.

## Acceptance

Driver parsing/state handling can be tested against captures without hardware.

## HARD STOP

---

# M4 — Read-only live controller connection

## Skills

Use:

```text
$v2xx-controller-driver
$v2xx-protocol-research
$machine-safety-validation
$project-documentation
```

## Objective

Connect FabSBP to the controller only for operations demonstrated to be read-only and safe.

Hardware authority:

```text
LEVEL 2 — READ-ONLY LIVE
```

Possible targets only if research supports them:

- identify controller,
- firmware query,
- controller status,
- digital inputs,
- position/status queries.

Do not assume these capabilities exist.

No motion.

No output writes.

## Gate

Every outbound query must be documented as read-only with evidence before use.

## HARD STOP

---

# M5 — OpenSBP parser and ExecutionPlan

## Skills

Use:

```text
$sbp-interpreter
$fabsbp-architecture
$recovery-journal
$job-time-estimation
$project-documentation
```

## Objective

Implement the SBP language frontend offline.

Hardware authority remains:

```text
LEVEL 2 — READ-ONLY LIVE
```

but this milestone should not need hardware.

Implement initial support for the subset needed by real lab files.

Requirements:

- parser,
- semantic events,
- source mapping,
- ProgramState,
- variables/modal state needed by supported commands,
- unsupported-command reporting,
- deterministic ExecutionPlan.

Design recovery requirements now.

Do not implement machine execution from these events yet.

## Acceptance

Real representative `.sbp` files can be parsed into reviewable execution plans.

## HARD STOP

---

# M6 — Job journal, checkpoints and recovery model

## Skills

Use:

```text
$recovery-journal
$fabsbp-architecture
$sbp-interpreter
$project-documentation
```

## Objective

Build recovery infrastructure before motion execution.

Implement offline:

- durable job identity,
- source hash,
- plan hash/version,
- event lifecycle model,
- checkpoint representation,
- ProgramState snapshot/replay,
- failure-class model,
- RecoveryPlan data structure.

Choose persistence through an ADR.

No live movement.

## Acceptance

Given a synthetic interruption at event N, the system can reconstruct logical state and produce a reviewable recovery proposal without sending it.

## HARD STOP

---

# M7 — Time estimator and timeline

## Skills

Use:

```text
$job-time-estimation
$sbp-interpreter
$project-documentation
```

## Objective

Implement offline job timing and progress semantics.

Start with a documented approximate model.

Expose:

- total estimated duration,
- per-event/operation timing,
- timeline,
- progress function from confirmed event index,
- remaining planned duration.

No hardware motion.

## HARD STOP

---

# M7A — Machine Profile and Job Setup contracts (offline)

## Skills

Use:

```text
$fabsbp-architecture
$machine-safety-validation
$controller-ux-ui
$professional-workshop-ui
$project-documentation
```

## Objective

Define and implement the software-only foundations for reusable machine configuration and job setup without issuing hardware commands.

Hardware authority remains:

```text
LEVEL 2 — READ-ONLY LIVE
```

but this milestone should not require live controller access.

Design and validate:

- versioned `MachineProfile`,
- separation of portable capabilities from FabSBP-specific controller/workshop configuration,
- stable machine/profile identity,
- profile lifecycle status without false physical-validation claims,
- `JobSetupRequirements`,
- `JobSetupState`,
- explicit XY-origin vs Z-reference concepts,
- per-job override model,
- setup trust/invalidation rules,
- structured action model for future pre/post workflows.

Create offline fixture profiles including a representative:

```text
ShopBot PRS — Sorbonne
```

using only confirmed or explicitly placeholder values. Do not invent machine limits, probe configuration, I/O, or homing semantics.

Do not execute zeroing, homing, probing, outputs, or motion.

## Acceptance

- profile round-trip is deterministic,
- invalid/unsupported configuration is explicit,
- XY and Z setup requirements remain separate,
- setup readiness cannot become trusted without appropriate evidence/state,
- per-job overrides do not mutate the base machine profile,
- no hardware authority is broadened.

## HARD STOP

---

# M8 — Controller state machine and execution engine against fake hardware

## Skills

Use:

```text
$job-execution-engine
$v2xx-controller-driver
$recovery-journal
$interactive-runtime-control
$machine-safety-validation
$fabsbp-architecture
$project-documentation
```

## Objective

Implement the complete execution lifecycle against the fake controller only, consuming the MachineProfile and JobSetup contracts rather than hard-coded machine assumptions.

Hardware authority remains:

```text
LEVEL 2 — READ-ONLY LIVE
```

Test:

- load,
- resolve machine profile,
- resolve job setup requirements,
- setup-ready / setup-not-ready gates,
- setup invalidation when trusted coordinates or configuration change,
- preflight,
- run,
- buffering,
- ACK distinctions,
- pause request,
- pause completion,
- manual-intervention session,
- jog-away/resume-plan simulation,
- runtime feed override simulation,
- live-position telemetry propagation,
- resume,
- abort,
- disconnect,
- crash/restart,
- journal reconciliation.

Inject failures aggressively.

## HARD STOP

---

# M9 — Operator UI foundation

## Skills

Use:

```text
$professional-workshop-ui
$controller-ux-ui
$job-execution-engine
$job-time-estimation
$interactive-runtime-control
$recovery-journal
$project-documentation
```

## Objective

Build the first serious, non-throwaway operator UI against fake/read-only backends. Establish the visual and interaction design foundation that later live-control milestones will extend.

Use `$professional-workshop-ui` as the shared visual-language foundation rather than inventing a second local design system. Extend it only where machine-control UX requires domain-specific patterns. Reuse established accessible components where practical rather than inventing inconsistent one-off controls.

Display:

- connection,
- machine/controller state,
- machine/work coordinates if available,
- loaded job,
- preview with simulated/current tool position,
- machine zero/home marker,
- work-zero marker,
- executed vs remaining path,
- elapsed,
- remaining,
- progress,
- event/source diagnostics,
- warnings,
- recovery simulation,
- feed-override UI wired to fake backend only,
- programmed-pause/manual-intervention UI wired to fake backend only,
- machine-profile status and selection,
- compact machine-profile inspector,
- first-time machine-profile setup wizard against offline/fake data,
- setup-readiness summary,
- guided-setup presentation with progressive disclosure,
- expert/diagnostic panels on demand rather than a fully separate UI tree,
- contextual help/tooltips for ambiguous CNC controls.

Do not add live motion controls yet.

UX acceptance should include a deliberate review of visual hierarchy, terminology, accessibility, consistency, contextual help, and visual quality—not only functional wiring.

Document the UX architecture and major operator workflows so subsequent milestones do not redesign interaction patterns ad hoc.

## HARD STOP

---

# M9A — Guided setup and pre/post workflow engine against fake hardware

## Skills

Use:

```text
$professional-workshop-ui
$controller-ux-ui
$fabsbp-architecture
$job-execution-engine
$interactive-runtime-control
$machine-safety-validation
$recovery-journal
$project-documentation
```

## Objective

Implement the complete guided machine-setup experience and structured pre/post workflow engine against fake/offline backends only.

Hardware authority remains:

```text
LEVEL 2 — READ-ONLY LIVE
```

No motion or output writes are introduced.

Implement and test structured workflow semantics for actions such as:

- require/verify homing,
- require/verify XY origin,
- require/verify Z reference,
- operator confirmation,
- verify tool / fixtures,
- safe-retract intent,
- park intent,
- accessory/spindle intent represented but not authorized live.

Build the profile editor so common steps are configured visually and reorderable where safe. Raw custom OpenSBP hooks may be represented as an advanced type but must remain disabled/unexecutable until a later safety-qualified milestone.

The UI should support:

```text
JOB SETUP
✓ Machine homed
✓ XY reference
○ Z reference
○ Tool/fixture checks

[ Continue setup ]
```

Guided setup should be the default. Expert users may mark already-proven steps satisfied only when the underlying state/trust model permits it.

Every setup/workflow transition that affects readiness must be journalable.

## Acceptance

- one coherent UI works for guided and expert workflows through progressive disclosure,
- setup steps derive from profile + job requirements,
- physical readiness is never fabricated by UI state alone,
- pre/post actions have explicit authority requirements,
- raw code cannot bypass the execution/safety architecture,
- fake-backend workflows are deterministic and recoverable.

## HARD STOP

---

# M9B — FabCAM interoperability contract (offline)

## Skills

Use:

```text
$fabsbp-architecture
$sbp-interpreter
$machine-safety-validation
$controller-ux-ui
$professional-workshop-ui
$project-documentation
```

## Objective

Design and implement the first versioned, optional Job Setup Metadata contract that FabSBP can consume from FabCAM or another producer.

This milestone is software-only and must not require FabCAM at runtime.

Define only metadata necessary to improve setup, such as:

- job identity/linkage,
- expected machine/profile or capability constraints,
- stock dimensions where useful,
- XY work-origin intent,
- Z-reference intent,
- tool identity where useful,
- setup requirements.

Do not embed private FabCAM project state or make FabSBP parse the FabCAM project model.

Requirements:

- explicit schema/versioning,
- graceful unknown-field/version behavior,
- no implicit execution authority,
- metadata never proves physical setup state,
- ordinary `.sbp` remains usable without metadata,
- absent metadata offers generic guided setup or "machine already prepared" flow,
- metadata must not silently override the active machine profile.

The exact packaging (sidecar, embedded, bundle, etc.) must be chosen through an ADR based on portability and standalone use.

## HARD STOP

---

# M10 — Benign live I/O experiments

## Skills

Use:

```text
$v2xx-controller-driver
$machine-safety-validation
$project-documentation
```

## Objective

Only if protocol confidence is high enough, test specifically approved non-motion interactions.

Hardware authority:

```text
LEVEL 3 — CONTROLLED NON-MOTION WRITE
```

Examples must be individually approved and physically safe.

Do NOT toggle spindle unless explicitly authorized.

Do NOT move axes.

## HARD STOP

---

# M11 — First constrained axis motion

## Skills

Use:

```text
$v2xx-controller-driver
$job-execution-engine
$machine-safety-validation
$project-documentation
```

## Objective

First FabSBP-generated motion.

Hardware authority:

```text
LEVEL 4 — CONSTRAINED MOTION
```

Use a dedicated human-supervised protocol.

Initial movement should be deliberately tiny and slow.

Example scope:

```text
single axis
1 mm
low speed
no spindle
```

but the exact test must be approved after protocol findings.

Validate:

- direction,
- distance,
- stop behavior,
- acknowledgements,
- controller state,
- journal behavior.

## HARD STOP

---

# M12 — Jogging, controlled multi-axis motion and zeroing foundation

## Skills

Use:

```text
$v2xx-controller-driver
$job-execution-engine
$machine-safety-validation
$professional-workshop-ui
$controller-ux-ui
$interactive-runtime-control
$project-documentation
```

## Objective

Implement safe jogging and basic positioning.

Hardware authority:

```text
LEVEL 5 — MANUAL MOTION
```

Add:

- jog controls,
- speed limits,
- coordinate display,
- controlled stop,
- machine state visibility,
- live tool-position update on preview if telemetry is available,
- explicit machine-home / machine-zero visualization where supported,
- profile-driven, human-supervised work-zero establishment foundations,
- separate XY-origin and Z-reference workflows when evidence supports the required commands.

Do not automatically set a zero merely because the loaded job declares one. A live zero-setting action requires trusted position/context, explicit operator intent, and the appropriate safety authority.

No autonomous SBP job streaming yet.

## HARD STOP

---

# M13 — Stream a non-cutting ExecutionPlan

## Skills

Use:

```text
$job-execution-engine
$v2xx-controller-driver
$sbp-interpreter
$recovery-journal
$job-time-estimation
$interactive-runtime-control
$machine-safety-validation
$project-documentation
```

## Objective

Execute a tiny validated job with no spindle/cutting.

Hardware authority:

```text
LEVEL 6 — AUTOMATED NON-CUTTING JOB
```

Validate:

- queue behavior,
- plan/event mapping,
- progress,
- ETA,
- journal,
- machine-profile compatibility,
- guided setup readiness gate,
- safe structured pre-job actions authorized at the current hardware level,
- live preview position tracking,
- feed override on a non-cutting job if protocol support has been validated,
- pause,
- abort,
- disconnect handling,
- safe structured post-job completion actions authorized at the current hardware level.

Raw custom pre/post OpenSBP remains disabled unless separately safety-qualified.

## HARD STOP

---

# M14 — Recovery validation without cutting

## Skills

Use:

```text
$recovery-journal
$job-execution-engine
$v2xx-controller-driver
$machine-safety-validation
$controller-ux-ui
$interactive-runtime-control
$project-documentation
```

## Objective

Test recovery deliberately under safe non-cutting conditions.

Scenarios:

- UI restart,
- daemon restart if safe,
- USB interruption,
- controlled controller reconnection,
- stale journal,
- source-file modification,
- position trusted/untrusted cases,
- programmed pause → confirmed pause → manual jog → resume preparation,
- programmed pause with no movement → direct resume,
- work-zero change during pause and required revalidation,
- loss of homing/work-zero/Z-reference trust and guided re-establishment,
- machine-profile change while a job/recovery exists,
- setup-metadata mismatch or absence,
- feed override persistence/reset behavior.

Do not fabricate an "exact resume" capability if protocol evidence cannot support it.

Validate both:

```text
Fast Resume
```

and:

```text
Guided Recovery
```

where appropriate.

## HARD STOP

---

# M15 — Spindle/output integration

## Skills

Use:

```text
$v2xx-controller-driver
$job-execution-engine
$machine-safety-validation
$project-documentation
```

## Objective

Integrate hazardous outputs only after motion execution is proven.

Hardware authority:

```text
LEVEL 7 — SPINDLE/OUTPUT CONTROL
```

Require explicit human-supervised procedure.

Validate start/stop/failure states.

Integrate spindle/accessory actions into the structured machine-profile pre/post workflow only after each relevant live action has been individually authorized and validated. A configured workflow entry must never grant hardware authority by itself.

## HARD STOP

---

# M16 — First sacrificial cutting job

## Skills

Use:

```text
$machine-safety-validation
$job-execution-engine
$recovery-journal
$job-time-estimation
$professional-workshop-ui
$controller-ux-ui
$interactive-runtime-control
$project-documentation
```

## Objective

Execute the first small cutting job on sacrificial material.

Hardware authority:

```text
LEVEL 8 — CONTROLLED CUTTING
```

Use:

- known tool,
- known SBP file,
- conservative feeds,
- simple geometry,
- human supervision.

Validate:

- dimensions,
- depth,
- progression,
- ETA,
- logs,
- normal completion,
- controlled pause/resume.

Do not deliberately induce a dangerous crash while cutting.

## HARD STOP

---

# M17 — Production-readiness campaign

This is not a single successful job.

Define a broader validation matrix covering:

- representative files,
- long jobs,
- pauses,
- tool changes where supported,
- controller reconnect behavior,
- UI restarts,
- power-loss guided recovery,
- malformed files,
- unsupported commands,
- limits,
- alarms,
- logging retention,
- multiple machine-profile states/revisions,
- guided setup from unprepared machine to ready state,
- XY origin and Z-reference establishment/invalidations,
- structured pre/post workflows,
- standalone `.sbp` with no FabCAM metadata,
- FabCAM metadata present/absent/mismatched/unsupported version,
- profile backup/restore and validation status handling.

Production readiness requires explicit acceptance criteria and documented residual risks.

---

# 17. Fallback decision gates

At several milestones, explicitly evaluate whether direct V2xx control remains viable.

Possible outcomes:

```text
A — V2xx protocol is sufficiently understood; continue.
B — partial support is feasible but exact recovery is limited.
C — protocol is unsuitable; consider SB3-backed adapter.
D — direct control is impractical; evaluate controller retrofit.
```

Do not continue indefinitely with reverse engineering if evidence shows the architecture cannot meet core requirements.

Document fallback decisions with ADRs.

---

# 18. Start now

Begin **M0 only**.

Use:

```text
$github-upstream-workflow
$project-documentation
$fabsbp-architecture
$v2xx-protocol-research
$professional-workshop-ui
```

Create/reuse the GitHub repository `FabSBP`.

Create the branch:

```text
research/v2xx-protocol
```

Install/preserve the repo-local skills, including the shared `$professional-workshop-ui` skill.
Treat `$professional-workshop-ui` as the canonical cross-application visual-language skill and `$controller-ux-ui` as the FabSBP-specific UX layer.

Create the documentation baseline and research plan, including the new MachineProfile / guided-setup / FabCAM-interoperability design direction without implementing it.

Do NOT communicate with the ShopBot controller.

Do NOT send USB/serial commands.

Do NOT move hardware.

Commit and push the M0 baseline, report the exact commit SHA, then:

> STOP — waiting for human approval before starting M1.
