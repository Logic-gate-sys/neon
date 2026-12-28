import json

import pytest

from neon_ai import ObservedTarget, PlanningContext, RiskLevel, create_plan
from neon_ai.contracts import ObservedAccessibilityElement
from neon_ai.planner import PlanningError, _context_payload, _extract_json
from neon_ai.providers import ModelProviderError


class FakeProvider:
    def __init__(self, response: str):
        self.response = response
        self.calls = 0

    def complete(self, *, system: str, prompt: str) -> str:
        self.calls += 1
        assert "approval" in system.lower()
        json.loads(prompt)
        return self.response


def context() -> PlanningContext:
    return PlanningContext(
        task_id="task-01",
        goal="Summarize the selected report",
        targets=(
            ObservedTarget(
                target_id="window-1",
                application="reader.exe",
                title="report.pdf",
                content_excerpt="Quarterly revenue increased.",
            ),
        ),
    )


def test_extracts_json_from_a_markdown_fence():
    fence = chr(96) * 3
    payload = _extract_json(f'{fence}json\n{{"summary":"Ready","steps":[]}}\n{fence}')
    assert payload["summary"] == "Ready"


def test_plan_requires_approval_even_if_model_says_otherwise():
    provider = FakeProvider(
        json.dumps(
            {
                "summary": "Prepare a summary",
                "steps": [
                    {
                        "step_id": "step-1",
                        "description": "Read the selected report",
                        "expected_outcome": "A concise summary is prepared",
                        "risk": "low",
                        "requires_approval": False,
                        "command": {"kind": "focus_window", "target_id": "window-1"},
                    }
                ],
            }
        )
    )

    plan = create_plan(context(), provider)

    assert plan.steps[0].risk is RiskLevel.LOW
    assert plan.steps[0].requires_approval is True
    assert provider.calls == 1


def test_rejects_duplicate_step_ids():
    provider = FakeProvider(
        json.dumps(
            {
                "summary": "Duplicate plan",
                "steps": [
                    {
                        "step_id": "same",
                        "description": "First",
                        "expected_outcome": "First outcome",
                        "risk": "low",
                        "command": {"kind": "focus_window", "target_id": "window-1"},
                    },
                    {
                        "step_id": "same",
                        "description": "Second",
                        "expected_outcome": "Second outcome",
                        "risk": "low",
                        "command": {"kind": "focus_window", "target_id": "window-1"},
                    },
                ],
            }
        )
    )

    with pytest.raises(PlanningError, match="Duplicate step ID"):
        create_plan(context(), provider)


def test_rejects_missing_explicit_targets_before_calling_provider():
    provider = FakeProvider("{}")
    empty_context = PlanningContext(task_id="task-02", goal="Do work", targets=())

    with pytest.raises(PlanningError, match="explicitly selected target"):
        create_plan(empty_context, provider)

    assert provider.calls == 0


def test_provider_errors_are_not_reported_as_valid_plans():
    class BrokenProvider:
        def complete(self, *, system: str, prompt: str) -> str:
            raise TimeoutError("model timed out")

    with pytest.raises(ModelProviderError, match="Planning provider failed"):
        create_plan(context(), BrokenProvider())


def test_focus_command_must_reference_a_user_selected_target():
    provider = FakeProvider(
        json.dumps(
            {
                "summary": "Focus the selected window",
                "steps": [
                    {
                        "step_id": "step-1",
                        "description": "Bring the selected window forward",
                        "expected_outcome": "The selected window is foreground",
                        "risk": "low",
                        "command": {"kind": "focus_window", "target_id": "other-window"},
                    }
                ],
            }
        )
    )

    with pytest.raises(PlanningError, match="not selected by the user"):
        create_plan(context(), provider)


def test_supported_focus_command_is_preserved_in_protocol_plan():
    provider = FakeProvider(
        json.dumps(
            {
                "summary": "Focus the selected window",
                "steps": [
                    {
                        "step_id": "step-1",
                        "description": "Bring the selected window forward",
                        "expected_outcome": "The selected window is foreground",
                        "risk": "low",
                        "command": {"kind": "focus_window", "target_id": "window-1"},
                    }
                ],
            }
        )
    )

    plan = create_plan(context(), provider)

    assert plan.to_dict()["steps"][0]["command"] == {
        "kind": "focus_window",
        "target_id": "window-1",
    }


def test_rejects_plans_without_a_supported_executable_command():
    provider = FakeProvider(
        json.dumps(
            {
                "summary": "Summarize the selected report",
                "steps": [
                    {
                        "step_id": "step-1",
                        "description": "Summarize the report",
                        "expected_outcome": "A summary is prepared",
                        "risk": "low",
                    }
                ],
            }
        )
    )

    with pytest.raises(PlanningError, match="no executable command"):
        create_plan(context(), provider)


def test_supported_minimize_command_is_preserved_in_protocol_plan():
    provider = FakeProvider(
        json.dumps(
            {
                "summary": "Minimize the selected window",
                "steps": [
                    {
                        "step_id": "step-1",
                        "description": "Minimize the selected window",
                        "expected_outcome": "The selected window is minimized",
                        "risk": "low",
                        "command": {"kind": "minimize_window", "target_id": "window-1"},
                    }
                ],
            }
        )
    )

    plan = create_plan(context(), provider)

    assert plan.steps[0].command == {
        "kind": "minimize_window",
        "target_id": "window-1",
    }


def test_minimize_command_must_reference_a_user_selected_target():
    provider = FakeProvider(
        json.dumps(
            {
                "summary": "Minimize another window",
                "steps": [
                    {
                        "step_id": "step-1",
                        "description": "Minimize another window",
                        "expected_outcome": "The other window is minimized",
                        "risk": "low",
                        "command": {"kind": "minimize_window", "target_id": "other-window"},
                    }
                ],
            }
        )
    )

    with pytest.raises(PlanningError, match="not selected by the user"):
        create_plan(context(), provider)


def test_planning_context_includes_only_the_supplied_accessibility_metadata():
    base = context()
    enriched = PlanningContext(
        task_id=base.task_id,
        goal=base.goal,
        targets=base.targets,
        accessibility_elements=(
            ObservedAccessibilityElement(
                target_id="window-1",
                element_id="uia-1",
                parent_element_id=None,
                role="button",
                label="Save",
                depth=1,
                is_password=False,
                is_enabled=True,
                is_offscreen=False,
            ),
        ),
    )

    payload = _context_payload(enriched)

    assert payload["accessibility_elements"] == [
        {
            "target_id": "window-1",
            "element_id": "uia-1",
            "parent_element_id": None,
            "role": "button",
            "label": "Save",
            "depth": 1,
            "is_password": False,
            "is_enabled": True,
            "is_offscreen": False,
        }
    ]
