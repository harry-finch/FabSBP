# FabSBP state boundaries

## ProgramState

Logical state required to interpret subsequent SBP commands.

Examples:

- units,
- move/jog speeds,
- variables,
- modes,
- logical output expectations,
- active tool metadata where represented in the program.

## ControllerState

Information reported by the hardware/controller protocol.

Examples may include:

- connection status,
- firmware,
- input/output state,
- buffer state,
- acknowledgements,
- controller position if available.

Do not claim fields exist until protocol research confirms them.

## MachineState

Physical trust model maintained by FabSBP.

Examples:

- position trusted / not trusted,
- homed / not homed,
- work zero trusted / unknown,
- tool confirmed / unconfirmed,
- spindle physical state known / unknown.

After power loss or uncontrolled movement, MachineState may become untrusted even if ProgramState is known.

## ExecutionState

Job-level progress.

Examples:

- job ID/hash,
- current event,
- last confirmed event,
- current operation,
- elapsed time,
- pause/alarm state,
- checkpoint.

Recovery decisions must reconcile all four state domains.
