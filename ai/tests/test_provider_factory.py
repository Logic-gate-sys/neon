import hashlib
import json

import pytest

from neon_ai.catalogue import load_catalogue
from neon_ai.model_routing import ExecutionLocation
from neon_ai.providers import ModelProviderError
from neon_ai.provider_factory import create_planning_provider_from_env
from neon_ai.registry import InstalledModelRegistry
from neon_ai.routed_provider import RoutedModelProvider


def local_catalogue_entry(data):
    return {
        "id": "local-reasoner",
        "display_name": "Local Reasoner",
        "description": "Small local reasoning model fixture.",
        "publisher": "Example",
        "repository": "https://huggingface.co/example/local-reasoner",
        "revision": "0123456789abcdef0123456789abcdef01234567",
        "license": "apache-2.0",
        "runtime": "llama.cpp",
        "capabilities": ["reasoning"],
        "location": "local",
        "estimated_memory_mb": 512,
        "estimated_gpu_memory_mb": 0,
        "quality_score": 0.8,
        "supports_cpu": True,
        "requires_gpu": False,
        "minimum_cpu_cores": 1,
        "artifacts": [{
            "url": "https://models.example.org/reasoner.gguf",
            "filename": "reasoner.gguf",
            "size_bytes": len(data),
            "sha256": hashlib.sha256(data).hexdigest(),
        }],
    }


def test_local_mode_uses_only_registered_catalogue_models(tmp_path, monkeypatch):
    data = b"test gguf bytes"
    catalogue_path = tmp_path / "catalogue.json"
    catalogue_path.write_text(
        json.dumps({
            "schema_version": 1,
            "models": [local_catalogue_entry(data)],
        }),
        encoding="utf-8",
    )
    catalogue = load_catalogue(catalogue_path)
    model = catalogue.models[0]
    model_root = tmp_path / "models"
    model_dir = model_root / model.profile.model_id
    model_dir.mkdir(parents=True)
    model_file = model_dir / model.artifacts[0].filename
    model_file.write_bytes(data)
    registry = InstalledModelRegistry(model_root)
    registry.register_verified_artifact(model, model.artifacts[0], model_file)

    monkeypatch.setenv("NEON_MODEL_MODE", "local")
    monkeypatch.delenv("NEON_MODEL", raising=False)
    monkeypatch.delenv("NEON_BASE_URL", raising=False)
    monkeypatch.setenv("NEON_MODEL_CATALOGUE", str(catalogue_path))
    monkeypatch.setenv("NEON_MODEL_DIR", str(model_root))
    monkeypatch.setenv("NEON_LLAMA_SERVER", str(tmp_path / "llama-server"))

    provider = create_planning_provider_from_env()

    assert isinstance(provider, RoutedModelProvider)
    assert provider.candidates == (model.profile,)
    assert provider.allowed_locations == frozenset({ExecutionLocation.LOCAL})
    provider.shutdown()


def test_local_mode_does_not_fall_back_to_configured_hosted_endpoint(tmp_path, monkeypatch):
    catalogue_path = tmp_path / "catalogue.json"
    catalogue_path.write_text(json.dumps({"schema_version": 1, "models": []}))
    monkeypatch.setenv("NEON_MODEL_MODE", "local")
    monkeypatch.setenv("NEON_MODEL_CATALOGUE", str(catalogue_path))
    monkeypatch.setenv("NEON_MODEL_DIR", str(tmp_path / "models"))
    monkeypatch.setenv("NEON_BASE_URL", "https://api.example.org/v1")
    monkeypatch.setenv("NEON_MODEL", "remote-model")

    with pytest.raises(ModelProviderError, match="will not switch to hosted inference"):
        create_planning_provider_from_env()


def test_hosted_mode_requires_explicit_mode_and_endpoint(monkeypatch):
    monkeypatch.setenv("NEON_MODEL_MODE", "hosted")
    monkeypatch.setenv("NEON_MODEL", "hosted-model")
    monkeypatch.delenv("NEON_BASE_URL", raising=False)

    with pytest.raises(ModelProviderError, match="NEON_BASE_URL must be explicitly configured"):
        create_planning_provider_from_env()


def test_hosted_mode_is_explicitly_routed_to_hosted_provider(monkeypatch):
    monkeypatch.setenv("NEON_MODEL_MODE", "hosted")
    monkeypatch.setenv("NEON_MODEL", "hosted-model")
    monkeypatch.setenv("NEON_BASE_URL", "https://api.example.org/v1")
    monkeypatch.setenv("NEON_API_KEY", "test-key")

    provider = create_planning_provider_from_env()

    assert isinstance(provider, RoutedModelProvider)
    assert provider.candidates[0].location is ExecutionLocation.HOSTED
    assert provider.allowed_locations == frozenset({ExecutionLocation.HOSTED})
    provider.shutdown()


def test_invalid_model_mode_is_rejected(monkeypatch):
    monkeypatch.setenv("NEON_MODEL_MODE", "automatic")

    with pytest.raises(ModelProviderError, match="must be 'local' or 'hosted'"):
        create_planning_provider_from_env()


def test_openai_compatible_provider_rejects_insecure_remote_http_endpoint():
    from neon_ai.providers import OpenAICompatibleProvider

    with pytest.raises(ModelProviderError, match="must use HTTPS"):
        OpenAICompatibleProvider(
            model="remote",
            base_url="http://api.example.org/v1",
        )


def test_openai_compatible_provider_allows_loopback_http_endpoint():
    from neon_ai.providers import OpenAICompatibleProvider

    provider = OpenAICompatibleProvider(
        model="local",
        base_url="http://127.0.0.1:8080/v1",
    )

    assert provider.base_url == "http://127.0.0.1:8080/v1"
