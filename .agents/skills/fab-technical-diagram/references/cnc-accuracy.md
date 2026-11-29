# CNC correctness reference — review, do not substitute for machine data

Use for FabSpeed / FabCAM illustrations. These are definitional starting points for **milling**; verify assumptions for the specific cutter, stock, strategy and machine. Do not infer machine-safe limits from these formulas.

## Variables and units

| Symbol | Meaning | Typical units |
|---|---|---|
| `D` | Tool diameter | mm |
| `z` | Number of effective cutting teeth/flutes | dimensionless |
| `n` or `N` | Spindle rotational speed | rev/min (rpm) |
| `f_z` | Feed per tooth | mm/tooth |
| `V_f` | Feed rate | mm/min |
| `V_c` | Cutting speed (peripheral) | m/min |
| `a_p` | Axial depth of cut | mm |
| `a_e` | Radial width of cut / stepover | mm |

With compatible units and conventional milling assumptions:

- `V_f = n × z × f_z`
- `V_c = π × D × n / 1000` when `D` is mm and `n` is rev/min.

`f_z` (feed per tooth) is **not universally identical** to the instantaneous chip thickness `h`, which depends on cutter engagement and angular position. In partial radial engagement, chip thinning matters. A drawing should not label an arbitrary orange crescent `f_z` unless the geometry and assumptions justify that identification.

## Coordinate and arrow checks

- Show **rotation direction** and **feed direction** independently, with a consistent observer/view direction.
- Indicate whether workpiece motion or tool motion is being depicted. Relative feed direction is the physically relevant quantity.
- `a_p` follows the tool's **axis**; `a_e` lies in the plane perpendicular to that axis (radial engagement). Their projections differ across top/side views.
- Do not use the exact same arrow style for rotation, axial depth, feed rate and chip evacuation without labels.
- Avoid confusing climb (down) milling and conventional (up) milling. If included, validate tool rotation, local tangential velocity and relative feed at engagement.
- Distinguish the physical cutter from the stock and chip. Make material removal area visibly tied to the cutting edge/engagement.
- Show cutting contact, not a hovering tool that creates chips in free space.

## Validation approach

For any quantitative or operational diagram:

1. Write a concise coordinate-frame sketch and define view orientation.
2. Verify every label against that frame.
3. Confirm formulas with a mechanical/manufacturing reference or expert supplied data.
4. Review dimensions/arrows after the visual is drawn; do not trust model-generated labeling.
5. Label simplified illustrations as **schematic / not to scale** when applicable.

Never convert a pedagogical diagram directly into cutting parameter recommendations, tool-path safety judgments, or machine operation instructions without independent domain-specific validation.
