# Task lifecycle

The harness owns one lifecycle state machine per task. The public API exposes
named operations rather than an unrestricted state setter.

## States

- `draft`: request has been accepted but not prepared.
- `ready`: a plan is ready for review.
- `awaiting_approval`: the current plan is awaiting the user's decision.
- `running`: an explicitly approved plan is executing.
- `paused`: execution is paused and may be resumed.
- `completed`: the task reached its verified outcome.
- `failed`: execution failed; the task may be prepared for a retry.
- `cancelled`: the task was cancelled.
- `handed_back`: control was returned to the user.

## Allowed flow

```text
draft -> ready -> awaiting_approval -> running -> completed
                         |               |  |
                         |               |  +-> paused -> running
                         |               +----> failed -> ready
                         +-> ready              |
                                                +-> handed_back

draft, ready, awaiting_approval, running, paused and failed may be cancelled.
```

## Approval invariant

The harness must not enter `running` through an ordinary state transition.
It requires an `ApprovalResponse` whose task ID matches the lifecycle and plan,
and whose plan revision matches the exact plan awaiting review. A rejection
returns the task to `ready`; an approval for another task or an outdated plan
is rejected without changing state.

Completion has a second guard: the harness requires a task-level verification
summary for the same task and plan revision. The verified step IDs must match
the plan's step IDs exactly; missing, duplicate or unrelated step evidence
cannot complete the task.

This is a lifecycle-level guardrail. The executor must still enforce its own
action-level authorization and safety checks before performing each operation.
