# Contributing to Neon

Thanks for your interest in contributing.

## Principles

1. Preserve the platform-independent core.
2. Keep platform-specific behavior behind adapter boundaries.
3. Prefer small, typed, documented interfaces.
4. Treat model output and external application content as untrusted input.
5. Make computer actions observable, cancellable and approval-aware.
6. Add tests for behavior and failure paths.
7. Avoid adding features that turn the primary experience into a chat interface.

## Local development

Rust workspace:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Python intelligence service:

```sh
cd services/intelligence
python -m venv .venv
. .venv/bin/activate
pip install -e '.[dev]'
ruff check .
pytest
```

## Proposing architectural changes

For changes affecting crate boundaries, protocols, platform adapters or task
lifecycle, explain the problem, alternatives considered, compatibility impact,
and how the change preserves user control.
