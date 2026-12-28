from pathlib import Path
from types import SimpleNamespace

from neon_ai import model_cli


def test_list_command_shows_catalogue_without_downloading(tmp_path, monkeypatch, capsys):
    catalogue = Path(__file__).parents[1] / "neon_ai" / "data" / "models.json"
    model_root = tmp_path / "models"
    monkeypatch.setenv("NEON_MODEL_CATALOGUE", str(catalogue))
    monkeypatch.setenv("NEON_MODEL_DIR", str(model_root))

    result = model_cli.main(["list"])

    output = capsys.readouterr().out
    assert result == 0
    assert "qwen3-4b-q4-k-m" in output
    assert "available; not downloaded" in output
    assert not (model_root / "qwen3-4b-q4-k-m").exists()


def test_download_command_is_an_explicit_user_action(monkeypatch, tmp_path, capsys):
    class FakeManager:
        def __init__(self):
            self.download_calls = 0

        def download_and_register(self, model_id, artifact_filename, *, progress):
            self.download_calls += 1
            progress(100, 100)
            return SimpleNamespace(
                installed_model=SimpleNamespace(model_id=model_id),
                download=SimpleNamespace(path=tmp_path / artifact_filename),
            )

        def list_models(self):
            return [
                SimpleNamespace(
                    model=SimpleNamespace(
                        profile=SimpleNamespace(model_id="qwen3-4b-q4-k-m")
                    ),
                    installed=True,
                    missing_artifacts=(),
                )
            ]

    manager = FakeManager()
    monkeypatch.setattr(model_cli, "_create_manager", lambda: manager)

    result = model_cli.main([
        "download",
        "qwen3-4b-q4-k-m",
        "Qwen3-4B-Q4_K_M.gguf",
    ])

    output = capsys.readouterr()
    assert result == 0
    assert manager.download_calls == 1
    assert "Downloaded and registered artifact" in output.out
    assert "fully installed" in output.out



def test_list_json_exposes_stable_model_and_installation_contract(
    tmp_path, monkeypatch, capsys
):
    import json

    catalogue = Path(__file__).parents[1] / "neon_ai" / "data" / "models.json"
    model_root = tmp_path / "models"
    monkeypatch.setenv("NEON_MODEL_CATALOGUE", str(catalogue))
    monkeypatch.setenv("NEON_MODEL_DIR", str(model_root))

    result = model_cli.main(["list", "--json"])

    output = capsys.readouterr().out
    payload = json.loads(output)
    assert result == 0
    assert payload["schema_version"] == 1
    assert len(payload["models"]) == 1
    model = payload["models"][0]
    assert model["id"] == "qwen3-4b-q4-k-m"
    assert model["capabilities"] == ["reasoning"]
    assert model["installation"]["installed"] is False
    assert model["installation"]["missing_artifacts"] == ["Qwen3-4B-Q4_K_M.gguf"]
    assert model["artifacts"][0]["size_bytes"] > 0
    assert "url" not in model["artifacts"][0]
    assert not (model_root / model["id"]).exists()
