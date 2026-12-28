"""Connect model routing to the existing planning-provider boundary."""
from __future__ import annotations

from collections.abc import Callable, Mapping
from dataclasses import dataclass

from .model_routing import (
    Capability,
    ExecutionLocation,
    HardwareSnapshot,
    ModelProfile,
    ModelRouter,
)
from .providers import ModelProvider, ModelProviderError


@dataclass(slots=True)
class RoutedModelProvider:
    """Select a planning model for each request using fresh hardware context.

    The provider map is explicit. Hosted execution is disabled by default, and
    a preferred model that cannot run fails rather than silently falling back.
    """

    router: ModelRouter
    candidates: tuple[ModelProfile, ...]
    providers: Mapping[str, ModelProvider]
    hardware_snapshot: Callable[[], HardwareSnapshot]
    allowed_locations: frozenset[ExecutionLocation] = frozenset(
        {ExecutionLocation.LOCAL}
    )
    preferred_model_id: str | None = None

    def complete(self, *, system: str, prompt: str) -> str:
        available = tuple(
            profile for profile in self.candidates
            if profile.model_id in self.providers
        )
        if self.preferred_model_id and not any(
            profile.model_id == self.preferred_model_id for profile in available
        ):
            raise ModelProviderError(
                f"Preferred model '{self.preferred_model_id}' is not installed or has no configured provider."
            )
        decision = self.router.select(
            Capability.REASONING,
            available,
            self.hardware_snapshot(),
            allowed_locations=self.allowed_locations,
            preferred_model_id=self.preferred_model_id,
        )
        if decision.selected is None:
            reasons = ", ".join(
                f"{model_id}: {reason}" for model_id, reason in decision.rejected
            ) or "no configured reasoning models"
            raise ModelProviderError(
                "No permitted reasoning model is currently eligible "
                f"(memory budget {decision.memory_budget_mb} MiB; {reasons})."
            )

        provider = self.providers[decision.selected.model_id]
        try:
            return provider.complete(system=system, prompt=prompt)
        except ModelProviderError:
            raise
        except Exception as exc:
            raise ModelProviderError(
                f"Selected model '{decision.selected.model_id}' failed: {exc}"
            ) from exc


    def shutdown(self) -> None:
        """Release resources owned by configured providers after a planning request."""
        seen: set[int] = set()
        for provider in self.providers.values():
            resource = getattr(provider, "runtime", provider)
            identity = id(resource)
            if identity in seen:
                continue
            seen.add(identity)
            shutdown = getattr(provider, "shutdown", None)
            if callable(shutdown):
                shutdown()
