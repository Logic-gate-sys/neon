"""Versioned, provider-neutral model catalogue loading and validation.

The catalogue contains metadata only. It never downloads, imports, or executes a
model. A later installer must require explicit user intent and verify artifacts.
"""
from __future__ import annotations

import json
import re
from dataclasses import dataclass
from pathlib import Path
from urllib.parse import urlparse

from .model_routing import Capability, ExecutionLocation, ModelProfile

_SCHEMA_VERSION = 1
_SHA256 = re.compile(r"^[a-f0-9]{64}$")
_REVISION = re.compile(r"^[a-f0-9]{40,64}$")
_FILENAME = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._+-]{0,254}$")
_MAX_MODELS_PER_CAPABILITY = 3


class CatalogueError(ValueError):
    """Raised when catalogue metadata is invalid or unsafe."""


@dataclass(frozen=True, slots=True)
class ModelArtifact:
    url: str
    filename: str
    size_bytes: int
    sha256: str

    def __post_init__(self) -> None:
        parsed = urlparse(self.url)
        if (
            parsed.scheme != "https"
            or not parsed.netloc
            or parsed.username is not None
            or parsed.password is not None
            or parsed.fragment
        ):
            raise CatalogueError("Model artifacts must use a credential-free absolute HTTPS URL.")
        if not _FILENAME.fullmatch(self.filename):
            raise CatalogueError("Artifact filename contains unsupported or unsafe characters.")
        if self.size_bytes <= 0:
            raise CatalogueError("Artifact size must be positive.")
        if not _SHA256.fullmatch(self.sha256):
            raise CatalogueError("Artifact SHA-256 must contain 64 lowercase hex characters.")


@dataclass(frozen=True, slots=True)
class CatalogueModel:
    profile: ModelProfile
    display_name: str
    description: str
    publisher: str
    repository: str
    revision: str
    license_id: str
    runtime: str
    artifacts: tuple[ModelArtifact, ...]

    def __post_init__(self) -> None:
        if not all(
            value.strip()
            for value in (
                self.display_name,
                self.description,
                self.publisher,
                self.repository,
                self.revision,
                self.license_id,
                self.runtime,
            )
        ):
            raise CatalogueError("Catalogue display, source, revision, license and runtime fields are required.")
        repository = urlparse(self.repository)
        if repository.scheme != "https" or not repository.netloc:
            raise CatalogueError("Model repositories must use an absolute HTTPS URL.")
        if not _REVISION.fullmatch(self.revision):
            raise CatalogueError("Model revision must be an immutable 40-64 character commit hash.")
        if not self.artifacts:
            raise CatalogueError("A downloadable catalogue model must declare verified artifacts.")
        if len({artifact.filename for artifact in self.artifacts}) != len(self.artifacts):
            raise CatalogueError("Artifact filenames must be unique within a model.")


@dataclass(frozen=True, slots=True)
class ModelCatalogue:
    version: int
    models: tuple[CatalogueModel, ...]

    def __post_init__(self) -> None:
        if self.version != _SCHEMA_VERSION:
            raise CatalogueError(f"Unsupported catalogue schema version: {self.version}.")
        ids = [model.profile.model_id for model in self.models]
        if len(ids) != len(set(ids)):
            raise CatalogueError("Model IDs must be unique.")
        counts = {capability: 0 for capability in Capability}
        for model in self.models:
            for capability in model.profile.capabilities:
                counts[capability] += 1
                if counts[capability] > _MAX_MODELS_PER_CAPABILITY:
                    raise CatalogueError(
                        f"Catalogue exceeds {_MAX_MODELS_PER_CAPABILITY} models "
                        f"for capability '{capability.value}'."
                    )

    def by_capability(self, capability: Capability) -> tuple[CatalogueModel, ...]:
        return tuple(
            model for model in self.models if capability in model.profile.capabilities
        )

    def get(self, model_id: str) -> CatalogueModel | None:
        return next(
            (model for model in self.models if model.profile.model_id == model_id),
            None,
        )


def load_catalogue(path: str | Path) -> ModelCatalogue:
    """Load a JSON catalogue from disk without touching model artifact URLs."""
    catalogue_path = Path(path)
    try:
        raw = json.loads(catalogue_path.read_text(encoding="utf-8"))
    except (OSError, UnicodeError, json.JSONDecodeError) as exc:
        raise CatalogueError(f"Could not read model catalogue: {exc}") from exc

    if not isinstance(raw, dict) or set(raw) != {"schema_version", "models"}:
        raise CatalogueError("Catalogue root must contain only schema_version and models.")
    if not isinstance(raw["schema_version"], int) or isinstance(raw["schema_version"], bool):
        raise CatalogueError("schema_version must be an integer.")
    if not isinstance(raw["models"], list):
        raise CatalogueError("models must be an array.")

    models = tuple(_parse_model(item) for item in raw["models"])
    return ModelCatalogue(version=raw["schema_version"], models=models)


def _parse_model(raw: object) -> CatalogueModel:
    if not isinstance(raw, dict):
        raise CatalogueError("Each catalogue model must be an object.")
    expected = {
        "id", "display_name", "description", "publisher", "repository",
        "revision", "license", "runtime", "capabilities", "location",
        "estimated_memory_mb", "estimated_gpu_memory_mb", "quality_score",
        "supports_cpu", "requires_gpu", "minimum_cpu_cores", "artifacts",
    }
    if set(raw) != expected:
        raise CatalogueError("Catalogue model fields do not match the supported format.")

    try:
        capability_values = _string_list(raw["capabilities"])
        if len(capability_values) != len(set(capability_values)):
            raise CatalogueError("Model capabilities must not contain duplicates.")
        capabilities = frozenset(Capability(value) for value in capability_values)
        profile = ModelProfile(
            model_id=_string(raw["id"]),
            capabilities=capabilities,
            location=ExecutionLocation(raw["location"]),
            estimated_memory_mb=_integer(raw["estimated_memory_mb"]),
            estimated_gpu_memory_mb=_integer(raw["estimated_gpu_memory_mb"]),
            quality_score=_number(raw["quality_score"]),
            supports_cpu=_boolean(raw["supports_cpu"]),
            requires_gpu=_boolean(raw["requires_gpu"]),
            minimum_cpu_cores=_integer(raw["minimum_cpu_cores"]),
        )
        artifacts_raw = raw["artifacts"]
        if not isinstance(artifacts_raw, list):
            raise CatalogueError("artifacts must be an array.")
        artifacts = tuple(
            ModelArtifact(
                url=_string(item["url"]),
                filename=_string(item["filename"]),
                size_bytes=_integer(item["size_bytes"]),
                sha256=_string(item["sha256"]),
            )
            for item in artifacts_raw
            if isinstance(item, dict) and set(item) == {"url", "filename", "size_bytes", "sha256"}
        )
        if len(artifacts) != len(artifacts_raw):
            raise CatalogueError("Every artifact must contain url, filename, size_bytes and sha256.")
        return CatalogueModel(
            profile=profile,
            display_name=_string(raw["display_name"]),
            description=_string(raw["description"]),
            publisher=_string(raw["publisher"]),
            repository=_string(raw["repository"]),
            revision=_string(raw["revision"]),
            license_id=_string(raw["license"]),
            runtime=_string(raw["runtime"]),
            artifacts=artifacts,
        )
    except (KeyError, TypeError, ValueError) as exc:
        if isinstance(exc, CatalogueError):
            raise
        raise CatalogueError(f"Invalid catalogue model: {exc}") from exc


def _string(value: object) -> str:
    if not isinstance(value, str) or not value.strip():
        raise CatalogueError("Expected a non-empty string.")
    return value


def _string_list(value: object) -> list[str]:
    if not isinstance(value, list) or not value:
        raise CatalogueError("Expected a non-empty string array.")
    return [_string(item) for item in value]


def _integer(value: object) -> int:
    if not isinstance(value, int) or isinstance(value, bool):
        raise CatalogueError("Expected an integer.")
    return value


def _number(value: object) -> float:
    if not isinstance(value, (int, float)) or isinstance(value, bool):
        raise CatalogueError("Expected a number.")
    return float(value)


def _boolean(value: object) -> bool:
    if not isinstance(value, bool):
        raise CatalogueError("Expected a boolean.")
    return value
