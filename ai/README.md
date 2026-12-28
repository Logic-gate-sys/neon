# Neon AI

The `ai/` component provides replaceable intelligence capabilities used by the
harness: reasoning, planning, voice, grounding, generation and learning.

## Model-backed task planning

The first concrete capability turns a task goal and explicitly observed desktop
context into a structured, ordered plan. It uses a replaceable
`ModelProvider` boundary and currently includes an OpenAI-compatible
chat-completions adapter. That adapter can target hosted APIs or local inference
servers that implement the same wire format.

Configure it with environment variables:

| Variable | Purpose |
| --- | --- |
| `NEON_MODEL` | Model identifier (required) |
| `NEON_BASE_URL` | API base URL; defaults to OpenAI's v1 endpoint |
| `NEON_API_KEY` | Optional bearer token for authenticated endpoints |
| `NEON_MODEL_TIMEOUT` | Request timeout in seconds; defaults to 45 |

## Rust harness integration

The Rust harness invokes the process bridge with:

```bash
python -m neon_ai.bridge
```

The bridge reads one JSON object from stdin containing `request` and
`observed_context`, then writes one protocol-v1 `TaskPlan` to stdout.
Diagnostics go to stderr. Input is capped at 1 MiB. The harness adapter is
`neon_harness::PythonPlanningProvider`.

Install the package in the Python environment used by the Neon process:

```bash
python -m pip install -e ai
```

Set `NEON_MODEL` and any provider credentials in the environment inherited by
the Neon process. Use `NEON_PYTHON` to select the Python executable. When
running directly from a source checkout without installing the package, set
`NEON_AI_PACKAGE_DIR` to the repository's `ai/` directory.

## Command boundary

The planner currently understands one executable desktop command:
`focus_window`. It may emit that command only for a target present in the
explicitly selected observation. Plans without a supported executable command
are rejected before they reach the approval surface; Neon does not ask users to
approve actions it cannot perform. The model
cannot supply arbitrary shell commands, scripts, keyboard sequences or
untyped operations. Every generated action is marked as requiring approval;
the Rust harness remains responsible for lifecycle, approval, execution and
verification.

Keep provider-specific code behind `ModelProvider`. The capability layer must
not own desktop access or task lifecycle. Future capabilities (voice, visual
grounding, document understanding, learning) should remain independently
installable modules rather than becoming mandatory dependencies of the core.
