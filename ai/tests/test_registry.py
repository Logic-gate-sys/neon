import hashlib

import pytest

from neon_ai.catalogue import CatalogueModel, ModelArtifact, ModelCatalogue
from neon_ai.model_routing import Capability, ExecutionLocation, ModelProfile
from neon_ai.registry import InstalledModelRegistry, RegistryError


def catalogue_model(data):
    artifact = ModelArtifact(
        url="https://models.example.org/test.gguf",
        filename="weights.gguf",
        size_bytes=len(data),
        sha256=hashlib.sha256(data).hexdigest(),
    )
    profile = ModelProfile(
        model_id="sample-reasoner",
        capabilities=frozenset({Capability.REASONING}),
        location=ExecutionLocation.LOCAL,
        estimated_memory_mb=1024,
        quality_score=0.7,
    )
    return CatalogueModel(
        profile=profile,
        display_name="Sample Reasoner",
        description="A small test model.",
        publisher="Example",
        repository="https://huggingface.co/example/sample",
        revision="0123456789abcdef0123456789abcdef01234567",
        license_id="apache-2.0",
        runtime="test-runtime",
        artifacts=(artifact,),
    ), artifact


def test_registers_only_verified_artifact_and_survives_reload(tmp_path):
    root = tmp_path / "models"
    model, artifact = catalogue_model(b"verified model bytes")
    model_dir = root / model.profile.model_id
    model_dir.mkdir(parents=True)
    model_file = model_dir / artifact.filename
    model_file.write_bytes(b"verified model bytes")

    registry = InstalledModelRegistry(root)
    installed = registry.register_verified_artifact(model, artifact, model_file)

    assert installed.model_id == "sample-reasoner"
    assert registry.verify("sample-reasoner") is True
    reloaded = InstalledModelRegistry(root)
    assert reloaded.get("sample-reasoner") == installed


def test_rejects_artifact_with_wrong_digest(tmp_path):
    root = tmp_path / "models"
    model, artifact = catalogue_model(b"expected bytes")
    model_dir = root / model.profile.model_id
    model_dir.mkdir(parents=True)
    model_file = model_dir / artifact.filename
    model_file.write_bytes(b"modified bytes")

    registry = InstalledModelRegistry(root)
    with pytest.raises(RegistryError, match="SHA-256"):
        registry.register_verified_artifact(model, artifact, model_file)


def test_rejects_artifact_with_wrong_size(tmp_path):
    root = tmp_path / "models"
    model, artifact = catalogue_model(b"expected bytes")
    model_dir = root / model.profile.model_id
    model_dir.mkdir(parents=True)
    model_file = model_dir / artifact.filename
    model_file.write_bytes(b"x")

    registry = InstalledModelRegistry(root)
    with pytest.raises(RegistryError, match="size mismatch"):
        registry.register_verified_artifact(model, artifact, model_file)


def test_rejects_files_outside_managed_model_root(tmp_path):
    root = tmp_path / "models"
    outside = tmp_path / "outside"
    outside.mkdir()
    model, artifact = catalogue_model(b"model bytes")
    model_file = outside / artifact.filename
    model_file.write_bytes(b"model bytes")

    registry = InstalledModelRegistry(root)
    with pytest.raises(RegistryError, match="inside the managed"):
        registry.register_verified_artifact(model, artifact, model_file)


def test_rejects_artifact_not_stored_under_model_id(tmp_path):
    root = tmp_path / "models"
    model, artifact = catalogue_model(b"model bytes")
    wrong_dir = root / "another-model"
    wrong_dir.mkdir(parents=True)
    model_file = wrong_dir / artifact.filename
    model_file.write_bytes(b"model bytes")

    registry = InstalledModelRegistry(root)
    with pytest.raises(RegistryError, match="under its model ID"):
        registry.register_verified_artifact(model, artifact, model_file)


def test_verify_detects_modified_file_after_registration(tmp_path):
    root = tmp_path / "models"
    model, artifact = catalogue_model(b"model bytes")
    model_dir = root / model.profile.model_id
    model_dir.mkdir(parents=True)
    model_file = model_dir / artifact.filename
    model_file.write_bytes(b"model bytes")

    registry = InstalledModelRegistry(root)
    registry.register_verified_artifact(model, artifact, model_file)
    model_file.write_bytes(b"changed after registration")

    assert registry.verify(model.profile.model_id) is False


def test_unregister_removes_metadata_but_does_not_delete_user_files(tmp_path):
    root = tmp_path / "models"
    model, artifact = catalogue_model(b"model bytes")
    model_dir = root / model.profile.model_id
    model_dir.mkdir(parents=True)
    model_file = model_dir / artifact.filename
    model_file.write_bytes(b"model bytes")

    registry = InstalledModelRegistry(root)
    registry.register_verified_artifact(model, artifact, model_file)

    assert registry.unregister(model.profile.model_id) is True
    assert registry.get(model.profile.model_id) is None
    assert model_file.exists()


def test_rejects_revision_change_without_explicit_registry_removal(tmp_path):
    root = tmp_path / "models"
    model, artifact = catalogue_model(b"model bytes")
    model_dir = root / model.profile.model_id
    model_dir.mkdir(parents=True)
    model_file = model_dir / artifact.filename
    model_file.write_bytes(b"model bytes")

    registry = InstalledModelRegistry(root)
    registry.register_verified_artifact(model, artifact, model_file)
    changed_model = CatalogueModel(
        profile=model.profile,
        display_name=model.display_name,
        description=model.description,
        publisher=model.publisher,
        repository=model.repository,
        revision="abcdef0123456789abcdef0123456789abcdef01",
        license_id=model.license_id,
        runtime=model.runtime,
        artifacts=model.artifacts,
    )

    with pytest.raises(RegistryError, match="different revision"):
        registry.register_verified_artifact(changed_model, artifact, model_file)


@pytest.mark.parametrize("relative_path", ["../escape.gguf", "sample-reasoner\\\\..\\\\escape.gguf"])
def test_rejects_unsafe_paths_in_persisted_registry(tmp_path, relative_path):
    import json

    root = tmp_path / "models"
    root.mkdir()
    registry_file = root / "registry.json"
    registry_file.write_text(
        json.dumps({
            "version": 1,
            "models": [{
                "model_id": "sample-reasoner",
                "display_name": "Sample Reasoner",
                "revision": "0123456789abcdef0123456789abcdef01234567",
                "license_id": "apache-2.0",
                "runtime": "test-runtime",
                "capabilities": ["reasoning"],
                "installed_at": "2026-12-28T00:00:00+00:00",
                "artifacts": [{
                    "filename": "escape.gguf",
                    "relative_path": relative_path,
                    "size_bytes": 10,
                    "sha256": "a" * 64,
                }],
            }],
        }),
        encoding="utf-8",
    )

    registry = InstalledModelRegistry(root)

    with pytest.raises(RegistryError, match="unsafe artifact path"):
        registry.list_models()


def test_available_models_exposes_only_registered_verified_catalogue_entries(tmp_path):
    root = tmp_path / "models"
    model, artifact = catalogue_model(b"verified model bytes")
    model_dir = root / model.profile.model_id
    model_dir.mkdir(parents=True)
    model_file = model_dir / artifact.filename
    model_file.write_bytes(b"verified model bytes")

    registry = InstalledModelRegistry(root)
    registry.register_verified_artifact(model, artifact, model_file)
    catalogue = ModelCatalogue(version=1, models=(model,))

    assert registry.available_models(catalogue, Capability.REASONING) == (model,)
    assert registry.available_models(catalogue, Capability.VISION) == ()


def test_available_models_excludes_files_modified_after_registration(tmp_path):
    root = tmp_path / "models"
    model, artifact = catalogue_model(b"verified model bytes")
    model_dir = root / model.profile.model_id
    model_dir.mkdir(parents=True)
    model_file = model_dir / artifact.filename
    model_file.write_bytes(b"verified model bytes")

    registry = InstalledModelRegistry(root)
    registry.register_verified_artifact(model, artifact, model_file)
    model_file.write_bytes(b"modified")
    catalogue = ModelCatalogue(version=1, models=(model,))

    assert registry.available_models(catalogue) == ()


def test_available_models_excludes_outdated_catalogue_revisions(tmp_path):
    root = tmp_path / "models"
    model, artifact = catalogue_model(b"verified model bytes")
    model_dir = root / model.profile.model_id
    model_dir.mkdir(parents=True)
    model_file = model_dir / artifact.filename
    model_file.write_bytes(b"verified model bytes")

    registry = InstalledModelRegistry(root)
    registry.register_verified_artifact(model, artifact, model_file)
    updated_model = CatalogueModel(
        profile=model.profile,
        display_name=model.display_name,
        description=model.description,
        publisher=model.publisher,
        repository=model.repository,
        revision="abcdef0123456789abcdef0123456789abcdef01",
        license_id=model.license_id,
        runtime=model.runtime,
        artifacts=model.artifacts,
    )
    catalogue = ModelCatalogue(version=1, models=(updated_model,))

    assert registry.available_models(catalogue) == ()
