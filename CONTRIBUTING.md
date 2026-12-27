# Contributing to Neon

Thanks for your interest in contributing.

## Architecture boundaries

The project has five top-level components: `harness/`, `executor/`, `surface/`, `ai/` and `proto/`. Keep new code inside the component whose responsibility it serves. Do not create additional top-level architecture components for internal capabilities; for example, perception belongs inside `executor/`.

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
