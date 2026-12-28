import json

from neon_ai.bridge import plan_from_payload


class FakeProvider:
    def complete(self, *, system: str, prompt: str) -> str:
        context = json.loads(prompt)
        target_id = context["selected_targets"][0]["target_id"]
        return json.dumps(
            {
                "summary": "Focus the selected window",
                "steps": [
                    {
                        "step_id": "step-1",
                        "description": "Bring the selected window forward",
                        "expected_outcome": "The selected window is foreground",
                        "risk": "low",
                        "command": {
                            "kind": "focus_window",
                            "target_id": target_id,
                        },
                    }
                ],
            }
        )


def test_bridge_maps_rust_request_and_observation_to_protocol_plan():
    payload = {
        "request": {
            "protocol_version": "v1",
            "task_id": "task-01",
            "goal": "Focus the selected window",
            "context": {
                "selected_targets": [
                    {"target_id": "window-1", "application": "Editor", "description": "Editor"}
                ],
                "constraints": ["Do not change document contents"],
            },
        },
        "observed_context": {
            "targets": [
                {
                    "target_id": "window-1",
                    "application": "editor.exe",
                    "title": "Draft",
                    "content_excerpt": None,
                    "observed_at_unix_ms": 100,
                }
            ],
            "warnings": [],
        },
    }

    result = plan_from_payload(payload, FakeProvider())

    assert result["protocol_version"] == "v1"
    assert result["task_id"] == "task-01"
    assert result["steps"][0]["requires_approval"] is True
    assert result["steps"][0]["command"] == {
        "kind": "focus_window",
        "target_id": "window-1",
    }
