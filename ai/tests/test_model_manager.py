import hashlib

import pytest

from neon_ai.catalogue import CatalogueModel, ModelArtifact, ModelCatalogue
from neon_ai.downloader import DownloadCancelled, ModelDownloadManager
from neon_ai.model_manager import ModelManager, ModelManagerError
from neon_ai.model_routing import Capability, ExecutionLocation, ModelProfile
from neon_ai.registry import InstalledModelRegistry


class Response:
    def __init__(self, data):
        self.data = data
        self.offset = 0
        self.status = 200
        self.headers = {"Content-Length": str(len(data))}

    def __enter__(self):
        return self

    def __exit__(self, *_args):
        return False

    def read(self, size):
        chunk = self.data[self.offset:self.offset + size]
        self.offset += len(chunk)
        return chunk


class Opener:
    def __init__(self, data):
        self.response = Response(data)

    def open(self, _request, timeout):
        return self.response


def build_model(data, *, location=ExecutionLocation.LOCAL):
    artifact = ModelArtifact(
        url="https://models.example.org/manager-reasoner.gguf",
        filename="manager-reasoner.gguf",
        size_bytes=len(data),
        sha256=hashlib.sha256(data).hexdigest(),
    )
    model = CatalogueModel(
        profile=ModelProfile(
            model_id="manager-reasoner",
            capabilities=frozenset({Capability.REASONING}),
            location=location,
            estimated_memory_mb=512,
            quality_score=0.8,
        ),
        display_name="Manager Reasoner",
        description="Model manager test fixture.",
        publisher="Example",
        repository="https://huggingface.co/example/manager-reasoner",
        revision="0123456789abcdef0123456789abcdef01234567",
        license_id="apache-2.0",
        runtime="llama.cpp",
        artifacts=(artifact,),
    )
    return model, artifact


def build_manager(tmp_path, model, data):
    root = tmp_path / "models"
    registry = InstalledModelRegistry(root)
    downloader = ModelDownloadManager(
        root,
        opener=Opener(data),
        reserve_disk_bytes=0,
        chunk_size=4,
    )
    return ModelManager(ModelCatalogue(version=1, models=(model,)), registry, downloader), registry


def test_model_manager_lists_catalogue_entries_without_downloading(tmp_path):
    data = b"manager model bytes"
    model, _artifact = build_model(data)
    manager, registry = build_manager(tmp_path, model, data)

    entries = manager.list_models(Capability.REASONING)

    assert len(entries) == 1
    assert entries[0].model == model
    assert entries[0].installed is False
    assert entries[0].verified is False
    assert entries[0].missing_artifacts == ("manager-reasoner.gguf",)
    assert registry.get(model.profile.model_id) is None


def test_explicit_download_and_register_makes_model_available(tmp_path):
    data = b"manager model bytes"
    model, artifact = build_model(data)
    manager, registry = build_manager(tmp_path, model, data)

    result = manager.download_and_register(model.profile.model_id, artifact.filename)

    assert result.download.path.read_bytes() == data
    assert result.installed_model.model_id == model.profile.model_id
    assert manager.verify_model(model.profile.model_id) is True
    state = manager.list_models(Capability.REASONING)[0]
    assert state.installed is True
    assert state.verified is True
    assert state.missing_artifacts == ()
    assert registry.verify(model.profile.model_id) is True


def test_model_manager_does_not_download_when_listing(tmp_path):
    data = b"manager model bytes"
    model, _artifact = build_model(data)
    manager, _registry = build_manager(tmp_path, model, data)

    manager.list_models()

    assert not (tmp_path / "models" / model.profile.model_id).exists()


def test_model_manager_refuses_hosted_artifact_download(tmp_path):
    data = b"manager model bytes"
    model, artifact = build_model(data, location=ExecutionLocation.HOSTED)
    manager, _registry = build_manager(tmp_path, model, data)

    with pytest.raises(ModelManagerError, match="Only local"):
        manager.download_and_register(model.profile.model_id, artifact.filename)


def test_model_manager_requires_catalogue_artifact_name(tmp_path):
    data = b"manager model bytes"
    model, _artifact = build_model(data)
    manager, _registry = build_manager(tmp_path, model, data)

    with pytest.raises(ModelManagerError, match="not declared"):
        manager.download_and_register(model.profile.model_id, "other.gguf")


def test_remove_registration_never_deletes_model_files(tmp_path):
    data = b"manager model bytes"
    model, artifact = build_model(data)
    manager, registry = build_manager(tmp_path, model, data)
    result = manager.download_and_register(model.profile.model_id, artifact.filename)

    assert manager.remove_registration(model.profile.model_id) is True
    assert registry.get(model.profile.model_id) is None
    assert result.download.path.exists()


def test_download_cancellation_is_not_hidden_by_manager(tmp_path):
    data = b"manager model bytes"
    model, artifact = build_model(data)
    manager, _registry = build_manager(tmp_path, model, data)

    with pytest.raises(DownloadCancelled):
        manager.download_and_register(
            model.profile.model_id,
            artifact.filename,
            cancelled=lambda: True,
        )



def test_partial_multifile_model_is_verified_but_not_runnable(tmp_path):
    first_data = b"first model shard"
    second_data = b"second model shard"
    model, first_artifact = build_model(first_data)
    second_artifact = ModelArtifact(
        url="https://models.example.org/manager-shard-2.gguf",
        filename="manager-shard-2.gguf",
        size_bytes=len(second_data),
        sha256=hashlib.sha256(second_data).hexdigest(),
    )
    multi_file_model = CatalogueModel(
        profile=model.profile,
        display_name=model.display_name,
        description=model.description,
        publisher=model.publisher,
        repository=model.repository,
        revision=model.revision,
        license_id=model.license_id,
        runtime=model.runtime,
        artifacts=(first_artifact, second_artifact),
    )
    root = tmp_path / "models"
    registry = InstalledModelRegistry(root)
    model_dir = root / model.profile.model_id
    model_dir.mkdir(parents=True)
    first_file = model_dir / first_artifact.filename
    first_file.write_bytes(first_data)
    registry.register_verified_artifact(multi_file_model, first_artifact, first_file)
    downloader = ModelDownloadManager(root, opener=Opener(second_data), reserve_disk_bytes=0)
    manager = ModelManager(
        ModelCatalogue(version=1, models=(multi_file_model,)),
        registry,
        downloader,
    )

    availability = manager.list_models(Capability.REASONING)[0]

    assert availability.verified is True
    assert availability.installed is False
    assert availability.missing_artifacts == ("manager-shard-2.gguf",)
    assert registry.available_models(manager.catalogue, Capability.REASONING) == ()
