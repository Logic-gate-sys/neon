import pytest

from neon_ai.model_routing import (
    Capability,
    ExecutionLocation,
    HardwareSnapshot,
    ModelProfile,
    ModelRouter,
    ResourcePolicy,
)
from neon_ai.providers import ModelProviderError
from neon_ai.routed_provider import RoutedModelProvider


class StubProvider:
    def __init__(self, result="plan"):
        self.result = result
        self.calls = 0

    def complete(self, *, system, prompt):
        self.calls += 1
        return self.result


def profile(model_id, *, location=ExecutionLocation.LOCAL, memory=1024, quality=0.8):
    return ModelProfile(
        model_id=model_id,
        capabilities=frozenset({Capability.REASONING}),
        location=location,
        estimated_memory_mb=memory,
        quality_score=quality,
    )


def hardware():
    return HardwareSnapshot(
        total_memory_mb=16_384,
        available_memory_mb=10_240,
        cpu_cores=8,
    )


def test_routes_planning_to_best_eligible_provider():
    small = StubProvider("small")
    strong = StubProvider("strong")
    routed = RoutedModelProvider(
        router=ModelRouter(ResourcePolicy(max_memory_mb=5_000)),
        candidates=(profile("small", quality=0.7), profile("strong", memory=3_000, quality=0.95)),
        providers={"small": small, "strong": strong},
        hardware_snapshot=hardware,
    )

    assert routed.complete(system="system", prompt="prompt") == "strong"
    assert small.calls == 0
    assert strong.calls == 1


def test_local_only_is_default_and_never_silently_uses_hosted_provider():
    hosted = StubProvider("hosted")
    routed = RoutedModelProvider(
        router=ModelRouter(ResourcePolicy(max_memory_mb=2_000)),
        candidates=(profile("hosted", location=ExecutionLocation.HOSTED, memory=0, quality=1.0),),
        providers={"hosted": hosted},
        hardware_snapshot=hardware,
    )

    with pytest.raises(ModelProviderError, match="No permitted reasoning model"):
        routed.complete(system="system", prompt="prompt")

    assert hosted.calls == 0


def test_explicit_model_preference_does_not_fall_back():
    preferred = StubProvider("preferred")
    alternative = StubProvider("alternative")
    routed = RoutedModelProvider(
        router=ModelRouter(ResourcePolicy(max_memory_mb=2_000)),
        candidates=(profile("preferred", memory=8_000), profile("alternative", quality=0.9)),
        providers={"preferred": preferred, "alternative": alternative},
        hardware_snapshot=hardware,
        preferred_model_id="preferred",
    )

    with pytest.raises(ModelProviderError, match="memory_budget_exceeded"):
        routed.complete(system="system", prompt="prompt")

    assert preferred.calls == 0
    assert alternative.calls == 0


def test_hardware_is_rechecked_for_each_planning_request():
    provider = StubProvider()
    snapshots = iter((
        hardware(),
        HardwareSnapshot(total_memory_mb=8_192, available_memory_mb=1_000, cpu_cores=4),
    ))
    routed = RoutedModelProvider(
        router=ModelRouter(ResourcePolicy(max_memory_mb=2_000)),
        candidates=(profile("local"),),
        providers={"local": provider},
        hardware_snapshot=lambda: next(snapshots),
    )

    assert routed.complete(system="s", prompt="p") == "plan"
    with pytest.raises(ModelProviderError, match="memory_budget_exceeded"):
        routed.complete(system="s", prompt="p")
    assert provider.calls == 1


def test_only_registered_provider_profiles_are_considered():
    provider = StubProvider()
    routed = RoutedModelProvider(
        router=ModelRouter(ResourcePolicy(max_memory_mb=2_000)),
        candidates=(profile("not-installed"),),
        providers={},
        hardware_snapshot=hardware,
    )

    with pytest.raises(ModelProviderError, match="no configured reasoning models"):
        routed.complete(system="s", prompt="p")
