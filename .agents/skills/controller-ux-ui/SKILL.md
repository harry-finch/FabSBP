---
name: controller-ux-ui
description: Design, implement, or review FabSBP operator UX/UI for jogging, zeroing, job control, progress, recovery, alarms, diagnostics, ergonomic safety, and guided/expert modes.
---

# FabSBP operator UX/UI

Use for every screen, component, interaction, shortcut, or visual state in FabSBP.

## UI skill stack & precedence order

When combining UI skills in FabSBP, resolve any tension strictly in this order:

1. **`controller-ux-ui` + `interactive-runtime-control` + `machine-safety-validation` (Safety & machine truth win first)** — physical safety, truthful state/telemetry, stop/start asymmetry, keyboard/focus safety, and explicit numeric commit override generic web or desktop patterns.
2. **`fab-design-system` + `professional-workshop-ui` + `fab-illustration-system` (Fab family visual identity & desktop density)** — `fab-design-system` provides the authoritative Svelte 5 tokens (`app.css`), 3-column desktop anatomy, 28 px property controls, FR/EN i18n discipline, and 2 px `#38BDF8` identity strip; `fab-illustration-system` governs Hairline empty/onboarding figures.
3. **`ux-modern-expert` + `fab-technical-diagram` (Clarity, pleasant workflows & visual pedagogy)** — apply `ux-modern-expert`'s 4-step friction audit, typographic contrast, WCAG AA discipline, and guided wizard patterns (radio tiles, conditional disclosure, clean `.sbp` dropzone), and use `fab-technical-diagram` for unambiguous CNC diagrams (XY origin vs Z reference, axis directions, Z touch-plate).
4. **`svelte-core-bestpractices` + `tauri-v2` + `web-design-guidelines` (Technical craft)** — idiomatic Svelte 5 runes, zero compiler a11y warnings, 60 fps telemetry rendering, native Tauri v2 window/IPC behavior, and micro-interaction polish.

### Explicit overrides over generic skills

- **Override `ux-modern-expert` ("tuck destructive actions"):** `Pause` and `Stop / Abandon` are life-safety controls, NEVER hidden in menus, collapsed panels, or behind confirmation modals. Conversely, motion/spindle-initiating actions (`Start`, `Resume`, `Spindle VFD`, `Homing XY`, `Z-Probe`) require verified readiness and deliberate engagement.
- **Override `fab-design-system` Rule 7 ("live & undoable, no Apply button"):** Live updates and undo apply ONLY to offline inspection, preview, and profile editing. Physical machine commands are irreversible: numeric machine parameters (jog step/speed, feed override, work offsets) must NEVER fire on partial/debounced keystrokes; they require explicit commit and bounds checking.
- **Override `ux-modern-expert` SaaS row/page scrolling:** The operator driving workspace is a fixed-viewport desktop cockpit (no full-page vertical scroll hiding coordinates, alarms, or stop controls). Keep 28 px inspector density while giving active motion/stop controls generous, isolated hit targets (>= 36–40 px).

## Priority order

1. Machine state & trust comprehension,
2. Error & unintended-motion prevention,
3. Stop / pause immediacy & recovery clarity,
4. Pleasant, low-friction guided operator workflow,
5. Keyboard, focus & WCAG AA accessibility,
6. Fab-family visual consistency and polish.

## Always make visible when relevant

- Connection & daemon health state,
- Machine lifecycle state & active hardware authority level,
- Job state, current operation, elapsed & remaining time (`tabular-nums`),
- Machine coordinates and work coordinates (`tabular-nums`),
- Per-domain physical trust (`XY homed` vs `Z reference`, remembering that XY may have home switches while Z relies on touch-plate or manual zero),
- Spindle (VFD) and accessory/dust-extraction output state,
- Warnings/alarms with non-color-only indicators,
- Current tool/spindle position on the preview (explicitly distinguishing *measured* controller telemetry from *plan-interpolated* position),
- Machine zero/home and work-zero markers on the preview,
- Active feed override when running,
- Unobstructed `Pause` and `Stop / Abandon` controls whenever motion or outputs can occur.

## Coordinate & setup UX

Clearly distinguish:

- **Machine position** vs **Work position**,
- **Machine home (XY)** vs **XY work origin** (e.g., stock corner vs fixed stop) vs **Z reference** (e.g., stock top vs spoilboard, manual shim vs motorized Z-plate).

Never collapse XY and Z into a single "Zero" button or badge. Pair guided setup steps with concise `fab-technical-diagram` visuals where spatial ambiguity could cause a crash (such as spoilboard vs stock-top Z). Do not hide coordinate trust loss after a crash, E-stop, disconnect, or power loss.

## Job & runtime controls

Routine controls must be unmistakable (`Load`, `Setup`, `Jog`, `Zero XY / Zero Z`, `Run`, `Pause`, `Resume`, `Stop / Abandon`), and visually distinguish controlled software pause/stop from the physical E-stop.

A confirmed programmed pause is an active, useful operator state (`PAUSE REQUESTED → PAUSED → MANUAL INTERVENTION → RESUME PREPARATION → RUNNING`). If the operator jogs during pause, forbid naive direct continuation and present the required resume/re-entry verification clearly. Use `interactive-runtime-control`.

## Recovery UX

Communicate without jargon:

- Where the interruption occurred (plan progress & source context),
- What remains physically trusted vs unknown/invalidated,
- Recommended safe recovery entry point and overlap behavior,
- Explicit operator checks required before re-entry.

Default to guided safe recovery.

## Progressive disclosure (Guided by default, Expert on demand)

Maintain **one coherent application** rather than two separate UIs:

- **Default Guided / Operator layer:** calm dark surfaces, plain French wording (with complete English locale per `fab-design-system`), contextual explanations, informative tooltips (explaining purpose + physical consequence, never just repeating the label), and step-by-step setup readiness.
- **On-demand Expert / Diagnostic layer:** protocol/buffer state, event IDs & source spans, I/O monitor, journal & checkpoint inspector, and advanced profile workflow settings — without ever unlocking unauthorized raw hardware writes or hiding safety banners.

## References

Read both before designing or reviewing UI screens:

- [references/operator-interface.md](references/operator-interface.md) — dashboard questions, preview, progress, pause/intervention, and recovery presentation.
- [references/ergonomic-safety.md](references/ergonomic-safety.md) — stop/start asymmetry, keyboard & window-blur safety, numeric input rules, calm visual hierarchy, and wizard/diagram guidelines.
