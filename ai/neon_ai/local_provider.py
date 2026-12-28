"""Planning provider backed by an already-installed local llama.cpp runtime."""
from __future__ import annotations

from dataclasses import dataclass

from .catalogue import CatalogueModel
from .providers import OpenAICompatibleProvider
from .runtime import LlamaCppRuntime


@dataclass(slots=True)
class LlamaCppPlanningProvider:
    model: CatalogueModel
    runtime: LlamaCppRuntime
    request_timeout_seconds: float = 90.0

    def complete(self, *, system: str, prompt: str) -> str:
        with self.runtime.activity(self.model) as session:
            provider = OpenAICompatibleProvider(
                model=self.model.profile.model_id,
                base_url=session.base_url,
                timeout_seconds=self.request_timeout_seconds,
            )
            return provider.complete(system=system, prompt=prompt)

    def shutdown(self) -> None:
        self.runtime.shutdown()
