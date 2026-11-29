---
name: fab-technical-diagram
description: >-
  Design, generate, review, and refine clear, technically accurate engineering
  illustrations for FabApps and fabrication workflows. Use for annotated CNC,
  machining, electronics, CAD, 3D-printing, laboratory, and mechanism diagrams;
  including hero, explainer, comparison, and process modes. Prioritizes correct
  geometry, labels, arrows, and legibility over decorative plausibility.
---

# Fab Technical Diagram — v0.1

Create **engineering illustrations that teach accurately and look intentional**. The visual language is inspired by contemporary annotated technical drawings: simplified orthographic/axonometric volumes, clean contours, restrained shading, colored movements/material flows, dimension lines, and typographic hierarchy.

This skill is **not** a generic image-prompt generator or a replacement for the application's UI design system. Its purpose is to produce coherent technical **visual content** for FabApps, while respecting each application's design tokens and UX requirements.

## Visual references (style only)

- `assets/reference-milling.jpg`: blue/gray milling tool with orange chip zones, plan/side views, grid background, measurements, arrows.
- `assets/reference-vortex.jpeg`: transparent cutaway, air-flow ribbons, minimal palette, external explanatory callouts.

**Important:** These references are for composition and graphic treatment only. Do not assume any dimensions, machining kinematics, chip thickness representation, force vectors, or fluid mechanics in them are correct. Never copy their wording or layout uncritically. See `references/style-guide.md`.

## Invocation

Ask: "Use `fab-technical-diagram` in `hero|explainer|comparison|process` mode for [subject]".

Infer sensible defaults if the brief is sufficiently clear. Ask the user only about decisions that fundamentally affect technical correctness, required deliverables, or irreversible integration choices. Otherwise declare assumptions and proceed.

## Four modes

| Mode | Primary purpose | Labels | Recommended output |
|------|-----------------|--------|--------------------|
| `hero` | Product introduction / feature discovery | 0–4 concise labels | Elegant, restrained illustration; high negative space |
| `explainer` | Explain mechanics, variables or spatial relationships | 4–12 labels, as needed | Orthographic views or cutaway; callouts and dimensions |
| `comparison` | Show meaningful alternatives or operating states | Shared labels; symmetric views | Consistent scale/angles; controlled highlighting |
| `process` | Explain ordered actions, flow or transformations | Step numbers and causal arrows | 3–6 stages; no hidden transitions |

If several modes apply, use one primary mode and optionally a secondary variant. **Do not place dense engineering explanations in a homepage hero.**

## Mandatory workflow

1. **Parse the brief.** Identify audience, engineering question, mode, object, perspective, mandatory symbols/labels, color constraints, destination (UI/documentation), dimensions and required format. Use `templates/diagram-brief.md` for complex subjects.
2. **Build the truth model before drawing.** State the physical mechanism, reference frames, what moves relative to what, dimensions, formulas, sign conventions, and what cannot be inferred. For machining, read `references/cnc-accuracy.md`. Distinguish established facts, assumptions and illustrative simplifications.
3. **Select the visual grammar.** Decide view type (orthographic, isometric, section, exploded), object hierarchy, line weights, color semantics, label budget and whitespace. Follow `references/style-guide.md`.
4. **Offer 2–3 substantially different compositions** only if the user requests exploration, if a hero is visually open-ended, or if an irreversible visual direction is at stake. Otherwise choose the best layout and implement directly.
5. **Produce the artifact.** Prioritize clean editable SVG for diagrams requiring accurate, revisable labels/dimensions, or use native vector/design tooling when available. For complex illustrations, a rendered image may be suitable as a concept, but **do not represent raster output as editable vector**. If an image-generation capability is available and the user explicitly requests a rendered image, use it for the actual artwork; a textual prompt alone is not an image.
6. **Validate technical meaning independently from aesthetics.** Check the object, arrows, labels, units, physical direction, geometry, proportions and formula relationships against the truth model. If technical proof is unavailable, identify the illustration as conceptual, not normative.
7. **Validate visual quality and integration.** See `references/quality-checklist.md`. Iterate to eliminate overlaps, clipping, unreadable labels, ambiguous arrows, aliasing, weak contrast and inconsistent stroke scales.
8. **Hand off.** Include files, output format, dimensions/aspect ratio, editable status, assumptions, technical points still requiring expert review, source references, and a short integration note.

## Visual and interaction constraints

- Technical accuracy and interpretability override beauty or symmetry.
- Geometry and perspective must be consistent across corresponding views; dimensions must attach to the actual referenced geometry.
- Use restrained, meaningful colors: neutral blue-gray for solids; accent orange for material removal or a primary phenomenon; blue for air/flow when applicable; green only for a distinct verified action/state. Make meanings explicit in legend when multiple channels exist.
- Never use color alone to convey meaning; pair with labels, patterns, arrows or position.
- Do not invent numerical measurements, process values, tolerances, safety thresholds, performance claims or formulas.
- Do not over-label. Use external callouts, avoid leader crossings, keep variables and units typographically consistent.
- For FabApps UIs, preserve application typography/theme/tokens; do not transplant the reference image's typography directly. See `references/style-guide.md`.
- Prefer high contrast and visually stable composition; support a light and dark treatment when the destination calls for it.
- If making SVG, keep text editable, groups semantically named, an accessible `<title>` and `<desc>`, and avoid unnecessary raster embedding. If the delivery is rendered, also provide text labels separately where precision/translation matters.
- Avoid requiring continuous animation for comprehension. If animated, include a usable still state and reduced-motion behavior.

## Integration with existing FabApps skills

Follow the project's own UX/UI/documentation/git skills first for app integration and repository conventions. This skill governs **illustration content and visual grammar**, not application architecture, component coding standards, or Git workflow. Do not overwrite the existing FabApps design system.

Suggested workflow: use this skill to define and validate the artwork; then a UI agent integrates the exported illustration at the right scale and theme. For Svelte/Tauri, an SVG asset or Svelte component can be appropriate depending on the required interaction.

## Output contract

For each finished diagram, deliver:

1. `intent`: one sentence saying what the viewer should understand.
2. `mode` and target (`hero`, `explainer`, `comparison`, `process`; app/screen/document).
3. `technical basis`: supported facts and any assumptions/simplifications.
4. `visual specification`: perspective, palette, dimensions, label budget.
5. `artifact`: actual editable SVG or rendered image, as requested; if not possible, say precisely what remains unproduced.
6. `QA`: correctness concerns and unresolved items; avoid blanket claims like "technically validated" without evidence.
7. `integration`: where and how to embed, whether text is localizable, light/dark/reduced-motion notes.

For a fast first concept, output a concise intent, annotated sketch/layout description and a draft artifact; mark it **concept** until technical review.

## Reference files

- `references/style-guide.md` — visual grammar, palette, hierarchy, views and hero treatment.
- `references/cnc-accuracy.md` — CNC terminology, reference frame, feed/speed equations, pitfalls.
- `references/quality-checklist.md` — technical, visual and delivery acceptance criteria.
- `templates/diagram-brief.md` — intake template for new work.
- `examples/fabspeed-chip-load-hero.md` — grounded starting brief for FabSpeed.

## Attribution and rights

Reference images supplied for this skill are used as **style references**, not a license to redistribute or trace their visual content. Check provenance/rights before redistributing a skill pack containing the reference images. If distribution rights are uncertain, omit `assets/` when publishing and keep only the abstract style rules. Respect image, icon, font and other third-party licenses.
