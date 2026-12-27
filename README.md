# Neon

**The Intelligent Layer for Computing.**

Neon is an independent, modular intelligent harness that helps people understand, create, research, and get work done across their computers.

It is not an operating system, a chatbot, or a single-purpose automation tool. Neon coordinates perception, reasoning, planning, execution, verification, and rich interactive experiences across applications.

## Product principles

- **Application-independent:** work with applications through general computer interaction first; use deeper integrations when available.
- **Platform-independent core:** operating-system-specific behavior belongs behind platform adapters.
- **Outcome-oriented:** organize around tasks, artifacts, and verified outcomes—not chat threads.
- **Human control:** preview actions, make execution observable, support interruption and hand-back, and keep actions reversible where possible.
- **Composable:** capabilities, models, app integrations, and experience surfaces are modular.
- **Contextual:** present intelligence alongside the work and content it relates to.

## Initial architecture

The repository is organized as a Rust workspace for the core runtime and platform-facing components, with Python reserved for AI services and experimentation where it is the best fit.

```text
neon/
├── crates/
│   ├── harness/       # Coordination, task state, context and orchestration
│   ├── executor/      # Action planning, execution contracts and verification
│   ├── perception/    # Screen, window and accessibility observations
│   ├── surface/       # Overlay and user-facing interaction contracts
│   └── platform/      # OS adapter interfaces and platform implementations
├── services/
│   └── intelligence/  # Python AI service boundary (initial scaffold)
├── proto/             # Versioned cross-process contracts
├── docs/              # Architecture, product and contributor documentation
└── examples/          # Small end-to-end demonstrations
```

This is an initial boundary map, not a commitment to implement every subsystem immediately. Platform-specific implementations must remain isolated from the platform-neutral contracts.

## Development status

Neon is at the project-bootstrap stage. The first engineering milestone is to define stable contracts and build a small vertical slice that can observe a user-selected context, propose a plan, request approval, execute a bounded action, and verify the result.

See [docs/architecture/overview.md](docs/architecture/overview.md), [docs/roadmap.md](docs/roadmap.md), and [CONTRIBUTING.md](CONTRIBUTING.md).

## Design direction

Neon is an intelligent system, not a chatbot with a desktop skin. Its primary experiences are contextual perception, visual planning, observable execution and verification, interactive generation, learning unfamiliar applications, and a lightweight system-wide entry surface. Conversation is an optional interaction mode—not the default workspace.

## License

License has not yet been selected. Until a license is added, all rights are reserved by the repository owner.
