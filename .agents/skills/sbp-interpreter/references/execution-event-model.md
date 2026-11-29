# Execution event model

A useful execution model separates semantic events from raw source lines.

Possible event classes:

- modal/logical state change,
- motion,
- controller/output action,
- synchronization,
- user interaction,
- pause,
- unsupported/opaque command.

Events should have stable IDs within a compiled job.

Each event should retain source mapping.

Do not replay physical actions merely to reconstruct logical state.

Recovery needs to distinguish:

- state that can be recomputed logically,
- state that must be queried,
- state that requires operator confirmation,
- physical actions that must not be replayed automatically.
