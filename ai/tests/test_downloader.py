import hashlib
from pathlib import Path

import pytest

from neon_ai.catalogue import CatalogueModel, ModelArtifact
from neon_ai.downloader import (
    DownloadCancelled,
    DownloadError,
    DownloadResult,
    HTTPSOnlyRedirectHandler,
    ModelDownloadManager,
)
from neon_ai.model_routing import Capability, ExecutionLocation, ModelProfile
from neon_ai.registry import InstalledModelRegistry


class FakeResponse:
    def __init__(self, data, *, status=200, headers=None):
        self.data = data
        self.offset = 0
        self.status = status
        self.headers = headers or {}

    def __enter__(self):
        return self

    def __exit__(self, *_args):
        return False

    def read(self, size):
        chunk = self.data[self.offset:self.offset + size]
        self.offset += len(chunk)
        return chunk


class FakeOpener:
    def __init__(self, response):
        self.response = response
        self.request = None
        self.timeout = None

    def open(self, request, timeout):
        self.request = request
        self.timeout = timeout
        return self.response


def make_model(data):
    artifact = ModelArtifact(
        url="https://models.example.org/tiny-reasoner.gguf",
        filename="tiny-reasoner.gguf",
        size_bytes=len(data),
        sha256=hashlib.sha256(data).hexdigest(),
    )
    model = CatalogueModel(
        profile=ModelProfile(
            model_id="tiny-reasoner",
            capabilities=frozenset({Capability.REASONING}),
            location=ExecutionLocation.LOCAL,
            estimated_memory_mb=512,
            quality_score=0.75,
        ),
        display_name="Tiny Reasoner",
        description="Downloader test fixture.",
        publisher="Example",
        repository="https://huggingface.co/example/tiny-reasoner",
        revision="0123456789abcdef0123456789abcdef01234567",
        license_id="apache-2.0",
        runtime="llama.cpp",
        artifacts=(artifact,),
    )
    return model, artifact


def test_downloads_and_verifies_artifact_without_auto_registering(tmp_path):
    data = b"verified gguf artifact bytes"
    model, artifact = make_model(data)
    opener = FakeOpener(FakeResponse(
        data,
        headers={"Content-Length": str(len(data))},
    ))
    manager = ModelDownloadManager(
        tmp_path / "models",
        opener=opener,
        reserve_disk_bytes=0,
        chunk_size=5,
    )

    result = manager.download_artifact(model, artifact)

    assert isinstance(result, DownloadResult)
    assert result.path.read_bytes() == data
    assert result.size_bytes == len(data)
    assert result.sha256 == artifact.sha256
    assert result.resumed is False
    assert opener.request.full_url == artifact.url
    assert InstalledModelRegistry(tmp_path / "models").get(model.profile.model_id) is None


def test_cancelled_download_can_resume_from_verified_partial_range(tmp_path):
    data = b"resumable model artifact bytes"
    model, artifact = make_model(data)
    cancelled = False

    def on_progress(_received, _total):
        nonlocal cancelled
        cancelled = True

    first_opener = FakeOpener(FakeResponse(
        data,
        headers={"Content-Length": str(len(data))},
    ))
    root = tmp_path / "models"
    manager = ModelDownloadManager(
        root,
        opener=first_opener,
        reserve_disk_bytes=0,
        chunk_size=4,
    )

    with pytest.raises(DownloadCancelled):
        manager.download_artifact(
            model,
            artifact,
            progress=on_progress,
            cancelled=lambda: cancelled,
        )

    partial = root / model.profile.model_id / f".{artifact.filename}.part"
    partial_size = partial.stat().st_size
    assert partial_size == 4

    second_opener = FakeOpener(FakeResponse(
        data[partial_size:],
        status=206,
        headers={
            "Content-Length": str(len(data) - partial_size),
            "Content-Range": f"bytes {partial_size}-{len(data) - 1}/{len(data)}",
        },
    ))
    resumed_manager = ModelDownloadManager(
        root,
        opener=second_opener,
        reserve_disk_bytes=0,
        chunk_size=3,
    )

    result = resumed_manager.download_artifact(model, artifact)

    assert result.resumed is True
    assert result.path.read_bytes() == data
    assert second_opener.request.get_header("Range") == f"bytes={partial_size}-"


def test_rejects_artifact_with_mismatched_checksum(tmp_path):
    data = b"expected model bytes"
    model, artifact = make_model(data)
    opener = FakeOpener(FakeResponse(
        b"modified model bytes",
        headers={"Content-Length": str(len(data))},
    ))
    manager = ModelDownloadManager(
        tmp_path / "models",
        opener=opener,
        reserve_disk_bytes=0,
    )

    with pytest.raises(DownloadError, match="SHA-256"):
        manager.download_artifact(model, artifact)

    assert not (tmp_path / "models" / model.profile.model_id / artifact.filename).exists()


def test_rejects_artifact_not_declared_by_model(tmp_path):
    data = b"model bytes"
    model, artifact = make_model(data)
    other = ModelArtifact(
        url="https://models.example.org/other.gguf",
        filename="other.gguf",
        size_bytes=len(data),
        sha256=hashlib.sha256(data).hexdigest(),
    )
    manager = ModelDownloadManager(tmp_path / "models", reserve_disk_bytes=0)

    with pytest.raises(DownloadError, match="not declared"):
        manager.download_artifact(model, other)


def test_rejects_model_id_path_traversal(tmp_path):
    data = b"model bytes"
    model, artifact = make_model(data)
    unsafe_profile = ModelProfile(
        model_id="../outside",
        capabilities=model.profile.capabilities,
        location=ExecutionLocation.LOCAL,
        estimated_memory_mb=512,
        quality_score=0.75,
    )
    unsafe_model = CatalogueModel(
        profile=unsafe_profile,
        display_name=model.display_name,
        description=model.description,
        publisher=model.publisher,
        repository=model.repository,
        revision=model.revision,
        license_id=model.license_id,
        runtime=model.runtime,
        artifacts=(artifact,),
    )
    manager = ModelDownloadManager(tmp_path / "models", reserve_disk_bytes=0)

    with pytest.raises(DownloadError, match="unsafe"):
        manager.download_artifact(unsafe_model, artifact)


def test_rejects_https_redirect_downgrade():
    handler = HTTPSOnlyRedirectHandler()

    with pytest.raises(DownloadError, match="remain on HTTPS"):
        handler.redirect_request(
            None,
            None,
            302,
            "Found",
            {},
            "http://models.example.org/model.gguf",
        )
