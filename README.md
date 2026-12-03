# FabSBP

Repo-local Codex skills and a master project prompt for **FabSBP**, a modern open-source ShopBot controller application written primarily in Rust.

**Status:** autonomous macOS ShopBot V2xx controller and OpenSBP (`.sbp`) runner validated up to **`M13` (`LEVEL 6 — AUTOMATED NON-CUTTING JOB`, `OUT == 0x00`)** on real ShopBot PRS hardware, backed by a 7-crate isolated Rust workspace (`fabsbp-daemon` + `fabsbp-protocol` + `fabsbp-sbp` + `fabsbp-journal` + `fabsbp-profile` + `fabsbp-core` + `fabsbp-cli`) and a Tauri v2 / Svelte 5 / Three.js desktop UI (`ui/`). See [STATUS.md](STATUS.md) for the verified state and [ROADMAP.md](ROADMAP.md) for the active roadmap items across the 21 planned milestones.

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

Hardware authority is unlocked strictly milestone by milestone (`LEVEL 0` → `LEVEL 8`) after supervised workshop validation. Spindle/output activation (`LEVEL 7`, `M15`) and cutting (`LEVEL 8`, `M16`–`M17`) remain locked until `M14` recovery validation and explicit operator authorization.

## Run and develop

Requires Rust `1.88+` (`rustc` / `cargo` / `clippy` / `rustfmt`), Node.js `22+` (`npm`, required by Vite 8 / `@sveltejs/vite-plugin-svelte` 7) for `ui/`, and FabBoard for roadmap checks.

From the project root:

```sh
cargo fmt --all -- --check
cargo fmt --manifest-path ui/src-tauri/Cargo.toml -- --check
cargo check --workspace
cargo check --manifest-path ui/src-tauri/Cargo.toml
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p fabsbp-cli -- info
cargo run -p fabsbp-cli -- profile validate profiles/shopbot-prs-atelier.toml
cargo run -p fabsbp-cli -- sbp inspect tests/fixtures/sbp/synthetic/01-contour-metrique.sbp
```

Desktop UI (`ui/`, local IPC v2 with isolated `fabsbp-daemon`):

```sh
# 1. Build the isolated headless daemon binary first (from repo root):
cargo build -p fabsbp-daemon

# 2. Check, build, or launch the native macOS Tauri v2 desktop app:
cd ui
npm ci
npm run check
npm run build
npm run tauri dev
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
| `docs/SAFETY.md` | Hardware authority scale (currently validated up to `LEVEL 6 — AUTOMATED NON-CUTTING JOB`, `OUT == 0x00`) and workshop safety gates |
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
