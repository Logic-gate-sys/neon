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
