# Roadmap

## Milestone 0 — Repository foundation
- [x] Establish project identity and the five agreed architecture directories.
- [x] Document component responsibilities and boundaries.
- [x] Add CI for Rust formatting, linting and tests.
- [x] Add AI component linting and test checks.
- [ ] Select and document the project license.

## Milestone 1 — Contracts and task lifecycle
- [x] Define shared task, context, action, approval and verification types in `proto/`.
- [x] Define versioned communication contracts and JSON Schemas in `proto/v1/`.
- [x] Implement validated task state transitions, including cancellation, in `harness/`.
- [x] Add structured tracing and typed error conventions.

## Milestone 2 — Connected planning and first desktop action
- [x] Define platform-neutral perception, interaction, verification, planning and approval ports.
- [x] Implement harness orchestration across the five component boundaries.
- [x] Add deterministic integration tests for approved and rejected workflows.
- [x] Define explicit target discovery and bounded selected-target perception contracts.
- [x] Validate perception snapshots against user selection and collection limits.
- [x] Add perception contract tests and versioned JSON Schemas.
- [x] Implement Windows visible-window discovery and selected-window metadata observation.
- [x] Implement the Python model planner and OpenAI-compatible provider adapter.
- [x] Connect the Rust harness to the Python planner through a JSON process bridge.
- [x] Validate model-proposed typed commands against explicitly selected targets.
- [x] Require explicit user approval before execution through the harness approval boundary.
- [x] Execute the first bounded Windows action (`focus_window`) only against a discovered, explicitly selected target.
- [x] Verify foreground-window state independently after the action.
- [x] Add a bounded plan-review renderer and bootstrap Windows-native approval dialog.
- [x] Add a runnable Windows bootstrap executable connecting selection, planning, approval, execution and verification.
- [ ] Replace the bootstrap dialog with the polished Layer Dock plan-review experience.
- [ ] Validate the complete workflow in a live Windows session with a configured model endpoint.
- [ ] Support interruption and user hand-back.

## Milestone 3 — Interaction surface
- [ ] Prototype the native overlay and Layer Dock.
- [ ] Add contextual overlays and direct-manipulation controls.
- [ ] Show execution state, per-step outcomes and recovery controls.
- [ ] Keep voice, interact and conversation as peer entry modes.

## Milestone 4 — Broader perception and interaction
- [ ] Add bounded Windows accessibility-tree perception.
- [ ] Add opt-in visual perception with clear capture scope and retention behavior.
- [ ] Expand typed desktop actions with independent verification and reversible behavior.

## Milestone 5 — Learning and extensibility
- [ ] Define an application knowledge representation.
- [ ] Add documentation-grounded app learning under `ai/`.
- [ ] Add optional application-specific integration interfaces under `executor/`.
- [ ] Define capability and model provider extension points under `ai/`.

Milestones are outcome-based. Avoid implementing speculative modules before
the connected desktop workflow validates the architecture.
