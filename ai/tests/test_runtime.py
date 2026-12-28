import hashlib

import pytest

from neon_ai.catalogue import CatalogueModel, ModelArtifact
from neon_ai.model_routing import Capability, ExecutionLocation, ModelProfile
from neon_ai.registry import InstalledModelRegistry
from neon_ai.process_metrics import ProcessResourceUsage
from neon_ai.runtime import LlamaCppConfig, LlamaCppRuntime, LocalRuntimeError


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
    runtime.shutdown()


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

    with pytest.raises(LocalRuntimeError, match="not installed"):
        runtime.start(model)
    runtime.shutdown()


def test_switching_models_unloads_previous_runtime_before_loading_next(tmp_path):
    registry, model = installed_reasoning_model(tmp_path)
    second_data = b"second fake gguf bytes"
    second_artifact = ModelArtifact(
        url="https://models.example.org/second.gguf",
        filename="second.gguf",
        size_bytes=len(second_data),
        sha256=hashlib.sha256(second_data).hexdigest(),
    )
    second_model = CatalogueModel(
        profile=ModelProfile(
            model_id="local-reasoner-second",
            capabilities=frozenset({Capability.REASONING}),
            location=ExecutionLocation.LOCAL,
            estimated_memory_mb=1024,
            quality_score=0.85,
        ),
        display_name="Second Local Reasoner",
        description="Second test fixture.",
        publisher="Example",
        repository="https://huggingface.co/example/second-reasoner",
        revision="abcdef0123456789abcdef0123456789abcdef01",
        license_id="apache-2.0",
        runtime="llama.cpp",
        artifacts=(second_artifact,),
    )
    second_dir = registry.model_root / second_model.profile.model_id
    second_dir.mkdir(parents=True)
    second_file = second_dir / second_artifact.filename
    second_file.write_bytes(second_data)
    registry.register_verified_artifact(second_model, second_artifact, second_file)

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
    runtime.start(second_model)

    assert processes[0].terminated is True
    assert runtime.session.model_id == "local-reasoner-second"
    assert len(processes) == 2

    runtime.shutdown()
    assert processes[1].terminated is True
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

    with pytest.raises(LocalRuntimeError, match="only runs local"):
        runtime.start(hosted)
    runtime.shutdown()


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

    with pytest.raises(LocalRuntimeError, match="integrity verification"):
        runtime.start(model)
    runtime.shutdown()


def test_runtime_configuration_rejects_invalid_resource_settings():
    with pytest.raises(ValueError, match="settings are invalid"):
        LlamaCppConfig(executable="llama-server", context_size=0)



def test_idle_runtime_unloads_after_configured_interval(tmp_path):
    registry, model = installed_reasoning_model(tmp_path)
    executable = tmp_path / "llama-server"
    executable.write_text("placeholder", encoding="utf-8")
    processes = []
    runtime = LlamaCppRuntime(
        registry,
        LlamaCppConfig(
            executable=executable,
            idle_timeout_seconds=60,
            idle_check_interval_seconds=3600,
        ),
        process_factory=lambda command, **kwargs: processes.append(FakeProcess(command, **kwargs)) or processes[-1],
        health_probe=lambda _url, _timeout: True,
    )

    runtime.start(model)
    runtime._last_used -= 61

    assert runtime.unload_if_idle() is True
    assert processes[0].terminated is True
    assert runtime.session is None
    runtime.shutdown()


def test_idle_runtime_does_not_unload_during_active_request(tmp_path):
    registry, model = installed_reasoning_model(tmp_path)
    executable = tmp_path / "llama-server"
    executable.write_text("placeholder", encoding="utf-8")
    processes = []
    runtime = LlamaCppRuntime(
        registry,
        LlamaCppConfig(
            executable=executable,
            idle_timeout_seconds=60,
        ),
        process_factory=lambda command, **kwargs: processes.append(FakeProcess(command, **kwargs)) or processes[-1],
        health_probe=lambda _url, _timeout: True,
    )

    with runtime.activity(model):
        runtime._last_used -= 61
        assert runtime.unload_if_idle() is False
        assert runtime.session is not None

    assert runtime.unload_if_idle() is False
    runtime._last_used -= 61
    assert runtime.unload_if_idle() is True
    assert processes[0].terminated is True
    runtime.shutdown()


def test_zero_idle_timeout_disables_background_monitor(tmp_path):
    registry, _model = installed_reasoning_model(tmp_path)
    runtime = LlamaCppRuntime(
        registry,
        LlamaCppConfig(executable="llama-server", idle_timeout_seconds=0),
    )

    assert runtime._monitor is None
    runtime.shutdown()



def test_runtime_exposes_live_process_resource_usage(tmp_path):
    registry, model = installed_reasoning_model(tmp_path)
    executable = tmp_path / "llama-server"
    executable.write_text("placeholder", encoding="utf-8")
    usage = ProcessResourceUsage(
        process_id=1234,
        resident_memory_mb=640,
        virtual_memory_mb=1024,
        cpu_time_seconds=12.5,
        sampled_at_monotonic=100.0,
    )
    runtime = LlamaCppRuntime(
        registry,
        LlamaCppConfig(executable=executable),
        process_factory=lambda command, **kwargs: FakeProcess(command, **kwargs),
        health_probe=lambda _url, _timeout: True,
        metrics_reader=lambda _process: usage,
    )

    assert runtime.resource_usage() is None
    runtime.start(model)
    assert runtime.resource_usage() == usage
    runtime.shutdown()
    assert runtime.resource_usage() is None
