# FabSBP

Repo-local Codex skills and a master project prompt for **FabSBP**, a modern open-source ShopBot controller application written primarily in Rust.

**Status:** offline Rust workspace and `M1` static research in progress (`LEVEL 0 — OFFLINE / PASSIVE ONLY`, no UI or hardware driver yet). See [STATUS.md](STATUS.md) for the verified state and [ROADMAP.md](ROADMAP.md) for the 26 active roadmap items across the 21 planned milestones.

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

Requires Rust `1.80+` (`rustc` / `cargo` / `clippy` / `rustfmt`) and FabBoard for roadmap checks. There is no desktop UI (`package.json`) or live V2xx hardware connection yet (`LEVEL 0 — OFFLINE / PASSIVE ONLY`).

From the project root:

```sh
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p fabsbp-cli -- info
cargo run -p fabsbp-cli -- profile validate profiles/shopbot-prs-atelier.toml
cargo run -p fabsbp-cli -- sbp inspect tests/fixtures/sbp/synthetic/01-contour-metrique.sbp
```

Documentation and roadmap checks:

```sh
fabboard show . --json
fabboard action list
fabboard roadmap lint
fabboard doctor .
```

`fabboard roadmap render` regenerates `ROADMAP.md` after manual edits to `roadmap/`.

## Project documents

| Path | Role |
| --- | --- |
| `FABSBP_MASTER_PROMPT_v1.2.md` | Adopted product scope and hardware-authority milestones |
| `FABSBP_MASTER_PROMPT.md` | Earlier project prompt, retained as a historical reference |
| `AGENTS.md`, `CLAUDE.md` | Shared agent instructions and Claude entry point |
| `STATUS.md` | Current verified state |
| `DEVLOG.md` | Chronological session and milestone log |
| `roadmap/`, `ROADMAP.md` | FabBoard records and generated roadmap |
| `docs/ARCHITECTURE.md` | Conceptual subsystem boundaries, 5 state domains, and workflow model |
| `docs/SAFETY.md` | Hardware authority scale (currently `LEVEL 0 — OFFLINE ONLY`) and workshop safety gates |
| `docs/TESTING.md` | Graduated validation strategy and evidence classification |
| `docs/protocol/RESEARCH_PLAN.md` | `M1`–`M2` hardware/protocol inventory checklist and 6 critical V2xx questions |
| `docs/hardware/`, `docs/adr/`, `docs/recovery/` | Reference directories for upcoming hardware notes, ADRs, and recovery design |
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

Dual-licensed under `MIT OR Apache-2.0`: see [LICENSE-MIT](LICENSE-MIT) and [LICENSE-APACHE](LICENSE-APACHE). The bundled Hairline tooling is MIT-licensed (© Lucas Marques).
