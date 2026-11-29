# Ergonomic & Cognitive Safety Rules for FabSBP

Machine-control UX must feel calm, clear, and pleasant during routine setup while eliminating classic workshop UI traps under stress.

## 1. Asymmetry of action: instant stop vs deliberate start

- **Stopping must have zero friction:**
  - `Pause` (feed hold) and `Stop / Abandon` stay pinned in a predictable, unobstructed zone whenever the controller is beyond read-only idle.
  - Give stop/pause controls generous hit targets (`>= 36–40 px` height, clear separation from routine buttons) even though property rows use the `28 px` `fab-design-system` density.
  - **Never** place `Pause` or `Stop / Abandon` inside a dropdown, overflow menu, collapsed section, or confirmation modal.
- **Starting motion or hazardous outputs requires deliberate readiness:**
  - `Run`, `Resume`, `Spindle VFD Start`, `Home XY`, and `Probe Z` are disabled with an explicit plain-language reason whenever `JobSetupState`, `MachineState`, or hardware authority forbids them.
  - When a motion-initiating action requires confirmation (e.g., `Probe Z` or `Guided Recovery` re-entry), co-locate the exact physical expectation right next to the trigger ("Descente lente Z à X mm/min jusqu'au contact de la platine — vérifier que la pince/platine est en place").

## 2. Keyboard, focus, and window-lifecycle safety (Tauri desktop)

Webviews introduce default browser behaviors that are hazardous around CNC machinery. Enforce all four rules:

1. **No accidental `Space` / `Enter` reactivation:** After clicking `Run`, `Resume`, `Zero`, or `Jog`, blur or manage button focus so pressing `Space` or `Enter` later cannot accidentally re-trigger a motion or zeroing command. If `Space` is bound globally during a job, it may ONLY trigger `Pause / Hold`, never `Run` or `Resume`.
2. **Focus isolation for text & numeric inputs:** Whenever focus is inside an `<input>`, `<textarea>`, `<select>`, editable field, modal dialog, or open menu/popover, **all machine-motion shortcuts are strictly suppressed**. Show a subtle indicator when jog keyboard mode is armed vs disarmed.
3. **Hold-to-jog & fail-stop on focus loss:** Continuous keyboard or pointer jogging must be strictly momentary (`pointerdown`/`keydown` starts bounded jog; `pointerup`, `pointercancel`, `keyup`, **`window.blur`**, document `visibilitychange`, modal open, or daemon IPC heartbeat timeout **immediately commands a controlled stop**). Handle OS key-repeat (`event.repeat`) explicitly so repeats never queue extra motion segments.
4. **Native window drag discipline:** Custom Tauri titlebars/headers (`-webkit-app-region: drag`) must never overlap or steal pointer release events near `Pause`, `Stop`, or `Jog` controls.

## 3. Safe numeric entry & tabular readouts

- **Never stream live keystrokes to hardware:** Typing `1`, `0`, `0` into a feed, speed, step, or offset field must never emit intermediate `1` or `10` commands. Require explicit commit (`Enter` or dedicated apply button) and validate against `MachineProfile` bounds before sending; `Escape` reverts to the active value.
- **Jitter-free numbers (`tabular-nums`):** Apply `font-variant-numeric: tabular-nums` and fixed unit alignment to all X/Y/Z coordinates, spindle RPM, feed rates, overrides, percentages, and timers so digits never shift horizontally during live updates.
- **Explicit units & sign clarity:** Display units (`mm`, `mm/min`, `tr/min`, `%`) explicitly on every readout and input (`fab-design-system` Rule 10: internal model in `mm`, display toggle explicit). Make `+X / -X`, `+Y / -Y`, `+Z (haut) / -Z (bas)` spatially unmistakable on jog pads.

## 4. Calm-by-default hierarchy & truthful telemetry

- **Quiet nominal state:** Follow `fab-design-system` dark neutral surfaces in normal operation. Reserve saturated green for concise readiness indicators, amber for actionable caution/untrusted setup, and red strictly for faults, E-stop, blocking safety gates, and emergency/abort emphasis. If everything glows, nothing warns.
- **Measured vs estimated honesty:**
  - If tool position comes from live V2xx telemetry, label and render it as **measured**.
  - If tool position is interpolated from plan events, render it with a distinct visual treatment (e.g., hollow/dashed marker + explicit `"Position estimée (plan)"` badge/tooltip) — never masquerade interpolation as encoder/controller measurement.
- **Granular trust badges (never color alone):** Pair icon + short label + color for `MachineState` and `JobSetupState`:
  - `✓ Référencé (XY)` vs `⚠ Non référencé`,
  - `✓ Origine XY établie` vs `○ Origine XY à définir`,
  - `✓ Référence Z établie (dessus brut / martyr)` vs `⚠ Référence Z invalidée`.

## 5. Pleasant, low-friction setup & visual pedagogy

- **Friction audit before building (`ux-modern-expert`):** Before coding any setup wizard, profile screen, or recovery view, list the 3–5 likely operator confusions and eliminate blank-page forms using segmented switches, clickable radio cards with short consequences, and conditional disclosure.
- **Visual spatial disambiguation (`fab-technical-diagram`):** Use clean, theme-aware SVG technical diagrams in `comparison` or `process` mode where words alone invite mistakes:
  - XY origin placement (stock front-left corner vs fixed workshop stop),
  - Z reference surface (top of stock `Z = 0` vs spoilboard `Z = 0`),
  - Motorized Z touch-plate setup check before probing.
- **Empty & onboarding states (`fab-illustration-system`):** Use Hairline line figures only in their 6 permitted quiet slots (e.g., workspace empty before loading a `.sbp` file, first-launch profile welcome), paired with a clear `.sbp` dropzone/open action — never alongside an active toolpath or as a loading spinner.
