"""JSON-lines process boundary between the Rust harness and Python AI planner."""
from __future__ import annotations

import json
import sys
from typing import Any

from .contracts import ObservedTarget, PlanningContext
from .planner import create_plan
from .provider_factory import create_planning_provider_from_env
from .providers import ModelProvider, ModelProviderError

_MAX_INPUT_BYTES = 1_048_576


def plan_from_payload(
    payload: dict[str, Any], provider: ModelProvider | None = None
) -> dict[str, Any]:
    request = payload.get("request")
    snapshot = payload.get("observed_context")
    if not isinstance(request, dict) or not isinstance(snapshot, dict):
        raise TypeError("Input must contain request and observed_context objects.")

    task_id = request.get("task_id")
    goal = request.get("goal")
    context = request.get("context")
    targets = snapshot.get("targets")
    if not isinstance(task_id, str) or not isinstance(goal, str):
        raise TypeError("Task request is missing task_id or goal.")
    if not isinstance(context, dict) or not isinstance(targets, list):
        raise TypeError("Task request or perception snapshot has an invalid shape.")

    observed = tuple(
        ObservedTarget(
            target_id=item["target_id"],
            application=item.get("application"),
            title=item.get("title"),
            content_excerpt=item.get("content_excerpt"),
        )
        for item in targets
        if isinstance(item, dict) and isinstance(item.get("target_id"), str)
    )
    if len(observed) != len(targets):
        raise ValueError("Perception snapshot contains an invalid target.")

    constraints = context.get("constraints", [])
    if not isinstance(constraints, list) or not all(
        isinstance(value, str) for value in constraints
    ):
        raise TypeError("Task constraints must be a list of strings.")

    planning_context = PlanningContext(
        task_id=task_id,
        goal=goal,
        targets=observed,
        constraints=tuple(constraints),
    )
    selected_provider = provider
    owns_provider = selected_provider is None
    if selected_provider is None:
        selected_provider = create_planning_provider_from_env()
    try:
        plan = create_plan(planning_context, selected_provider)
        return plan.to_dict()
    finally:
        if owns_provider:
            shutdown = getattr(selected_provider, "shutdown", None)
            if callable(shutdown):
                shutdown()


def main() -> int:
    raw = sys.stdin.buffer.read(_MAX_INPUT_BYTES + 1)
    if len(raw) > _MAX_INPUT_BYTES:
        print("Neon planning input exceeded the 1 MiB limit.", file=sys.stderr)
        return 2
    try:
        payload = json.loads(raw)
        if not isinstance(payload, dict):
            raise TypeError("Input must be a JSON object.")
        result = plan_from_payload(payload)
    except (ValueError, TypeError, KeyError, IndexError, OSError, RuntimeError) as exc:
        print(f"Neon AI planning failed: {exc}", file=sys.stderr)
        return 1
    sys.stdout.write(json.dumps(result, ensure_ascii=False, separators=(",", ":")))
    sys.stdout.write("\n")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
