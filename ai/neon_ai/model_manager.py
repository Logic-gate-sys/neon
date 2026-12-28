"""High-level model catalogue and explicit install operations for the UI layer."""
from __future__ import annotations

from collections.abc import Callable
from dataclasses import dataclass

from .catalogue import CatalogueModel, ModelCatalogue
from .downloader import DownloadCancelled, DownloadError, DownloadResult, ModelDownloadManager
from .model_routing import Capability, ExecutionLocation
from .registry import InstalledModel, InstalledModelRegistry, RegistryError


class ModelManagerError(RuntimeError):
    """A catalogue or explicit model-management operation could not complete."""


@dataclass(frozen=True, slots=True)
class ModelAvailability:
    model: CatalogueModel
    installed: bool
    verified: bool
    installed_artifacts: tuple[str, ...]
    missing_artifacts: tuple[str, ...]


@dataclass(frozen=True, slots=True)
class ModelInstallResult:
    installed_model: InstalledModel
    download: DownloadResult


class ModelManager:
    """Read catalogue state and perform only explicitly requested model installs."""

    def __init__(
        self,
        catalogue: ModelCatalogue,
        registry: InstalledModelRegistry,
        downloader: ModelDownloadManager,
    ) -> None:
        self.catalogue = catalogue
        self.registry = registry
        self.downloader = downloader

    def list_models(
        self,
        capability: Capability | None = None,
    ) -> tuple[ModelAvailability, ...]:
        """Describe catalogue entries and verified local installation state."""
        results = []
        for model in self.catalogue.models:
            if capability is not None and capability not in model.profile.capabilities:
                continue
            installed = self.registry.get(model.profile.model_id)
            matching_revision = installed is not None and (
                installed.revision == model.revision
                and installed.license_id == model.license_id
                and installed.runtime == model.runtime
                and installed.capabilities
                == tuple(sorted(value.value for value in model.profile.capabilities))
            )
            installed_files = (
                {artifact.filename for artifact in installed.artifacts}
                if matching_revision and installed is not None
                else set()
            )
            missing_artifacts = tuple(
                artifact.filename
                for artifact in model.artifacts
                if artifact.filename not in installed_files
            )
            verified = bool(
                matching_revision
                and not missing_artifacts
                and self.registry.verify(model.profile.model_id)
            )
            results.append(
                ModelAvailability(
                    model=model,
                    installed=verified,
                    verified=verified,
                    installed_artifacts=tuple(sorted(installed_files)),
                    missing_artifacts=missing_artifacts,
                )
            )
        return tuple(results)

    def download_and_register(
        self,
        model_id: str,
        artifact_filename: str,
        *,
        progress: Callable[[int, int], None] | None = None,
        cancelled: Callable[[], bool] | None = None,
        resume: bool = True,
    ) -> ModelInstallResult:
        """Download and register one artifact after an explicit caller request."""
        model = self.catalogue.get(model_id)
        if model is None:
            raise ModelManagerError(f"Model '{model_id}' is not in the current catalogue.")
        if model.profile.location is not ExecutionLocation.LOCAL:
            raise ModelManagerError("Only local catalogue models can be downloaded.")
        artifact = next(
            (item for item in model.artifacts if item.filename == artifact_filename),
            None,
        )
        if artifact is None:
            raise ModelManagerError(
                f"Artifact '{artifact_filename}' is not declared by model '{model_id}'."
            )

        existing = self.registry.get(model_id)
        if existing is not None and existing.revision != model.revision:
            raise ModelManagerError(
                "A different model revision is registered; remove its registry entry before updating."
            )
        try:
            download = self.downloader.download_artifact(
                model,
                artifact,
                progress=progress,
                cancelled=cancelled,
                resume=resume,
            )
            installed = self.registry.register_verified_artifact(
                model,
                artifact,
                download.path,
            )
        except DownloadCancelled:
            raise
        except (DownloadError, OSError, RegistryError) as exc:
            raise ModelManagerError(str(exc)) from exc
        return ModelInstallResult(installed_model=installed, download=download)

    def verify_model(self, model_id: str) -> bool:
        """Return true only for a registered model whose files still verify."""
        model = self.catalogue.get(model_id)
        if model is None:
            return False
        installed = self.registry.get(model_id)
        if (
            installed is None
            or installed.revision != model.revision
            or installed.license_id != model.license_id
            or installed.runtime != model.runtime
            or installed.capabilities
            != tuple(sorted(value.value for value in model.profile.capabilities))
            or not {
                artifact.filename for artifact in model.artifacts
            }.issubset({artifact.filename for artifact in installed.artifacts})
        ):
            return False
        return self.registry.verify(model_id)

    def remove_registration(self, model_id: str) -> bool:
        """Remove local metadata only; this never deletes model files."""
        return self.registry.unregister(model_id)
