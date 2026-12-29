# Roadmap

## Milestone 0 — Repository foundation
- [x] Establish project identity and the five agreed architecture directories.
- [x] Document component responsibilities and boundaries.
- [x] Add CI for Rust formatting, linting and tests.
- [x] Add AI component linting and test checks.
- [ ] Select and document the project license.
- [x] Add a reproducible Windows x64 package script and automated Actions artifact/tagged-release workflow.
- [x] Bundle the Python AI package with the desktop executable and provide Windows launch guidance.
- [x] Build the executable as a native Windows GUI process so normal launch does not create a console window; add a quiet double-click launcher and file-based diagnostics.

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
- [x] Execute bounded Windows `focus_window` and reversible `minimize_window` actions only against discovered, explicitly selected targets, with independent state verification.
- [x] Verify foreground-window state independently after the action.
- [x] Add a bounded plan-review renderer and native Windows plan-review window with explicit approval/rejection controls.
- [x] Add a runnable Windows bootstrap executable connecting selection, planning, approval, execution and verification.
- [x] Keep the Layer Dock workflow in a task loop and reuse one persistent Python AI worker across tasks.
- [x] Move Interact target selection from the console into a native application-window picker.
- [x] Capture the user's natural-language task goal in the native Interact picker and pass it to AI planning.
- [x] Present completed and rejected workflows in a native result surface with per-step execution state and independent verification evidence.
- [ ] Replace the bootstrap dialog with the polished Layer Dock plan-review experience.
- [ ] Validate the complete workflow in a live Windows session with a configured model endpoint.
- [ ] Support interruption and user hand-back.

## Milestone 3 — Interaction surface
- [x] Add an early Win32 entry-selector prototype to validate the three peer mode contract. This is developer scaffolding, not the product Layer Dock.
- [ ] Replace the dialog-style selector with the reference design: a persistent, hideable native overlay plane with a compact floating dock, contextual task cards and anchored plan review.
- [ ] Implement custom-rendered dock, focus rings, cross-app linking threads, Before/After ghost previews and compact status pills; avoid default Win32 dialog/control styling.
- [ ] Add contextual overlays and direct-manipulation controls.
- [ ] Show execution state, per-step outcomes and recovery controls.
- [x] Define Voice, Interact and Conversation as peer modes in the surface model; the current native selector is only a temporary entry point.
- [ ] Connect Voice and Conversation to their respective capabilities.

## Milestone 4 — Broader perception and interaction
- [x] Add opt-in bounded Windows UI Automation control-tree perception for explicitly selected windows, with password-label redaction and harness validation.
- [ ] Add opt-in visual perception with clear capture scope and retention behavior.
- [ ] Expand typed desktop actions with independent verification and reversible behavior.

## Milestone 5 — Learning and extensibility
- [ ] Define an application knowledge representation.
- [ ] Add documentation-grounded app learning under `ai/`.
- [ ] Add optional application-specific integration interfaces under `executor/`.
- [x] Define provider-neutral capability identifiers and model profile contracts under `ai/`.
- [x] Add hardware-aware model admission and routing primitives with explicit local/hosted policy.
- [x] Connect reasoning-model routing to the live planner provider boundary with per-request hardware checks and no implicit hosted fallback.
- [x] Wire local-first routed provider construction into the live bridge; hosted inference requires explicit mode and endpoint configuration.
- [x] Keep the local inference process warm across planning requests and release it when the persistent worker shuts down.
- [x] Add basic system RAM/CPU telemetry, CPU-load pressure and battery signals where supported.
- [x] Add an optional local llama.cpp reasoning runtime adapter for verified GGUF installations, loopback-only serving and explicit lifecycle control.
- [x] Add configurable idle unloading for the local reasoning runtime with in-flight request protection.
- [ ] Generalize runtime lifecycle management across capabilities, including process-level resource telemetry and adaptive GPU/CPU budgeting.
- [x] Add a versioned model catalogue format, schema and strict loader enforcing a maximum of three entries per capability.
- [x] Add the first curated local reasoning entry with a pinned revision, declared license, artifact size and SHA-256.
- [ ] Benchmark its peak memory and latency on ordinary hardware before finalizing its resource estimate or adding more reasoning candidates.
- [x] Add a local registry for explicitly installed model artifacts, verifying managed-directory containment, exact size and SHA-256 before registration.
- [x] Expose only installed, integrity-verified models matching the current catalogue revision to capability selection.
- [x] Add explicit HTTPS model artifact downloads with progress callbacks, cancellation, resume, disk-space checks, exact size/SHA-256 verification and atomic placement.
- [x] Add an early-access `neon-models` CLI for explicit list, download, verify and unregister operations.
- [x] Expose a versioned JSON catalogue snapshot with installation state for native-surface integration.
- [x] Add a Rust harness adapter that validates catalogue selections and starts explicit artifact downloads.
- [x] Add a native Windows model library screen with explicit model/artifact selection and installation-state visibility.
- [ ] Add in-surface download progress, cancellation controls and installation-complete feedback.
- [x] Add a UI-facing model manager API for read-only catalogue state and explicit download-plus-registration operations.
- [x] Add local reasoning runtime load/unload lifecycle, idle timeout and active-request protection.
- [ ] Add process-level resource telemetry and cross-capability concurrency controls.
- [ ] Add live platform hardware telemetry and enforce user-configurable resource budgets.

Milestones are outcome-based. Avoid implementing speculative modules before
the connected desktop workflow validates the architecture.

## Cross-cutting product requirement — ordinary-computer performance

- [ ] Establish baseline idle CPU, memory, startup and foreground-responsiveness budgets.
- [ ] Measure task quality and resource impact together for every supported model/runtime combination.
- [ ] Ensure model selection never silently changes a user's execution-location or privacy choice.


## MVP acceptance boundary — Windows early access

The first distributable MVP is intentionally a narrow, verified desktop control loop rather than broad autonomous computer control.

- [x] Downloadable Windows x64 package with the Rust executable and bundled Python AI package.
- [x] Quiet GUI launcher that configures the bundled AI package path without silently selecting a hosted provider; retain PowerShell launcher for development.
- [x] Document local-model setup, explicit hosted-provider opt-in, and current capability boundaries.
- [x] Build the distributable on pushes to main and attach it to tagged GitHub releases.
- [x] Keep model weights and llama.cpp outside the bundle; users explicitly install the runtime and choose/download model artifacts.
- [ ] Validate installation, model download, inference and one complete approved task on a clean Windows 10/11 machine.
- [ ] Replace console-only model download progress with native progress, cancellation and completion feedback.
- [ ] Replace the current centered dialog-based entry and target-selection flow with the six reference experiences defined in [the product experience spec](product-experience.md).
- [ ] Connect at least one useful Voice capability and one useful Conversation capability before presenting those modes as functional.
- [x] Add a reversible minimize_window action with explicit approval, selected-target validation and independent IsIconic state verification.
- [ ] Expand beyond focus/minimize only after each new typed action has an explicit approval representation and independent verification.
- [ ] Benchmark idle and active CPU/RAM impact on ordinary hardware and finalize the initial model catalogue based on measured results.

A package build passing CI is not equivalent to a user-validated desktop MVP. Do not mark the live-machine acceptance items complete based only on compilation.
