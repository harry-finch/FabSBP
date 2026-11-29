# FabSBP

Repo-local Codex skills and a master project prompt for **FabSBP**, a modern open-source ShopBot controller application written primarily in Rust.

**Status:** project definition only; no application code, build or runnable version exists yet. See [STATUS.md](STATUS.md) for the verified state and [ROADMAP.md](ROADMAP.md) for the 26 active roadmap items across the 21 planned milestones.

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

## Run and develop

There is no application to install or launch yet. Rust is the intended implementation language; Tauri with Svelte/TypeScript is a candidate UI stack, to be validated during architecture work. No `Cargo.toml`, `package.json`, application test command or local server exists.

The skills are already installed under `.agents/skills/`. Before contributing, read [AGENTS.md](AGENTS.md) and the reference prompt below. Current documentation checks, from the project root:

```sh
fabboard show . --json
fabboard action list
fabboard roadmap lint
fabboard doctor .
```

`fabboard roadmap render` regenerates `ROADMAP.md` after manual edits to `roadmap/`. FabBoard is required for these commands; no compiler or UI development server is needed for the present document-only state.

## Project documents

| Path | Role |
| --- | --- |
| `FABSBP_MASTER_PROMPT_v1.2.md` | Adopted product scope and hardware-authority milestones |
| `FABSBP_MASTER_PROMPT.md` | Earlier project prompt, retained as a historical reference |
| `AGENTS.md`, `CLAUDE.md` | Shared agent instructions and Claude entry point |
| `STATUS.md` | Current verified state |
| `roadmap/`, `ROADMAP.md` | FabBoard records and generated roadmap |
| `.agents/skills/` | Local project skills |
| `TREE.txt` | Historical inventory of the original project pack |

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
- `fab-design-system` and `professional-workshop-ui`
- `ux-modern-expert` and `web-design-guidelines`
- `fab-technical-diagram`
- `fab-illustration-system`, `hairline-create` and `hairline-adopt`
- `svelte-core-bestpractices` and `tauri-v2`
- `github-upstream-workflow`
- `project-documentation`
- `fab-roadmap`

The master prompt is in:

[`FABSBP_MASTER_PROMPT_v1.2.md`](FABSBP_MASTER_PROMPT_v1.2.md), adopted on 2026-11-29. Its final “Start now” section describes a future M0 session; it does not start that milestone during documentation maintenance. The earlier prompt remains available without taking precedence over v1.2.

## License

Dual-licensed under `MIT OR Apache-2.0` (selected on 2026-11-29; `LICENSE-MIT` and `LICENSE-APACHE` files to be added in `M0` / [R-001](roadmap/items/R-001-m0-socle-du-depot-et-plan-de-recherche.md)). The bundled Hairline tooling is MIT-licensed (© Lucas Marques).
