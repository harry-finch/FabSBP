# Job state machine guidance

A conceptual lifecycle may include:

```text
NoJob
Loaded
PreflightFailed
Ready
Starting
Running
PauseRequested
Paused
ManualIntervention
ResumePreparing
Stopping
Aborting
Completed
Interrupted
Faulted
```

Do not adopt states mechanically; align them to actual behavior.

Transitions should define:

- preconditions,
- state mutations,
- controller effects,
- journal event,
- UI-visible consequence,
- recovery consequence.

Important distinction:

`PauseRequested` is not necessarily `Paused`.

Likewise:

`AbortRequested` is not necessarily `MotionStopped`.

The controller/protocol determines when completion can be known.


## Pause/intervention rule

Do not transition directly from a pause request to an operator-controllable state. First establish the strongest available evidence that motion is stopped/held and queue state is understood.

If manual jogging occurs during pause, resume should pass through `ResumePreparing` and reconcile the changed physical pose before rejoining the original ExecutionPlan.
