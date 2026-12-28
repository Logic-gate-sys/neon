# Neon AI

The `ai/` component provides replaceable intelligence capabilities used by the
harness: reasoning, planning, voice, grounding, generation and learning.

## Model-backed task planning

The first concrete capability turns a task goal and explicitly observed desktop
context into a structured, ordered plan. It is provider-agnostic at the
capability boundary and currently includes an OpenAI-compatible chat-completions
adapter. That adapter can target hosted APIs or local inference servers that
implement the same wire format.

Configure it with environment variables:

| Variable | Purpose |
| --- | --- |
| `NEON_MODEL` | Model identifier (required) |
| `NEON_BASE_URL` | API base URL; defaults to OpenAI's v1 endpoint |
| `NEON_API_KEY` | Optional bearer token for authenticated endpoints |
| `NEON_MODEL_TIMEOUT` | Request timeout in seconds; defaults to 45 |

Example:

```python
from neon_ai import (
    ObservedTarget,
    OpenAICompatibleProvider,
    PlanningContext,
    create_plan,
)

context = PlanningContext(
    task_id="task-001",
    goal="Prepare a concise summary of the selected report",
    targets=(
        ObservedTarget(
            target_id="window-42",
            application="PDF reader",
            title="Quarterly report.pdf",
            content_excerpt="Revenue increased ...",
        ),
    ),
)
plan = create_plan(context, OpenAICompatibleProvider.from_env())
print(plan.to_dict())
```

The model proposes actions; it does not execute them. Every generated action is
marked as requiring approval regardless of the model's output. The harness
remains responsible for lifecycle, approval, execution and verification.

Keep provider-specific code behind `ModelProvider`. The capability layer must
not own desktop access or task lifecycle. Future capabilities (voice, visual
grounding, document understanding, learning) should remain independently
installable modules rather than becoming mandatory dependencies of the core.
