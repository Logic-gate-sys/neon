# First vertical slice

The first vertical slice is an executable orchestration contract, not yet a
desktop automation product. It proves the ordering and safety boundaries
between the five components with deterministic test adapters.

## Flow

1. The executor discovers candidate target descriptors without reading their contents.
2. The user explicitly selects one or more targets; the task request contains only those selections.
3. `executor/` observes selected targets through `PerceptionAdapter`, applying a bounded `PerceptionPolicy`.
4. The harness validates that observations contain only selected, non-duplicate targets and respect the requested content limits.
5. An AI implementation supplies a structured `TaskPlan` through `PlanningProvider`, using the resulting `PerceptionSnapshot`.
6. `surface/` presents the plan through `ApprovalPresenter` and returns an
   explicit decision tied to the task ID and plan revision.
7. `harness/` validates that decision before calling the executor.
8. `executor/` performs the bounded steps and verifies their outcomes.
9. The harness marks the task complete only if verification covers every
   planned step exactly.

## Current implementation

- Platform-neutral target discovery, perception, interaction and verification adapter traits.\n- A Windows-native adapter that enumerates visible windows and observes metadata only for explicitly selected targets.
- Explicit target-selection and bounded-perception contracts with JSON Schemas.
- Harness validation rejects observations of unselected/duplicate targets and over-limit content.
- A replaceable planning-provider interface.
- A surface approval interface that requires an explicit approved/rejected result.
- Harness orchestration with request/plan validation and lifecycle enforcement.
- Integration tests using deterministic in-memory adapters.

The tests prove that approval leads to execution and verification, while
rejection results in zero executor calls. They run with in-memory fakes and do
not require an installed desktop application.

## Deliberate limitations

The current Windows adapter supports one real, narrow interaction: focusing an explicitly selected visible window. It does not capture a real screen, inspect an accessibility tree, read document content, or perform arbitrary keyboard/mouse input. Windows may deny foreground activation; in that case the action reports failure rather than claiming success. The planning provider is still an interface; the Python model planner is not wired into the Rust runtime yet. The approval presenter is an interface; no
native overlay is implemented yet.

The next implementation tasks are model-to-Rust plan integration and a native plan-preview/approval surface. Expand interaction only through typed, bounded commands with independent verification. Real adapters must preserve the platform-independent interfaces and live under the existing five component boundaries.
