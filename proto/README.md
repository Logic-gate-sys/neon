# Shared communication contracts

`proto/` is the canonical home for versioned contracts shared by the five Neon components.

- `src/` contains strongly typed Rust representations used by the runtime.
- `v1/` contains the language-neutral JSON Schema definitions for task requests, target descriptors, perception snapshots, plans, approvals, action outcomes and verification results.

Keep contracts independent of operating systems, UI frameworks and model providers. Changes to serialized messages must be versioned and documented. Do not put orchestration or application behavior here; those belong to `harness/` and `executor/` respectively.

Validate compatibility between the Rust representations and the JSON Schemas whenever a contract changes.
