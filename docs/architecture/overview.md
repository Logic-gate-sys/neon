# Architecture overview

## System model

Neon is an intelligent harness operating across the user's computing
environment. It coordinates specialized components; it is not one monolithic
agent and it is not coupled to a particular operating system.

## Architectural boundaries

- **Harness:** owns task lifecycle, shared context, orchestration and policy.
- **Perception:** converts available observations into structured context.
- **Executor:** executes bounded actions and verifies observable outcomes.
- **Surface:** presents contextual controls, plans, progress and generated
  interactive artifacts.
- **Platform adapters:** provide OS-specific capabilities behind stable
  interfaces.
- **Intelligence service:** hosts replaceable model-backed capabilities.
- **Application integrations:** optional deeper integrations where an app
  exposes useful APIs. General computer interaction remains the baseline.

## Control loop

1. Capture only the context needed for the active task.
2. Build a structured understanding of the current state.
3. Produce a plan with explicit expected outcomes and risk boundaries.
4. Present a preview and request approval when required.
5. Execute bounded steps while exposing progress and control.
6. Verify results against the expected outcomes.
7. Report uncertainty, recover safely, or hand control back to the user.

## Non-negotiable design constraints

- Keep OS-specific code out of platform-neutral crates.
- Do not require a bespoke integration for every application.
- Prefer accessibility and documented interfaces when available; use visual
  interaction as a general fallback.
- Never treat model output as trusted executable instructions.
- Make execution observable, interruptible and approval-aware.
- Keep conversation as one interaction mode among several, not the product's
  primary interface.
- Keep capabilities modular so providers and implementations can be replaced.

## Initial implementation strategy

Build one narrow vertical slice before expanding the module set. The first
slice should demonstrate context capture from an explicitly selected target,
a visible plan preview, a bounded user-approved action, and result verification.
The first OS adapter is an implementation choice, not an architectural
dependency of the core.
