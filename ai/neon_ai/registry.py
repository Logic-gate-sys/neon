"""Local registry for user-installed, checksum-verified model artifacts.

This module never downloads, deletes, imports, or executes model files.
Installation is an explicit caller action; registration verifies bytes already
present inside Neon's managed model directory.
"""
from __future__ import annotations

import hashlib
import json
import os
import re
import tempfile
from dataclasses import dataclass
from datetime import UTC, datetime
from pathlib import Path, PurePosixPath

from .catalogue import CatalogueModel, ModelArtifact, ModelCatalogue
from .model_routing import Capability

_REGISTRY_VERSION = 1
_MODEL_ID = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$")
_ARTIFACT_FILENAME = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._+-]{0,254}$")


class RegistryError(ValueError):
    """Raised when installed model metadata or files are invalid."""


@dataclass(frozen=True, slots=True)
class InstalledArtifact:
    filename: str
    relative_path: str
    size_bytes: int
    sha256: str


@dataclass(frozen=True, slots=True)
class InstalledModel:
    model_id: str
    display_name: str
    revision: str
    license_id: str
    runtime: str
    capabilities: tuple[str, ...]
    installed_at: str
    artifacts: tuple[InstalledArtifact, ...]


class InstalledModelRegistry:
    """Persists verified model metadata under a user-selected model directory."""

    def __init__(self, model_root: str | Path, registry_path: str | Path | None = None):
        self.model_root = Path(model_root).expanduser().resolve()
        self.model_root.mkdir(parents=True, exist_ok=True)
        self.registry_path = (
            Path(registry_path).expanduser().resolve()
            if registry_path is not None
            else self.model_root / "registry.json"
        )
        try:
            self.registry_path.relative_to(self.model_root)
        except ValueError as exc:
            raise RegistryError("Registry file must be located inside the managed model directory.") from exc
        self.registry_path.parent.mkdir(parents=True, exist_ok=True)

    def list_models(self) -> tuple[InstalledModel, ...]:
        return tuple(self._read().values())

    def get(self, model_id: str) -> InstalledModel | None:
        return self._read().get(model_id)

    def register_verified_artifact(
        self,
        model: CatalogueModel,
        artifact: ModelArtifact,
        file_path: str | Path,
    ) -> InstalledModel:
        """Register one artifact only after matching its catalogue size and digest."""
        model_id = model.profile.model_id
        if not _MODEL_ID.fullmatch(model_id):
            raise RegistryError("Model ID contains characters unsafe for a managed directory.")
        if artifact not in model.artifacts:
            raise RegistryError("Artifact is not declared by this catalogue model.")

        resolved = Path(file_path).expanduser().resolve(strict=True)
        try:
            relative = resolved.relative_to(self.model_root)
        except ValueError as exc:
            raise RegistryError("Model artifact must be inside the managed model directory.") from exc
        if not resolved.is_file():
            raise RegistryError("Model artifact must be a regular file.")
        if relative.parts[0] != model_id or resolved.name != artifact.filename:
            raise RegistryError("Artifact must be stored under its model ID using its catalogue filename.")

        size = resolved.stat().st_size
        if size != artifact.size_bytes:
            raise RegistryError(
                f"Artifact size mismatch: expected {artifact.size_bytes}, received {size}."
            )
        digest = _sha256(resolved)
        if digest != artifact.sha256:
            raise RegistryError("Artifact SHA-256 does not match the catalogue.")

        models = self._read()
        existing = models.get(model_id)
        if existing is not None and existing.revision != model.revision:
            raise RegistryError(
                "A different revision is already registered; remove its registry entry before updating."
            )

        installed_artifact = InstalledArtifact(
            filename=artifact.filename,
            relative_path=relative.as_posix(),
            size_bytes=size,
            sha256=digest,
        )
        artifacts = {
            item.relative_path: item
            for item in (existing.artifacts if existing is not None else ())
        }
        artifacts[installed_artifact.relative_path] = installed_artifact
        installed = InstalledModel(
            model_id=model_id,
            display_name=model.display_name,
            revision=model.revision,
            license_id=model.license_id,
            runtime=model.runtime,
            capabilities=tuple(sorted(capability.value for capability in model.profile.capabilities)),
            installed_at=existing.installed_at if existing is not None else datetime.now(UTC).isoformat(),
            artifacts=tuple(sorted(artifacts.values(), key=lambda item: item.relative_path)),
        )
        models[model_id] = installed
        self._write(models)
        return installed

    def verify(self, model_id: str) -> bool:
        """Re-check every registered artifact; missing or modified files return False."""
        model = self.get(model_id)
        return self._verify_installed_model(model) if model is not None else False

    def available_models(
        self,
        catalogue: ModelCatalogue,
        capability: Capability | None = None,
    ) -> tuple[CatalogueModel, ...]:
        """Return catalogue models that are installed, current and byte-verified."""
        available = []
        for installed in self._read().values():
            candidate = catalogue.get(installed.model_id)
            if candidate is None:
                continue
            expected_capabilities = tuple(
                sorted(value.value for value in candidate.profile.capabilities)
            )
            expected_artifacts = {artifact.filename for artifact in candidate.artifacts}
            registered_artifacts = {artifact.filename for artifact in installed.artifacts}
            if (
                installed.revision != candidate.revision
                or installed.license_id != candidate.license_id
                or installed.runtime != candidate.runtime
                or installed.capabilities != expected_capabilities
                or not expected_artifacts.issubset(registered_artifacts)
                or (capability is not None and capability.value not in expected_capabilities)
            ):
                continue
            if self._verify_installed_model(installed):
                available.append(candidate)
        return tuple(available)

    def _verify_installed_model(self, model: InstalledModel) -> bool:
        for artifact in model.artifacts:
            relative = PurePosixPath(artifact.relative_path)
            if (
                relative.is_absolute()
                or ".." in relative.parts
                or "\\" in artifact.relative_path
                or not relative.parts
                or relative.parts[0] != model.model_id
                or relative.name != artifact.filename
            ):
                return False
            path = (self.model_root / Path(*relative.parts)).resolve()
            try:
                path.relative_to(self.model_root)
            except ValueError:
                return False
            if not path.is_file() or path.stat().st_size != artifact.size_bytes:
                return False
            if _sha256(path) != artifact.sha256:
                return False
        return bool(model.artifacts)

    def unregister(self, model_id: str) -> bool:
        """Remove registry metadata only; model files are deliberately untouched."""
        models = self._read()
        if model_id not in models:
            return False
        del models[model_id]
        self._write(models)
        return True

    def _read(self) -> dict[str, InstalledModel]:
        if not self.registry_path.exists():
            return {}
        try:
            raw = json.loads(self.registry_path.read_text(encoding="utf-8"))
        except (OSError, UnicodeError, json.JSONDecodeError) as exc:
            raise RegistryError(f"Could not read installed model registry: {exc}") from exc
        if not isinstance(raw, dict) or set(raw) != {"version", "models"}:
            raise RegistryError("Installed registry has an invalid root structure.")
        if raw["version"] != _REGISTRY_VERSION or not isinstance(raw["models"], list):
            raise RegistryError("Installed registry version or models array is invalid.")

        models: dict[str, InstalledModel] = {}
        for item in raw["models"]:
            model = _parse_installed_model(item)
            if model.model_id in models:
                raise RegistryError("Installed registry contains duplicate model IDs.")
            for artifact in model.artifacts:
                relative = PurePosixPath(artifact.relative_path)
                if (
                    relative.is_absolute()
                    or ".." in relative.parts
                    or "\\" in artifact.relative_path
                    or not relative.parts
                    or relative.parts[0] != model.model_id
                    or relative.name != artifact.filename
                ):
                    raise RegistryError("Installed registry contains an unsafe artifact path.")
            models[model.model_id] = model
        return models

    def _write(self, models: dict[str, InstalledModel]) -> None:
        payload = {
            "version": _REGISTRY_VERSION,
            "models": [
                {
                    "model_id": model.model_id,
                    "display_name": model.display_name,
                    "revision": model.revision,
                    "license_id": model.license_id,
                    "runtime": model.runtime,
                    "capabilities": list(model.capabilities),
                    "installed_at": model.installed_at,
                    "artifacts": [
                        {
                            "filename": artifact.filename,
                            "relative_path": artifact.relative_path,
                            "size_bytes": artifact.size_bytes,
                            "sha256": artifact.sha256,
                        }
                        for artifact in model.artifacts
                    ],
                }
                for model in sorted(models.values(), key=lambda entry: entry.model_id)
            ],
        }
        temporary_path: str | None = None
        try:
            with tempfile.NamedTemporaryFile(
                mode="w",
                encoding="utf-8",
                dir=self.registry_path.parent,
                prefix=".registry-",
                suffix=".tmp",
                delete=False,
            ) as temporary:
                temporary_path = temporary.name
                json.dump(payload, temporary, indent=2, sort_keys=True)
                temporary.write("\n")
                temporary.flush()
                os.fsync(temporary.fileno())
            os.replace(temporary_path, self.registry_path)
        except OSError as exc:
            raise RegistryError(f"Could not persist installed model registry: {exc}") from exc
        finally:
            if temporary_path is not None and os.path.exists(temporary_path):
                os.unlink(temporary_path)


def _parse_installed_model(raw: object) -> InstalledModel:
    if not isinstance(raw, dict) or set(raw) != {
        "model_id", "display_name", "revision", "license_id", "runtime",
        "capabilities", "installed_at", "artifacts",
    }:
        raise RegistryError("Installed model entry has an invalid structure.")
    try:
        if not _MODEL_ID.fullmatch(_required_string(raw["model_id"])):
            raise RegistryError("Installed model ID is invalid.")
        if not isinstance(raw["capabilities"], list) or not all(
            isinstance(value, str) and value for value in raw["capabilities"]
        ):
            raise RegistryError("Installed model capabilities are invalid.")
        if not isinstance(raw["artifacts"], list):
            raise RegistryError("Installed model artifacts must be an array.")
        artifacts = []
        for item in raw["artifacts"]:
            if not isinstance(item, dict) or set(item) != {
                "filename", "relative_path", "size_bytes", "sha256"
            }:
                raise RegistryError("Installed artifact entry has an invalid structure.")
            if not isinstance(item["size_bytes"], int) or isinstance(item["size_bytes"], bool) or item["size_bytes"] <= 0:
                raise RegistryError("Installed artifact size is invalid.")
            if not isinstance(item["sha256"], str) or not re.fullmatch(r"[a-f0-9]{64}", item["sha256"]):
                raise RegistryError("Installed artifact digest is invalid.")
            filename = _required_string(item["filename"])
            if not _ARTIFACT_FILENAME.fullmatch(filename):
                raise RegistryError("Installed artifact filename is invalid.")
            artifacts.append(InstalledArtifact(
                filename=filename,
                relative_path=_required_string(item["relative_path"]),
                size_bytes=item["size_bytes"],
                sha256=item["sha256"],
            ))
        return InstalledModel(
            model_id=raw["model_id"],
            display_name=_required_string(raw["display_name"]),
            revision=_required_string(raw["revision"]),
            license_id=_required_string(raw["license_id"]),
            runtime=_required_string(raw["runtime"]),
            capabilities=tuple(raw["capabilities"]),
            installed_at=_required_string(raw["installed_at"]),
            artifacts=tuple(artifacts),
        )
    except (KeyError, TypeError) as exc:
        raise RegistryError(f"Installed model entry is invalid: {exc}") from exc


def _required_string(value: object) -> str:
    if not isinstance(value, str) or not value.strip():
        raise RegistryError("Expected a non-empty registry string.")
    return value


def _sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as source:
        for chunk in iter(lambda: source.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()
