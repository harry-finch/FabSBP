# FabSBP Codex Project Pack

Repo-local Codex skills and a master project prompt for **FabSBP**, a modern open-source ShopBot controller application written primarily in Rust.

## Purpose

FabSBP is intentionally separate from the CAM project.

Its goals are to:

- communicate with the existing ShopBot V2xx controller,
- execute OpenSBP safely,
- provide a modern operator UI,
- expose accurate job progress and ETA,
- maintain durable execution logs,
- support robust crash/interruption recovery,
- preserve a clear boundary between software state and physically trusted machine state.

The project MUST begin with protocol and hardware research. No motion implementation should occur until explicitly unlocked by a later milestone.

## Install the skills

Copy `.agents/` into the root of the FabSBP repository.

## Included skills

- `fabsbp-architecture`
- `v2xx-protocol-research`
- `v2xx-controller-driver`
- `sbp-interpreter`
- `job-execution-engine`
- `recovery-journal`
- `job-time-estimation`
- `interactive-runtime-control`
- `machine-safety-validation`
- `controller-ux-ui`
- `github-upstream-workflow`
- `project-documentation`

The master prompt is in:

`FABSBP_MASTER_PROMPT.md`
