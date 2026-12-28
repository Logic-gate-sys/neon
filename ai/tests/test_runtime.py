import hashlib
from pathlib import Path

import pytest

from neon_ai.catalogue import CatalogueModel, ModelArtifact
from neon_ai.model_routing import Capability, ExecutionLocation, ModelProfile
from neon_ai.registry import InstalledModelRegistry
from neon_ai.runtime import LlamaCppConfig, LlamaCppRuntime, RuntimeErrorBase


class FakeProcess:
    def __init__(self, command, **kwargs):
        self.command = command
        self.kwargs = kwargs
        self.returncode = None
        self.terminated = False
        self.killed = False

    def poll(self):
        return self.returncode

    def terminate(self):
        self.terminated = True
        self.returncode = 0

    def wait(self, timeout=None):
        return self.returncode

    def kill(self):
        self.killed = True
        self.returncode = -9


def installed_reasoning_model(tmp_path):
    data = b"fake gguf model bytes"
    artifact = ModelArtifact(
        url="https://models.example.org/reasoner.gguf",
        filename="reasoner.gguf",
        size_bytes=len(data),
        sha256=hashlib.sha256(data).hexdigest(),
    )
    model = CatalogueModel(
        profile=ModelProfile(
            model_id="local-reasoner",
            capabilities=frozenset({Capability.REASONING}),
            location=ExecutionLocation.LOCAL,
            estimated_memory_mb=1024,
            quality_score=0.8,
        ),
        display_name="Local Reasoner",
        description="Test fixture.",
        publisher="Example",
        repository="https://huggingface.co/example/reasoner",
        revision="0123456789abcdef0123456789abcdef01234567",
        license_id="apache-2.0",
        runtime="llama.cpp",
        artifacts=(artifact,),
    )
    root = tmp_path / "models"
    model_dir = root / model.profile.model_id
    model_dir.mkdir(parents=True)
    model_file = model_dir / artifact.filename
    model_file.write_bytes(data)
    registry = InstalledModelRegistry(root)
    registry.register_verified_artifact(model, artifact, model_file)
    return registry, model


def test_starts_verified_local_model_on_loopback(tmp_path):
    registry, model = installed_reasoning_model(tmp_path)
    executable = tmp_path / "llama-server"
    executable.write_text("placeholder", encoding="utf-8")
    processes = []

    def process_factory(command, **kwargs):
        process = FakeProcess(command, **kwargs)
        processes.append(process)
        return process

    runtime = LlamaCppRuntime(
        registry,
        LlamaCppConfig(executable=executable, gpu_layers=0),
        process_factory=process_factory,
        health_probe=lambda _url, _timeout: True,
    )

    session = runtime.start(model)

    assert session.model_id == "local-reasoner"
    assert session.base_url.startswith("http://127.0.0.1:")
    assert session.base_url.endswith("/v1")
    assert processes[0].command[0] == str(executable.resolve())
    assert "127.0.0.1" in processes[0].command
    assert processes[0].kwargs["shell"] is False
    assert runtime.session is session


def test_does_not_start_unregistered_model(tmp_path):
    registry, model = installed_reasoning_model(tmp_path)
    registry.unregister(model.profile.model_id)
    executable = tmp_path / "llama-server"
    executable.write_text("placeholder", encoding="utf-8")
    runtime = LlamaCppRuntime(
        registry,
        LlamaCppConfig(executable=executable),
        process_factory=lambda *_args, **_kwargs: pytest.fail("must not launch"),
        health_probe=lambda _url, _timeout: True,
    )

    with pytest.raises(RuntimeErrorBase, match="not installed"):
        runtime.start(model)


def test_refuses_to_start_second_model_until_first_is_stopped(tmp_path):
    registry, model = installed_reasoning_model(tmp_path)
    executable = tmp_path / "llama-server"
    executable.write_text("placeholder", encoding="utf-8")
    processes = []
    runtime = LlamaCppRuntime(
        registry,
        LlamaCppConfig(executable=executable),
        process_factory=lambda command, **kwargs: processes.append(FakeProcess(command, **kwargs)) or processes[-1],
        health_probe=lambda _url, _timeout: True,
    )

    runtime.start(model)
    with pytest.raises(RuntimeErrorBase, match="already active"):
        runtime.start(model)

    runtime.stop()

    assert processes[0].terminated is True
    assert runtime.session is None


def test_refuses_hosted_models(tmp_path):
    registry, model = installed_reasoning_model(tmp_path)
    hosted = CatalogueModel(
        profile=ModelProfile(
            model_id=model.profile.model_id,
            capabilities=model.profile.capabilities,
            location=ExecutionLocation.HOSTED,
            estimated_memory_mb=0,
            quality_score=0.8,
        ),
        display_name=model.display_name,
        description=model.description,
        publisher=model.publisher,
        repository=model.repository,
        revision=model.revision,
        license_id=model.license_id,
        runtime=model.runtime,
        artifacts=model.artifacts,
    )
    executable = tmp_path / "llama-server"
    executable.write_text("placeholder", encoding="utf-8")
    runtime = LlamaCppRuntime(
        registry,
        LlamaCppConfig(executable=executable),
        process_factory=lambda *_args, **_kwargs: pytest.fail("must not launch"),
        health_probe=lambda _url, _timeout: True,
    )

    with pytest.raises(RuntimeErrorBase, match="only runs local"):
        runtime.start(hosted)


def test_rejects_model_with_unverified_files(tmp_path):
    registry, model = installed_reasoning_model(tmp_path)
    model_file = registry.model_root / model.profile.model_id / "reasoner.gguf"
    model_file.write_bytes(b"changed")
    executable = tmp_path / "llama-server"
    executable.write_text("placeholder", encoding="utf-8")
    runtime = LlamaCppRuntime(
        registry,
        LlamaCppConfig(executable=executable),
        process_factory=lambda *_args, **_kwargs: pytest.fail("must not launch"),
        health_probe=lambda _url, _timeout: True,
    )

    with pytest.raises(RuntimeErrorBase, match="integrity verification"):
        runtime.start(model)


def test_runtime_configuration_rejects_invalid_resource_settings():
    with pytest.raises(ValueError, match="settings are invalid"):
        LlamaCppConfig(executable="llama-server", context_size=0)
