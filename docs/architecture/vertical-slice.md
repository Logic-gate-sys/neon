# First vertical slice

The first vertical slice is an executable orchestration contract, not yet a
desktop automation product. It proves the ordering and safety boundaries
between the five components with deterministic test adapters.

## Flow

1. The request identifies a user-selected target and a bounded goal.
2. `executor/` observes the selected context through `PerceptionAdapter`.
3. An AI implementation supplies a structured `TaskPlan` through
   `PlanningProvider`.
4. `surface/` presents the plan through `ApprovalPresenter` and returns an
   explicit decision tied to the task ID and plan revision.
5. `harness/` validates that decision before calling the executor.
6. `executor/` performs the bounded steps and verifies their outcomes.
7. The harness marks the task complete only if verification covers every
   planned step exactly.

## Current implementation

- Platform-neutral perception, interaction and verification adapter traits.
- A replaceable planning-provider interface.
- A surface approval interface that requires an explicit approved/rejected result.
- Harness orchestration with request/plan validation and lifecycle enforcement.
- Integration tests using deterministic in-memory adapters.

The tests prove that approval leads to execution and verification, while
rejection results in zero executor calls. They run with in-memory fakes and do
not require an installed desktop application.

## Deliberate limitations

The current test adapters simulate an application. They do not capture a real
screen, inspect a real accessibility tree, control a real application, or
verify a real UI state. The planning provider is an interface; no model provider
is wired into the runtime yet. The approval presenter is an interface; no
native overlay is implemented yet.

These are the next implementation tasks. Real adapters must preserve the
platform-independent interfaces and live under the existing five component
boundaries. Do not treat successful simulation tests as evidence of desktop
automation capability.
