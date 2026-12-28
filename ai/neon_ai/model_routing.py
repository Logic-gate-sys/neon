"""Hardware-aware, provider-neutral model selection primitives.

This module deliberately contains no model SDK, runtime, OS API, or network
code. It lets the AI layer select a compatible model without coupling the
harness to a model family or inference provider.
"""
from __future__ import annotations

from dataclasses import dataclass
from enum import StrEnum
from math import isfinite


class Capability(StrEnum):
    REASONING = "reasoning"
    VISION = "vision"
    SPEECH_RECOGNITION = "speech_recognition"
    SPEECH_GENERATION = "speech_generation"
    EMBEDDINGS = "embeddings"


class ExecutionLocation(StrEnum):
    LOCAL = "local"
    HOSTED = "hosted"


@dataclass(frozen=True, slots=True)
class HardwareSnapshot:
    """A point-in-time resource snapshot supplied by a platform adapter."""

    total_memory_mb: int
    available_memory_mb: int
    cpu_cores: int
    gpu_memory_mb: int = 0
    on_battery: bool = False
    battery_saver: bool = False
    foreground_pressure: bool = False

    def __post_init__(self) -> None:
        if self.total_memory_mb <= 0 or self.available_memory_mb < 0:
            raise ValueError("Memory values must be positive or zero as appropriate.")
        if self.available_memory_mb > self.total_memory_mb:
            raise ValueError("Available memory cannot exceed total memory.")
        if self.cpu_cores <= 0 or self.gpu_memory_mb < 0:
            raise ValueError("CPU cores must be positive and GPU memory non-negative.")


@dataclass(frozen=True, slots=True)
class ResourcePolicy:
    """Limits Neon to a deliberate share of currently available resources."""

    max_memory_mb: int
    reserve_memory_mb: int = 1536
    allow_gpu: bool = True
    allow_battery_intensive_work: bool = False

    def __post_init__(self) -> None:
        if self.max_memory_mb <= 0 or self.reserve_memory_mb < 0:
            raise ValueError("Resource limits must be positive and reserve non-negative.")


@dataclass(frozen=True, slots=True)
class ModelProfile:
    """Curated metadata required to decide whether a model is usable."""

    model_id: str
    capabilities: frozenset[Capability]
    location: ExecutionLocation
    estimated_memory_mb: int
    quality_score: float
    supports_cpu: bool = True
    requires_gpu: bool = False
    estimated_gpu_memory_mb: int = 0
    minimum_cpu_cores: int = 1

    def __post_init__(self) -> None:
        if not self.model_id.strip():
            raise ValueError("A model ID is required.")
        if not self.capabilities:
            raise ValueError("A model must declare at least one capability.")
        if (
            self.estimated_memory_mb < 0
            or self.estimated_gpu_memory_mb < 0
            or self.minimum_cpu_cores <= 0
        ):
            raise ValueError("Model resource requirements are invalid.")
        if not isfinite(self.quality_score) or not 0.0 <= self.quality_score <= 1.0:
            raise ValueError("Quality score must be between zero and one.")


@dataclass(frozen=True, slots=True)
class ModelDecision:
    selected: ModelProfile | None
    available_memory_mb: int
    memory_budget_mb: int
    rejected: tuple[tuple[str, str], ...]


class ModelRouter:
    """Selects the strongest eligible candidate within the user's resource policy."""

    def __init__(self, policy: ResourcePolicy) -> None:
        self._policy = policy

    def select(
        self,
        capability: Capability,
        candidates: tuple[ModelProfile, ...],
        hardware: HardwareSnapshot,
        *,
        allowed_locations: frozenset[ExecutionLocation] = frozenset(
            {ExecutionLocation.LOCAL}
        ),
        preferred_model_id: str | None = None,
    ) -> ModelDecision:
        reserve = max(
            self._policy.reserve_memory_mb,
            int(hardware.total_memory_mb * 0.12),
        )
        available = max(0, hardware.available_memory_mb - reserve)
        budget = min(self._policy.max_memory_mb, available)
        eligible: list[ModelProfile] = []
        rejected: list[tuple[str, str]] = []

        for model in candidates:
            reason = self._ineligibility_reason(
                model, capability, hardware, budget, allowed_locations
            )
            if reason:
                rejected.append((model.model_id, reason))
            else:
                eligible.append(model)

        if preferred_model_id:
            preferred = next(
                (model for model in eligible if model.model_id == preferred_model_id),
                None,
            )
            if preferred is not None:
                selected = preferred
            else:
                selected = None
        else:
            selected = max(
                eligible,
                key=lambda model: (
                    model.quality_score,
                    model.location is ExecutionLocation.LOCAL,
                ),
                default=None,
            )

        return ModelDecision(
            selected=selected,
            available_memory_mb=available,
            memory_budget_mb=budget,
            rejected=tuple(rejected),
        )

    def _ineligibility_reason(
        self,
        model: ModelProfile,
        capability: Capability,
        hardware: HardwareSnapshot,
        budget: int,
        allowed_locations: frozenset[ExecutionLocation],
    ) -> str | None:
        if capability not in model.capabilities:
            return "capability_not_supported"
        if model.location not in allowed_locations:
            return "execution_location_not_allowed"
        if model.location is ExecutionLocation.LOCAL:
            if model.estimated_memory_mb > budget:
                return "memory_budget_exceeded"
            if model.requires_gpu and (
                not self._policy.allow_gpu
                or hardware.gpu_memory_mb < model.estimated_gpu_memory_mb
            ):
                return "gpu_requirement_not_met"
            if not model.requires_gpu and not model.supports_cpu and hardware.gpu_memory_mb <= 0:
                return "no_supported_compute_device"
            if hardware.cpu_cores < model.minimum_cpu_cores:
                return "cpu_requirement_not_met"
            if (
                (hardware.battery_saver or hardware.on_battery)
                and not self._policy.allow_battery_intensive_work
                and model.estimated_memory_mb > 2048
            ):
                return "deferred_on_battery"
            if hardware.foreground_pressure and model.estimated_memory_mb > 1024:
                return "deferred_under_foreground_pressure"
        return None
