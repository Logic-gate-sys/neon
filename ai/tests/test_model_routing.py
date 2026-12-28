import pytest

from neon_ai.model_routing import (
    Capability,
    ExecutionLocation,
    HardwareSnapshot,
    ModelProfile,
    ModelRouter,
    ResourcePolicy,
)


@pytest.fixture
def hardware():
    return HardwareSnapshot(
        total_memory_mb=16_384,
        available_memory_mb=10_240,
        cpu_cores=8,
        gpu_memory_mb=0,
    )


@pytest.fixture
def candidates():
    return (
        ModelProfile(
            model_id="reasoner-small",
            capabilities=frozenset({Capability.REASONING}),
            location=ExecutionLocation.LOCAL,
            estimated_memory_mb=1_800,
            quality_score=0.72,
        ),
        ModelProfile(
            model_id="reasoner-large",
            capabilities=frozenset({Capability.REASONING}),
            location=ExecutionLocation.LOCAL,
            estimated_memory_mb=7_000,
            quality_score=0.96,
        ),
        ModelProfile(
            model_id="vision-small",
            capabilities=frozenset({Capability.VISION}),
            location=ExecutionLocation.LOCAL,
            estimated_memory_mb=1_200,
            quality_score=0.70,
        ),
    )


def test_selects_highest_quality_model_that_fits_resource_budget(hardware, candidates):
    router = ModelRouter(ResourcePolicy(max_memory_mb=4_000))

    decision = router.select(Capability.REASONING, candidates, hardware)

    assert decision.selected.model_id == "reasoner-small"
    assert ("reasoner-large", "memory_budget_exceeded") in decision.rejected


def test_capability_mismatch_is_not_selected(hardware, candidates):
    router = ModelRouter(ResourcePolicy(max_memory_mb=4_000))

    decision = router.select(Capability.SPEECH_RECOGNITION, candidates, hardware)

    assert decision.selected is None
    assert all(reason == "capability_not_supported" for _, reason in decision.rejected)


def test_hosted_models_are_not_allowed_without_explicit_opt_in(hardware):
    hosted = ModelProfile(
        model_id="hosted-reasoner",
        capabilities=frozenset({Capability.REASONING}),
        location=ExecutionLocation.HOSTED,
        estimated_memory_mb=0,
        quality_score=0.99,
    )
    router = ModelRouter(ResourcePolicy(max_memory_mb=2_000))

    decision = router.select(Capability.REASONING, (hosted,), hardware)

    assert decision.selected is None
    assert decision.rejected == (("hosted-reasoner", "execution_location_not_allowed"),)


def test_hosted_model_can_be_selected_when_user_allows_it(hardware):
    hosted = ModelProfile(
        model_id="hosted-reasoner",
        capabilities=frozenset({Capability.REASONING}),
        location=ExecutionLocation.HOSTED,
        estimated_memory_mb=0,
        quality_score=0.99,
    )
    router = ModelRouter(ResourcePolicy(max_memory_mb=2_000))

    decision = router.select(
        Capability.REASONING,
        (hosted,),
        hardware,
        allowed_locations=frozenset({ExecutionLocation.LOCAL, ExecutionLocation.HOSTED}),
    )

    assert decision.selected.model_id == "hosted-reasoner"


def test_explicit_preference_does_not_silently_fall_back(hardware, candidates):
    router = ModelRouter(ResourcePolicy(max_memory_mb=4_000))

    decision = router.select(
        Capability.REASONING,
        candidates,
        hardware,
        preferred_model_id="reasoner-large",
    )

    assert decision.selected is None
    assert ("reasoner-large", "memory_budget_exceeded") in decision.rejected


def test_heavy_model_is_deferred_when_foreground_apps_are_under_pressure():
    hardware = HardwareSnapshot(
        total_memory_mb=32_768,
        available_memory_mb=20_000,
        cpu_cores=12,
        foreground_pressure=True,
    )
    model = ModelProfile(
        model_id="heavy-reasoner",
        capabilities=frozenset({Capability.REASONING}),
        location=ExecutionLocation.LOCAL,
        estimated_memory_mb=6_000,
        quality_score=0.98,
    )
    router = ModelRouter(ResourcePolicy(max_memory_mb=10_000))

    decision = router.select(Capability.REASONING, (model,), hardware)

    assert decision.selected is None
    assert decision.rejected == (("heavy-reasoner", "deferred_under_foreground_pressure"),)


def test_rejects_invalid_hardware_memory_snapshot():
    with pytest.raises(ValueError, match="cannot exceed"):
        HardwareSnapshot(
            total_memory_mb=8_192,
            available_memory_mb=9_000,
            cpu_cores=4,
        )


def test_gpu_requirement_uses_vram_estimate_not_system_ram_estimate():
    hardware = HardwareSnapshot(
        total_memory_mb=32_768,
        available_memory_mb=20_000,
        cpu_cores=12,
        gpu_memory_mb=2_000,
    )
    model = ModelProfile(
        model_id="gpu-vision",
        capabilities=frozenset({Capability.VISION}),
        location=ExecutionLocation.LOCAL,
        estimated_memory_mb=4_000,
        estimated_gpu_memory_mb=3_000,
        quality_score=0.9,
        requires_gpu=True,
        supports_cpu=False,
    )
    router = ModelRouter(ResourcePolicy(max_memory_mb=8_000))

    decision = router.select(Capability.VISION, (model,), hardware)

    assert decision.selected is None
    assert decision.rejected == (("gpu-vision", "gpu_requirement_not_met"),)


def test_rejects_non_finite_quality_scores():
    with pytest.raises(ValueError, match="Quality score"):
        ModelProfile(
            model_id="invalid-score",
            capabilities=frozenset({Capability.REASONING}),
            location=ExecutionLocation.LOCAL,
            estimated_memory_mb=1024,
            quality_score=float("nan"),
        )



def test_resource_pressure_defers_models_above_one_gib():
    hardware = HardwareSnapshot(
        total_memory_mb=16_384,
        available_memory_mb=10_000,
        cpu_cores=8,
        foreground_pressure=True,
    )
    model = ModelProfile(
        model_id="medium-reasoner",
        capabilities=frozenset({Capability.REASONING}),
        location=ExecutionLocation.LOCAL,
        estimated_memory_mb=2_048,
        quality_score=0.9,
    )

    decision = ModelRouter(ResourcePolicy(max_memory_mb=4_000)).select(
        Capability.REASONING,
        (model,),
        hardware,
    )

    assert decision.selected is None
    assert decision.rejected == (("medium-reasoner", "deferred_under_foreground_pressure"),)


def test_small_model_remains_eligible_under_resource_pressure():
    hardware = HardwareSnapshot(
        total_memory_mb=16_384,
        available_memory_mb=10_000,
        cpu_cores=8,
        foreground_pressure=True,
    )
    model = ModelProfile(
        model_id="tiny-reasoner",
        capabilities=frozenset({Capability.REASONING}),
        location=ExecutionLocation.LOCAL,
        estimated_memory_mb=1_024,
        quality_score=0.7,
    )

    decision = ModelRouter(ResourcePolicy(max_memory_mb=4_000)).select(
        Capability.REASONING,
        (model,),
        hardware,
    )

    assert decision.selected == model
