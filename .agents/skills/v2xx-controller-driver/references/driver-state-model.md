# Driver state model guidance

Do not use a loose set of booleans for controller lifecycle.

Prefer explicit states conceptually similar to:

```text
Disconnected
Connecting
ConnectedIdle
Streaming
Pausing
Paused
Aborting
Faulted
```

Exact names should match actual protocol semantics.

Represent acknowledgement semantics explicitly, for example conceptually:

```text
Submitted
TransportAcknowledged
ControllerAccepted
ExecutionConfirmed
```

Only include states that the protocol can actually distinguish.

If execution confirmation does not exist, model that absence rather than pretending acknowledgement means completion.
