"""Command-line model catalogue and explicit download utility.

This is a developer/early-access management surface. It never downloads a
model unless the user invokes the explicit `download` subcommand.
"""
from __future__ import annotations

import argparse
import os
import sys
from pathlib import Path

from .catalogue import CatalogueError, load_catalogue
from .downloader import DownloadError, ModelDownloadManager
from .model_manager import ModelManager, ModelManagerError
from .model_routing import Capability
from .registry import InstalledModelRegistry, RegistryError


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(prog="neon-models")
    commands = parser.add_subparsers(dest="command", required=True)

    list_command = commands.add_parser("list", help="list curated catalogue entries")
    list_command.add_argument(
        "--capability",
        choices=[capability.value for capability in Capability],
    )
    list_command.add_argument(
        "--json",
        action="store_true",
        help="emit stable machine-readable catalogue and installation state",
    )

    download_command = commands.add_parser(
        "download",
        help="explicitly download and register one model artifact",
    )
    download_command.add_argument("model_id")
    download_command.add_argument("artifact_filename")

    verify_command = commands.add_parser("verify", help="verify a registered model")
    verify_command.add_argument("model_id")

    unregister_command = commands.add_parser(
        "unregister",
        help="remove model registry metadata without deleting files",
    )
    unregister_command.add_argument("model_id")

    args = parser.parse_args(argv)
    try:
        manager = _create_manager()
        if args.command == "list":
            capability = Capability(args.capability) if args.capability else None
            entries = manager.list_models(capability)
            if args.json:
                _write_models_json(entries)
            else:
                _list_models(manager, capability)
            return 0
        if args.command == "download":
            return _download_model(
                manager,
                args.model_id,
                args.artifact_filename,
            )
        if args.command == "verify":
            if not manager.verify_model(args.model_id):
                print(f"Model '{args.model_id}' is missing, stale or not fully verified.", file=sys.stderr)
                return 1
            print(f"Verified: {args.model_id}")
            return 0
        if args.command == "unregister":
            if not manager.remove_registration(args.model_id):
                print(f"Model '{args.model_id}' is not registered.", file=sys.stderr)
                return 1
            print(f"Removed registry entry for {args.model_id}; model files were left untouched.")
            return 0
    except (CatalogueError, DownloadError, ModelManagerError, RegistryError, OSError, ValueError) as exc:
        print(f"Neon model manager: {exc}", file=sys.stderr)
        return 1
    return 2


def _create_manager() -> ModelManager:
    catalogue_path = Path(
        os.getenv(
            "NEON_MODEL_CATALOGUE",
            str(Path(__file__).resolve().parent / "data" / "models.json"),
        )
    ).expanduser()
    model_root = Path(
        os.getenv("NEON_MODEL_DIR", str(Path.home() / ".neon" / "models"))
    ).expanduser()
    catalogue = load_catalogue(catalogue_path)
    registry = InstalledModelRegistry(model_root)
    downloader = ModelDownloadManager(model_root)
    return ModelManager(catalogue, registry, downloader)


def _list_models(manager: ModelManager, capability: Capability | None) -> None:
    entries = manager.list_models(capability)
    if not entries:
        print("No models are currently listed for this capability.")
        return
    for entry in entries:
        if entry.installed:
            status = "installed and verified"
        elif entry.verified:
            status = "partially installed"
        elif entry.installed_artifacts:
            status = "integrity check failed"
        else:
            status = "available; not downloaded"
        print(f"{entry.model.profile.model_id} — {entry.model.display_name} [{status}]")
        print(f"  Runtime: {entry.model.runtime} | License: {entry.model.license_id}")
        print(f"  Capabilities: {', '.join(sorted(item.value for item in entry.model.profile.capabilities))}")
        if entry.missing_artifacts:
            print(f"  Missing artifacts: {', '.join(entry.missing_artifacts)}")


def _download_model(
    manager: ModelManager,
    model_id: str,
    artifact_filename: str,
) -> int:
    def progress(received: int, total: int) -> None:
        percentage = min(100, int(received * 100 / total))
        print(
            f"\rDownloading {artifact_filename}: {percentage}% "
            f"({received:,}/{total:,} bytes)",
            end="",
            file=sys.stderr,
            flush=True,
        )

    try:
        result = manager.download_and_register(
            model_id,
            artifact_filename,
            progress=progress,
        )
    except KeyboardInterrupt:
        print("\nDownload cancelled. Partial data is retained for resuming.", file=sys.stderr)
        return 130
    print(file=sys.stderr)
    print(f"Downloaded and registered artifact for: {result.installed_model.model_id}")
    print(f"Artifact: {result.download.path}")
    availability = next(
        entry for entry in manager.list_models()
        if entry.model.profile.model_id == result.installed_model.model_id
    )
    if availability.installed:
        print("Model is fully installed and verified; runtime selection remains subject to resource policy.")
    else:
        print(f"Additional artifacts are required before the model can run: {', '.join(availability.missing_artifacts)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())



def _write_models_json(entries) -> None:
    import json

    payload = {
        "schema_version": 1,
        "models": [
            {
                "id": entry.model.profile.model_id,
                "display_name": entry.model.display_name,
                "description": entry.model.description,
                "publisher": entry.model.publisher,
                "repository": entry.model.repository,
                "revision": entry.model.revision,
                "license": entry.model.license_id,
                "runtime": entry.model.runtime,
                "capabilities": sorted(
                    capability.value for capability in entry.model.profile.capabilities
                ),
                "location": entry.model.profile.location.value,
                "estimated_memory_mb": entry.model.profile.estimated_memory_mb,
                "estimated_gpu_memory_mb": entry.model.profile.estimated_gpu_memory_mb,
                "quality_score": entry.model.profile.quality_score,
                "installation": {
                    "installed": entry.installed,
                    "verified": entry.verified,
                    "installed_artifacts": list(entry.installed_artifacts),
                    "missing_artifacts": list(entry.missing_artifacts),
                },
                "artifacts": [
                    {
                        "filename": artifact.filename,
                        "size_bytes": artifact.size_bytes,
                        "sha256": artifact.sha256,
                    }
                    for artifact in entry.model.artifacts
                ],
            }
            for entry in entries
        ],
    }
    json.dump(payload, sys.stdout, ensure_ascii=False, separators=(",", ":"))
    sys.stdout.write("\\n")
