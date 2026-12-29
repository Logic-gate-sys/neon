"""JSON-lines process boundary between the Rust harness and Python AI planner."""
from __future__ import annotations

import json
import sys
from typing import Any

from .contracts import ObservedAccessibilityElement, ObservedTarget, PlanningContext
from .planner import create_plan
from .provider_factory import create_planning_provider_from_env
from .providers import ModelProvider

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

    raw_elements = snapshot.get("accessibility_elements", [])
    if not isinstance(raw_elements, list) or len(raw_elements) > 64:
        raise TypeError("Accessibility observation must be a bounded list.")
    accessibility_elements = tuple(
        ObservedAccessibilityElement(
            target_id=item["target_id"],
            element_id=item["element_id"],
            parent_element_id=item.get("parent_element_id"),
            role=item["role"],
            label=item.get("label"),
            depth=item["depth"],
            is_password=item["is_password"],
            is_enabled=item.get("is_enabled"),
            is_offscreen=item.get("is_offscreen"),
        )
        for item in raw_elements
        if isinstance(item, dict)
        and isinstance(item.get("target_id"), str)
        and isinstance(item.get("element_id"), str)
        and isinstance(item.get("role"), str)
        and 0 < len(item.get("role", "")) <= 64
        and isinstance(item.get("depth"), int)
        and 1 <= item.get("depth", 0) <= 4
        and isinstance(item.get("is_password"), bool)
        and (item.get("parent_element_id") is None or isinstance(item.get("parent_element_id"), str))
        and (item.get("label") is None or isinstance(item.get("label"), str))
        and (item.get("label") is None or len(item.get("label", "")) <= 120)
        and (not item.get("is_password") or item.get("label") is None)
        and (item.get("is_enabled") is None or isinstance(item.get("is_enabled"), bool))
        and (item.get("is_offscreen") is None or isinstance(item.get("is_offscreen"), bool))
    )
    if len(accessibility_elements) != len(raw_elements):
        raise ValueError("Perception snapshot contains an invalid accessibility element.")
    selected_target_ids = {target.target_id for target in observed}
    element_keys = {(item.target_id, item.element_id) for item in accessibility_elements}
    if any(item.target_id not in selected_target_ids for item in accessibility_elements):
        raise ValueError("Accessibility observation references an unselected window.")
    if len(element_keys) != len(accessibility_elements):
        raise ValueError("Accessibility observation contains duplicate element IDs.")
    for item in accessibility_elements:
        if item.parent_element_id is not None and (
            item.target_id,
            item.parent_element_id,
        ) not in element_keys:
            raise ValueError("Accessibility observation contains an unknown parent element.")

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
        accessibility_elements=accessibility_elements,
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


def dispatch_from_payload(
    payload: dict[str, Any],
    *,
    provider: ModelProvider | None = None,
    capabilities: Any | None = None,
) -> dict[str, Any]:
    """Route planner and capability requests through the persistent worker boundary."""
    operation = payload.get("operation", "plan")
    if operation == "plan":
        return plan_from_payload(payload, provider)
    if capabilities is None:
        from .runtime import CapabilityRuntime

        capabilities = CapabilityRuntime()
    if operation == "voice.turn" and getattr(capabilities, "voice", None) is None:
        if provider is None:
            raise RuntimeError("Voice mode requires the configured local reasoning provider.")
        capabilities.configure_voice(provider)
    capability_payload = payload.get("payload", {})
    if not isinstance(capability_payload, dict):
        raise TypeError("Capability payload must be an object.")
    return capabilities.dispatch(str(operation), capability_payload)


def main() -> int:
    """Serve bounded JSON-lines requests while retaining providers and live context."""
    from .runtime import CapabilityRuntime

    provider: ModelProvider | None = None
    capabilities = CapabilityRuntime()
    while True:
        raw = sys.stdin.buffer.readline(_MAX_INPUT_BYTES + 1)
        if not raw:
            break
        if len(raw.rstrip(b"\\r\\n")) > _MAX_INPUT_BYTES:
            while raw and not raw.endswith(b"\\n"):
                raw = sys.stdin.buffer.readline(_MAX_INPUT_BYTES + 1)
            error = "Neon AI input exceeded the 1 MiB limit."
            print(error, file=sys.stderr)
            response = {"error": error}
        else:
            try:
                payload = json.loads(raw)
                if not isinstance(payload, dict):
                    raise TypeError("Input must be a JSON object.")
                operation = payload.get("operation", "plan")
                if operation in {"plan", "voice.turn"} and provider is None:
                    provider = create_planning_provider_from_env()
                response = dispatch_from_payload(
                    payload, provider=provider, capabilities=capabilities
                )
            except (ValueError, TypeError, KeyError, IndexError, OSError, RuntimeError) as exc:
                print(f"Neon AI request failed: {exc}", file=sys.stderr)
                response = {"error": str(exc)}

        encoded = json.dumps(
            response, ensure_ascii=False, separators=(",", ":")
        ).encode("utf-8")
        if len(encoded) + 1 > _MAX_INPUT_BYTES:
            encoded = json.dumps({
                "error": "Neon AI worker response exceeded the 1 MiB limit."
            }).encode("utf-8")
        sys.stdout.buffer.write(encoded + b"\\n")
        sys.stdout.buffer.flush()

    if provider is not None:
        shutdown = getattr(provider, "shutdown", None)
        if callable(shutdown):
            try:
                shutdown()
            except (OSError, RuntimeError) as exc:
                print(f"Neon AI runtime shutdown failed: {exc}", file=sys.stderr)
                return 1
    return 0

if __name__ == "__main__":
    raise SystemExit(main())
