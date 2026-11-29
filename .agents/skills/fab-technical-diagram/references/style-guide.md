# Visual language — annotated engineering illustration

## Visual DNA

- Precise, editorial **engineering explainer**; neither a photorealistic marketing render nor an unstyled CAD screenshot.
- Draw simplified but credible volumes: clean dark silhouettes, controlled blue-gray shading, occasional transparent/cutaway sections to reveal mechanisms.
- Use one clear primary phenomenon: cutting/chip path, air flow, tool engagement, part assembly or motion.
- Structure with geometric margins, grid alignment and deliberate whitespace. An optional faint drafting grid is a background aid, **never** a substitute for geometry.
- Arrows should show vector meaning (rotation, feed, flow, force) and have visually distinct shapes/legend if multiple meanings coexist.

## Starting color tokens (proposals, adjust to app theme)

| Semantic token | Light theme | Dark theme | Role |
|---|---|---|---|
| Canvas | `#F6F7FA` | `#141820` | Background |
| Main stroke | `#162337` | `#E4EAF3` | Visible silhouette, labels |
| Solid face | `#AABCD0` | `#667B95` | Tool/part base |
| Secondary face | `#D5DFEA` | `#36485F` | Planes/sections |
| Measurement | `#365E8A` | `#9BC4EE` | Dimensions/annotations |
| Primary effect | `#E89032` | `#F0A956` | Cutting region, highlight |
| Flow | `#2796CB` | `#5CBFEA` | Air/water/other flow |
| Safe/special state | `#33976D` | `#68D5A0` | Use only if semantically justified |

Use existing `fab-design-system` or application tokens where they are defined. Colors above are suggested defaults, not mandatory fixed branding.

## Layout rules

- Favor one dominant technical object over a collage of small vignettes.
- `hero`: object occupies roughly 50–70% of the frame, 0–4 labels, quiet negative space for adjacent UI text, no tiny annotations.
- `explainer`: title or caption separated from engineering drawing; 4–12 labels only when useful, diagrams may have multiple coordinated views.
- `comparison`: identical scale, orientation, stroke treatment and cropping; change only the variable being compared.
- `process`: step layout in reading order, consistent object location and causal arrows.
- Aim for at least 24 px outer breathing room in a 1200 px wide canvas (scale with size). Avoid leader intersections and object-label collisions.
- Dimension arrows must terminate at proper reference lines. Physical arrows must point in physically correct directions.

## Stroke and typography

- Build a **line hierarchy**: primary contour ~2–3 px, secondary detail ~1–1.5 px, dimensions/grid ~0.8–1.2 px at 1200 px reference width; adapt with final export size.
- Consistent caps, joints and arrowheads; do not let accents obscure critical contours.
- Use a clean UI sans-serif with genuine scientific symbols (`f_z`, `a_p`, `a_e`, `n`, `V_f`, `D`) and editable text.
- Avoid mixing typography or using deformed/AI-generated lettering. The reference images show illustrative intent, **not trustworthy technical lettering**.
- Verify legibility at actual placement size, not just when zoomed in.

## Views and shading

- Orthographic views for measuring; axonometric views for mechanisms; cutaways for hidden internal paths; exploded view for assembly.
- Use mild tonal gradients and simple contact shading to communicate depth. Avoid glossy 3D rendering or inconsistent lights.
- Do not imply dimensions from a perspective view unless explicitly marked schematic.
- Label cut/transparent regions to avoid confusion about solid vs void.

## SVG considerations

- `viewBox` and responsive sizing, grouped layers (`object`, `flow`, `arrows`, `dimensions`, `labels`).
- `<title>` and `<desc>` for accessible context; live labels remain text rather than paths when possible.
- Avoid external font/image requirements; no remote URLs. Keep art inspectable in common vector tools.
- For localization, prefer extracting labels to app UI overlays or maintaining a map of text IDs.

## Relationship with Hairline

Hairline = minimalist decorative interactive figures. `fab-technical-diagram` = explanatory diagrams with engineering semantics. They may coexist within FabApps but should not be mechanically merged into one illustration. Do not add motion to a diagram unless motion helps establish the mechanism.
