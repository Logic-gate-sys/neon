import json

import pytest

from neon_ai.catalogue import CatalogueError, load_catalogue
from neon_ai.model_routing import Capability


def model_entry(model_id="reasoner-a", capabilities=None, **overrides):
    entry = {
        "id": model_id,
        "display_name": "Example Reasoner",
        "description": "A test-only catalogue entry.",
        "publisher": "Example Publisher",
        "repository": "https://huggingface.co/example/reasoner",
        "revision": "0123456789abcdef0123456789abcdef01234567",
        "license": "apache-2.0",
        "runtime": "llama.cpp",
        "capabilities": capabilities or ["reasoning"],
        "location": "local",
        "estimated_memory_mb": 2048,
        "estimated_gpu_memory_mb": 0,
        "quality_score": 0.8,
        "supports_cpu": True,
        "requires_gpu": False,
        "minimum_cpu_cores": 2,
        "artifacts": [
            {
                "url": "https://models.example.org/reasoner.gguf",
                "filename": "reasoner.gguf",
                "size_bytes": 1024,
                "sha256": "a" * 64,
            }
        ],
    }
    entry.update(overrides)
    return entry


def write_catalogue(tmp_path, models):
    path = tmp_path / "models.json"
    path.write_text(
        json.dumps({"schema_version": 1, "models": models}),
        encoding="utf-8",
    )
    return path


def test_loads_versioned_catalogue_and_indexes_capabilities(tmp_path):
    catalogue = load_catalogue(write_catalogue(tmp_path, [model_entry()]))

    assert catalogue.version == 1
    assert catalogue.get("reasoner-a").profile.model_id == "reasoner-a"
    assert catalogue.by_capability(Capability.REASONING)[0].display_name == "Example Reasoner"
    assert catalogue.by_capability(Capability.VISION) == ()


def test_empty_catalogue_is_valid_during_curated_rollout(tmp_path):
    catalogue = load_catalogue(write_catalogue(tmp_path, []))

    assert catalogue.models == ()


def test_rejects_unknown_root_fields(tmp_path):
    path = tmp_path / "models.json"
    path.write_text(json.dumps({"schema_version": 1, "models": [], "extra": True}))

    with pytest.raises(CatalogueError, match="only schema_version and models"):
        load_catalogue(path)


def test_rejects_duplicate_model_ids(tmp_path):
    with pytest.raises(CatalogueError, match="unique"):
        load_catalogue(write_catalogue(tmp_path, [model_entry(), model_entry()]))


def test_enforces_maximum_three_models_per_capability(tmp_path):
    entries = [model_entry(f"reasoner-{index}") for index in range(4)]

    with pytest.raises(CatalogueError, match="exceeds 3 models"):
        load_catalogue(write_catalogue(tmp_path, entries))


def test_model_can_serve_multiple_capabilities_without_duplicate_entries(tmp_path):
    entry = model_entry(capabilities=["reasoning", "vision"])
    catalogue = load_catalogue(write_catalogue(tmp_path, [entry]))

    assert len(catalogue.by_capability(Capability.REASONING)) == 1
    assert len(catalogue.by_capability(Capability.VISION)) == 1


@pytest.mark.parametrize(
    "url",
    ["http://models.example.org/model.gguf", "file:///tmp/model.gguf", "/tmp/model.gguf"],
)
def test_rejects_non_https_artifact_urls(tmp_path, url):
    entry = model_entry()
    entry["artifacts"][0]["url"] = url

    with pytest.raises(CatalogueError, match="HTTPS"):
        load_catalogue(write_catalogue(tmp_path, [entry]))


def test_rejects_invalid_artifact_digest(tmp_path):
    entry = model_entry()
    entry["artifacts"][0]["sha256"] = "not-a-digest"

    with pytest.raises(CatalogueError, match="SHA-256"):
        load_catalogue(write_catalogue(tmp_path, [entry]))


def test_rejects_artifact_path_traversal_filename(tmp_path):
    entry = model_entry()
    entry["artifacts"][0]["filename"] = "../model.gguf"

    with pytest.raises(CatalogueError, match="unsupported or unsafe"):
        load_catalogue(write_catalogue(tmp_path, [entry]))


def test_rejects_boolean_as_numeric_resource_metadata(tmp_path):
    entry = model_entry()
    entry["estimated_memory_mb"] = True

    with pytest.raises(CatalogueError, match="integer"):
        load_catalogue(write_catalogue(tmp_path, [entry]))


def test_rejects_missing_artifact_metadata(tmp_path):
    entry = model_entry()
    entry["artifacts"] = []

    with pytest.raises(CatalogueError, match="verified artifacts"):
        load_catalogue(write_catalogue(tmp_path, [entry]))


def test_rejects_unknown_schema_version(tmp_path):
    path = tmp_path / "models.json"
    path.write_text(json.dumps({"schema_version": 2, "models": []}))

    with pytest.raises(CatalogueError, match="Unsupported catalogue schema"):
        load_catalogue(path)


def test_rejects_unpinned_repository_revision(tmp_path):
    entry = model_entry()
    entry["revision"] = "main"

    with pytest.raises(CatalogueError, match="immutable"):
        load_catalogue(write_catalogue(tmp_path, [entry]))


def test_rejects_non_https_repository_url(tmp_path):
    entry = model_entry()
    entry["repository"] = "http://huggingface.co/example/reasoner"

    with pytest.raises(CatalogueError, match="repositories must use"):
        load_catalogue(write_catalogue(tmp_path, [entry]))


def test_rejects_duplicate_capability_values(tmp_path):
    entry = model_entry(capabilities=["reasoning", "reasoning"])

    with pytest.raises(CatalogueError, match="must not contain duplicates"):
        load_catalogue(write_catalogue(tmp_path, [entry]))



def test_rejects_artifact_filename_with_nonportable_characters(tmp_path):
    entry = model_entry()
    entry["artifacts"][0]["filename"] = "model:stream.gguf"

    with pytest.raises(CatalogueError, match="unsupported or unsafe"):
        load_catalogue(write_catalogue(tmp_path, [entry]))



def test_bundled_catalogue_has_only_the_curated_reasoning_entry():
    from pathlib import Path

    catalogue_path = Path(__file__).parents[1] / "neon_ai" / "data" / "models.json"
    catalogue = load_catalogue(catalogue_path)

    assert len(catalogue.by_capability(Capability.REASONING)) == 1
    assert len(catalogue.models) <= 3
    assert catalogue.models[0].profile.model_id == "qwen3-4b-q4-k-m"
