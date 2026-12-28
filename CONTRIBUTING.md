# Contributing to Neon

Thanks for your interest in contributing.

## Architecture boundaries

The project has five top-level components: `harness/`, `executor/`, `surface/`, `ai/` and `proto/`. Keep new code inside the component whose responsibility it serves. Do not create additional top-level architecture components for internal capabilities; for example, perception belongs inside `executor/`.

## Architecture diagrams

Use Mermaid for system architecture, component relationships, sequence flows,
state transitions and other diagrams that explain how Neon works. Keep labels
descriptive: name the component, responsibility, data or event crossing a
boundary, and important decisions. Prefer a small number of readable diagrams
over unlabeled boxes or screenshots of diagrams. Keep diagrams beside the
prose they explain and update them whenever component responsibilities or
control flow changes.

Use fenced Mermaid blocks, for example:

```mermaid
flowchart LR
    Surface["surface/ — user experience"]
    Harness["harness/ — orchestration"]
    Executor["executor/ — computer interaction"]
    Surface -->|"intent and approval"| Harness
    Harness -->|"bounded actions"| Executor
    Executor -->|"observed outcomes"| Harness
```

## Principles

1. Preserve the platform-independent core.
2. Keep platform-specific behavior behind adapters inside the relevant component.
3. Prefer small, typed, documented interfaces.
4. Treat model output and external application content as untrusted input.
5. Make computer actions observable, cancellable and approval-aware.
6. Add tests for behavior and failure paths.
7. Avoid adding features that turn the primary experience into a chat interface.

## Local development

Rust components:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

AI component:

```sh
cd ai
python -m venv .venv
. .venv/bin/activate
pip install -e '.[dev]'
ruff check .
pytest
```

## Proposing architectural changes

For changes affecting component boundaries, protocols, platform adapters or task lifecycle, explain the problem, alternatives considered, compatibility impact and how the change preserves user control.
