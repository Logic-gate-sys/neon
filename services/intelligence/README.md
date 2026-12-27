# Neon Intelligence Service

Python service boundary for model-backed capabilities such as perception
interpretation, reasoning, planning and learning.

Keep orchestration and stable runtime contracts in the Rust workspace.
This service should expose versioned, typed interfaces and must not become
a second source of truth for task state.

No model provider is selected yet. Provider-specific clients should be
introduced behind a small adapter interface when the first vertical slice
requires them.
