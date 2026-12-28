"""Environment-driven construction of explicit local or hosted planning routes."""
from __future__ import annotations

import os
from pathlib import Path

from .catalogue import load_catalogue
from .hardware import current_hardware_snapshot
from .local_provider import LlamaCppPlanningProvider
from .model_routing import (
    Capability,
    ExecutionLocation,
    HardwareSnapshot,
    ModelProfile,
    ModelRouter,
    ResourcePolicy,
)
from .providers import ModelProviderError, OpenAICompatibleProvider
from .registry import InstalledModelRegistry
from .routed_provider import RoutedModelProvider
from .runtime import LlamaCppConfig, LlamaCppRuntime


def create_planning_provider_from_env() -> RoutedModelProvider:
    """Build the live planner route without silently changing execution location.

    Local execution is the default. Hosted execution is available only when
    NEON_MODEL_MODE=hosted is explicitly set and NEON_BASE_URL is configured.
    """
    mode = os.getenv("NEON_MODEL_MODE", "local").strip().lower()
    policy = ResourcePolicy(
        max_memory_mb=_env_int("NEON_MAX_MODEL_MEMORY_MB", 4096, minimum=1),
        reserve_memory_mb=_env_int("NEON_RESERVE_MEMORY_MB", 1536, minimum=0),
        allow_gpu=False,
        allow_battery_intensive_work=_env_bool("NEON_ALLOW_BATTERY_INTENSIVE_WORK", False),
    )
    router = ModelRouter(policy)

    if mode == "hosted":
        provider = OpenAICompatibleProvider.from_env()
        profile = ModelProfile(
            model_id=provider.model,
            capabilities=frozenset({Capability.REASONING}),
            location=ExecutionLocation.HOSTED,
            estimated_memory_mb=0,
            quality_score=0.9,
        )
        return RoutedModelProvider(
            router=router,
            candidates=(profile,),
            providers={profile.model_id: provider},
            hardware_snapshot=_hosted_snapshot,
            allowed_locations=frozenset({ExecutionLocation.HOSTED}),
            preferred_model_id=profile.model_id,
        )

    if mode != "local":
        raise ModelProviderError(
            "NEON_MODEL_MODE must be 'local' or 'hosted'; hosted mode is never selected implicitly."
        )

    catalogue_path = Path(
        os.getenv(
            "NEON_MODEL_CATALOGUE",
            str(Path(__file__).resolve().parent / "data" / "models.json"),
        )
    ).expanduser()
    model_root = Path(
        os.getenv("NEON_MODEL_DIR", str(Path.home() / ".neon" / "models"))
    ).expanduser()
    catalogue = load_catalogue(catalogue_path)
    registry = InstalledModelRegistry(model_root)
    installed = registry.available_models(catalogue, Capability.REASONING)
    local_models = tuple(
        model
        for model in installed
        if model.profile.location is ExecutionLocation.LOCAL
        and model.runtime == "llama.cpp"
    )
    if not local_models:
        raise ModelProviderError(
            "No verified local reasoning model is installed. Choose a model from "
            "Neon's catalogue and install it explicitly; Neon will not switch to hosted inference."
        )

    executable = os.getenv("NEON_LLAMA_SERVER")
    if not executable:
        raise ModelProviderError(
            "NEON_LLAMA_SERVER must point to an already-installed llama-server executable."
        )

    hardware = current_hardware_snapshot()
    runtime = LlamaCppRuntime(
        registry,
        LlamaCppConfig(
            executable=executable,
            context_size=_env_int("NEON_MODEL_CONTEXT_SIZE", 4096, minimum=1),
            threads=_env_int(
                "NEON_MODEL_THREADS",
                max(1, min(hardware.cpu_cores - 1, 4)),
                minimum=1,
            ),
            gpu_layers=_env_int("NEON_MODEL_GPU_LAYERS", 0, minimum=0),
            startup_timeout_seconds=_env_float("NEON_MODEL_STARTUP_TIMEOUT", 120.0),
            idle_timeout_seconds=_env_nonnegative_float(
                "NEON_MODEL_IDLE_TIMEOUT_SECONDS", 300.0
            ),
        ),
    )
    timeout = _env_float("NEON_MODEL_TIMEOUT", 90.0)
    providers = {
        model.profile.model_id: LlamaCppPlanningProvider(
            model=model,
            runtime=runtime,
            request_timeout_seconds=timeout,
        )
        for model in local_models
    }
    return RoutedModelProvider(
        router=router,
        candidates=tuple(model.profile for model in local_models),
        providers=providers,
        hardware_snapshot=current_hardware_snapshot,
        allowed_locations=frozenset({ExecutionLocation.LOCAL}),
        preferred_model_id=os.getenv("NEON_MODEL") or None,
    )


def _hosted_snapshot() -> HardwareSnapshot:
    # Hosted admission does not consume local inference memory or GPU capacity.
    return HardwareSnapshot(total_memory_mb=1, available_memory_mb=1, cpu_cores=1)


def _env_int(name: str, default: int, *, minimum: int) -> int:
    raw = os.getenv(name)
    try:
        value = default if raw is None else int(raw)
    except ValueError as exc:
        raise ModelProviderError(f"{name} must be an integer.") from exc
    if value < minimum:
        raise ModelProviderError(f"{name} must be at least {minimum}.")
    return value


def _env_float(name: str, default: float) -> float:
    raw = os.getenv(name)
    try:
        value = default if raw is None else float(raw)
    except ValueError as exc:
        raise ModelProviderError(f"{name} must be a number.") from exc
    if value <= 0:
        raise ModelProviderError(f"{name} must be positive.")
    return value



def _env_bool(name: str, default: bool) -> bool:
    raw = os.getenv(name)
    if raw is None:
        return default
    value = raw.strip().lower()
    if value in {"1", "true", "yes", "on"}:
        return True
    if value in {"0", "false", "no", "off"}:
        return False
    raise ModelProviderError(f"{name} must be a boolean value.")



def _env_nonnegative_float(name: str, default: float) -> float:
    raw = os.getenv(name)
    try:
        value = default if raw is None else float(raw)
    except ValueError as exc:
        raise ModelProviderError(f"{name} must be a number.") from exc
    if value < 0:
        raise ModelProviderError(f"{name} must not be negative.")
    return value
