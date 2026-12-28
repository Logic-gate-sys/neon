import json
from io import BytesIO, StringIO, TextIOWrapper

from neon_ai import bridge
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
            "accessibility_elements": [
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
            ],
            "warnings": [],
        },
    }

    class CapturingProvider(FakeProvider):
        def __init__(self):
            self.context = None

        def complete(self, *, system: str, prompt: str) -> str:
            self.context = json.loads(prompt)
            return super().complete(system=system, prompt=prompt)

    provider = CapturingProvider()
    result = plan_from_payload(payload, provider)

    assert provider.context["accessibility_elements"][0]["label"] == "Save"
    assert result["protocol_version"] == "v1"
    assert result["task_id"] == "task-01"
    assert result["steps"][0]["requires_approval"] is True
    assert result["steps"][0]["command"] == {
        "kind": "focus_window",
        "target_id": "window-1",
    }



def test_persistent_worker_reuses_provider_and_shuts_it_down_on_eof(monkeypatch):
    class PersistentProvider(FakeProvider):
        def __init__(self):
            self.calls = 0
            self.shutdown_calls = 0

        def complete(self, *, system: str, prompt: str) -> str:
            self.calls += 1
            return super().complete(system=system, prompt=prompt)

        def shutdown(self):
            self.shutdown_calls += 1

    payload = {
        "request": {
            "task_id": "task-01",
            "goal": "Focus the selected window",
            "context": {
                "selected_targets": [{"target_id": "window-1"}],
                "constraints": [],
            },
        },
        "observed_context": {
            "targets": [{
                "target_id": "window-1",
                "application": "editor.exe",
                "title": "Draft",
                "content_excerpt": None,
            }],
        },
    }
    line = json.dumps(payload).encode("utf-8") + b"\n"
    provider = PersistentProvider()
    stdout = TextIOWrapper(BytesIO(), encoding="utf-8")
    monkeypatch.setattr(bridge.sys, "stdin", TextIOWrapper(BytesIO(line + line)))
    monkeypatch.setattr(bridge.sys, "stdout", stdout)
    monkeypatch.setattr(bridge.sys, "stderr", StringIO())
    monkeypatch.setattr(bridge, "create_planning_provider_from_env", lambda: provider)

    assert bridge.main() == 0

    output = stdout.buffer.getvalue().decode("utf-8").splitlines()
    assert len(output) == 2
    assert all(json.loads(item)["task_id"] == "task-01" for item in output)
    assert provider.calls == 2
    assert provider.shutdown_calls == 1
