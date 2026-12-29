import pytest

from neon_ai.runtime import CapabilityRuntime, LocalRuntimeError, SharedLiveContext


def test_context_operations_share_bounded_live_context():
    context = SharedLiveContext(max_events=2)
    runtime = CapabilityRuntime(context=context)

    runtime.dispatch("context.append", {"source": "interact", "content": "Selected PDF"})
    runtime.dispatch("context.append", {"source": "conversation", "content": "Page 4"})
    runtime.dispatch("context.append", {"source": "voice", "content": "Explain this"})
    events = runtime.dispatch("context.snapshot", {})["events"]

    assert [event["source"] for event in events] == ["conversation", "voice"]


def test_grounding_operation_fails_clearly_when_directml_adapter_is_not_configured():
    runtime = CapabilityRuntime()

    with pytest.raises(LocalRuntimeError, match="not configured"):
        runtime.dispatch("grounding.detect", {"frame_id": "frame-1", "changed_regions": []})

def test_skill_verification_requires_executor_replay_verifier():
    from neon_ai.learning import DemonstrationEvent

    runtime = CapabilityRuntime(skill_verifier=lambda skill: len(skill.steps) == 1)
    skill = runtime.learning.propose_skill(
        "editor", "Save project", [DemonstrationEvent("editor", "click", "button", "Save")]
    )

    result = runtime.dispatch("learning.skill.verify", {"skill_id": skill.skill_id})

    assert result == {
        "skill_id": skill.skill_id, "status": "verified", "verified": True,
        "evidence_id": None,
    }


def test_bridge_dispatches_visual_generation_without_starting_planner():
    from neon_ai.bridge import dispatch_from_payload

    result = dispatch_from_payload({
        "operation": "generation.create",
        "payload": {
            "spec": {
                "spec_id": "bridge-visual",
                "title": "Generated plot",
                "components": [{"id": "plot", "type": "plot", "points": [[0, 1]]}],
                "bindings": [],
            }
        },
    })

    assert result["visual_spec"]["spec_id"] == "bridge-visual"


def test_executor_replay_evidence_can_verify_a_proposed_skill():
    from neon_ai.learning import DemonstrationEvent

    runtime = CapabilityRuntime()
    skill = runtime.learning.propose_skill(
        "editor", "Save", [DemonstrationEvent("editor", "click", "button", "Save")]
    )

    result = runtime.dispatch("learning.skill.verify", {
        "skill_id": skill.skill_id,
        "executor_verification": {
            "evidence_id": "replay-42",
            "outcomes": [{"verified": True}],
        },
    })

    assert result["verified"] is True
    assert result["evidence_id"] == "replay-42"
