# Roadmap

## Milestone 0 — Repository foundation
- [x] Establish project identity and initial repository structure.
- [x] Define platform-neutral architectural boundaries.
- [ ] Add CI for Rust formatting, linting and tests.
- [ ] Add Python linting and test checks.
- [ ] Select and document the project license.

## Milestone 1 — Contracts and task lifecycle
- [ ] Define shared task, context, action, approval and verification types.
- [ ] Define versioned runtime/service protocol.
- [ ] Implement task state transitions and cancellation.
- [ ] Add structured tracing and error conventions.

## Milestone 2 — First vertical slice
- [ ] Select a target application/window explicitly.
- [ ] Capture a bounded observation through a platform adapter.
- [ ] Produce a structured plan and preview.
- [ ] Require user approval before the first state-changing action.
- [ ] Execute one bounded action and verify its outcome.
- [ ] Support interruption and user hand-back.

## Milestone 3 — Interaction surface
- [ ] Prototype the system-wide entry surface.
- [ ] Add contextual overlays and direct-manipulation controls.
- [ ] Show execution state, per-step outcomes and recovery controls.
- [ ] Keep voice, interact and conversation as peer entry modes.

## Milestone 4 — Learning and extensibility
- [ ] Define an application knowledge representation.
- [ ] Add documentation-grounded app learning.
- [ ] Add optional application-specific integration interfaces.
- [ ] Define capability and model provider extension points.

Milestones are intentionally outcome-based. Avoid implementing speculative modules before the vertical slice validates the architecture.
