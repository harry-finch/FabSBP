# Example — FabSpeed homepage hero: chip load

## Intent

Within five seconds, a fablab user understands that the cutter rotates, the tool advances relative to the workpiece, and the teeth remove material in chips. Do not make the hero a textbook page.

## Proposed mode and layout

- **Mode:** `hero` (with optional separate `explainer` companion).
- **Format:** responsive SVG, landscape 16:9 as a starting layout; prepare an alternate 4:3 crop if needed.
- **Composition:** isometric/3-quarter view of a 2-flute end mill engaging a simple stock face, central-right placement; spare space left for the FabSpeed heading and CTA. Use technically consistent arrows for rotation and relative feed.
- **Palette:** blue-gray cutter, cool gray stock, orange material-removal arc/chip accent, dark navy contours; background follows app's current theme.
- **Hero labels:** maximum three, e.g. `Rotation n`, `Avance V_f`, `Matière enlevée`. Avoid unverified chip thickness labels in the hero. If `f_z` is shown, use a correctly defined feed-per-tooth indicator with an explicitly specified orientation and framing.
- **No numeric feed/speed recommendations** in the illustration.

## Companion explainer (optional)

Two orthographic views, top and side, accurately distinguish `D`, `a_p`, `a_e`, `n` and `V_f`; an additional small inset explains `f_z` and warns that local instantaneous chip thickness depends on engagement. Validate projection and arrows separately.

## Acceptance tests

- Tool visibly engages stock at its active cutting edge.
- Feed arrow represents the relative tool/stock motion and is correctly oriented.
- Rotation arrow is coherent with the chosen view.
- Accent color describes actual material removal, not arbitrary glowing surfaces.
- Labels are legible in the real application, no decorative pseudo-technical text.
- Concept does not claim to specify safe machine parameters.

## Optional request for Codex / agent

> Use `fab-technical-diagram` in `hero` mode to create a first editable SVG for FabSpeed's welcome screen based on this brief. Respect FabApps design tokens. Before drawing, define the view and check rotation/feed directions. Output a 16:9 composition with a compact visual QA report, and flag any unverified technical geometry. Do not alter the app layout or branding without approval.
