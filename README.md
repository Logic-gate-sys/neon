# Neon

**The Intelligent Layer for Computing.**

Neon is an independent, modular intelligent harness that helps people understand, create, research and get work done across their computers.

It is not an operating system, a chatbot or a single-purpose automation tool. Neon coordinates perception, reasoning, planning, execution, verification and rich interactive experiences across applications.

## Product principles

- **Application-independent:** work with applications through general computer interaction first; use deeper integrations when available.
- **Platform-independent core:** operating-system-specific behavior stays behind adapters within the relevant component.
- **Outcome-oriented:** organize around tasks, artifacts and verified outcomes—not chat threads.
- **Human control:** preview actions, make execution observable, support interruption and hand-back, and keep actions reversible where possible.
- **Composable and model-agnostic:** capabilities, models, app integrations and experience surfaces are replaceable; no single model or provider is a core dependency.
- **Resource-respectful:** deliver capable intelligence on ordinary computers without monopolizing memory, CPU, GPU, battery or foreground responsiveness.
- **Contextual:** present intelligence alongside the work and content it relates to.

## Architecture

The repository follows the five components agreed for Neon:

```text
neon/
├── harness/    # Central coordinator, context, state and orchestration
├── executor/   # Computer perception, application interaction and verification
├── surface/    # Native overlay, Layer Dock and interactive visual experiences
├── ai/         # Intelligence, reasoning, voice, grounding, generation and learning
├── proto/      # Shared communication contracts
├── docs/       # Architecture, roadmap and contributor documentation
└── .github/    # CI workflows
```

These are the architectural boundaries. Internal implementation details may be organized beneath them, but must not create competing top-level components. Perception is part of `executor`; it is not a separate component. OS-specific capture and interaction implementations stay behind adapters inside the executor boundary. AI capabilities live under `ai/` and communicate through the shared contracts in `proto/`.

## Development status

Neon now has a connected planning path: the Rust harness can pass a task request and bounded desktop observation to the Python AI planner, which returns a protocol-v1 plan. The Windows adapter can discover visible windows, focus an explicitly selected window and verify foreground state. The harness also enforces approval and plan-revision checks.

A compact, always-on-top Windows Layer Dock now presents Voice, Interact and Conversation as equal entry choices. Interact connects to a Windows bootstrap workflow with a native application-window and task-goal picker, AI planning, native plan review and approval, focus execution, independent verification and a native task-result view. Voice and Conversation are visible but not yet connected to their capabilities. It can be run with `cargo run -p neon-harness --features windows-desktop --bin neon` after configuring the Python model provider. This is a narrow proof of the full control loop, not yet a complete desktop product. The current native dock is still a basic entry-mode selector; it is not yet the persistent, contextual floating overlay shown in the product UI references. Windows perception is metadata-only by default, with an explicit opt-in bounded accessibility control-tree observation mode. The only real desktop actions are `focus_window` and `minimize_window`. A configured OpenAI-compatible model endpoint is required for live planning. See [the vertical slice design](docs/architecture/vertical-slice.md).

## Windows MVP package

A Windows x64 package is built automatically on pushes to main and attached to tagged GitHub releases. Download the **Neon-windows-x86_64** artifact from the latest successful [Windows package workflow](https://github.com/Logic-gate-sys/neon/actions/workflows/windows-package.yml), extract it and double-click `launch-neon.vbs` for a terminal-free GUI launch. The PowerShell launcher remains available for development. Python 3.11+ is required. The bundle includes the Neon executable and AI package; it does not bundle model weights or llama.cpp. See [the Windows quickstart](scripts/WINDOWS-QUICKSTART.md) for local and explicitly hosted model configuration.

The current MVP is deliberately narrow: two verified desktop actions (focus or minimize a selected window), explicit plan approval, independent verification, and a local model library. Voice, Conversation and general application interaction are not complete. Bounded Windows accessibility perception is available only when explicitly enabled; it does not yet authorize clicking or typing. The package workflow proves build and packaging, not a live model run on every supported computer.

See [docs/architecture/overview.md](docs/architecture/overview.md), [docs/roadmap.md](docs/roadmap.md) and [CONTRIBUTING.md](CONTRIBUTING.md).

## Design direction

Neon is an intelligent system, not a chatbot with a desktop skin. Its primary experiences are contextual perception, visual planning, observable execution and verification, interactive generation, learning unfamiliar applications and a lightweight system-wide entry surface. Conversation is one interaction mode among several—not the default workspace.

## License

License has not yet been selected. Until a license is added, all rights are reserved by the repository owner.
