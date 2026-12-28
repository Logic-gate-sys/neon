"""Explicit, resumable HTTPS model artifact downloads with integrity verification.

Downloading is a separate user-invoked operation. This manager never starts
downloads on its own and never registers or executes downloaded model files.
"""
from __future__ import annotations

import hashlib
import os
import re
import shutil
from collections.abc import Callable
from dataclasses import dataclass
from pathlib import Path
from threading import Lock
from urllib.error import HTTPError, URLError
from urllib.parse import urlsplit
from urllib.request import HTTPRedirectHandler, Request, build_opener

from .catalogue import CatalogueModel, ModelArtifact

_MODEL_ID = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$")
_CONTENT_RANGE = re.compile(r"^bytes (\d+)-(\d+)/(\d+)$")


class DownloadError(RuntimeError):
    """A model artifact could not be safely downloaded."""


class DownloadCancelled(DownloadError):
    """The user cancelled a model artifact download."""


@dataclass(frozen=True, slots=True)
class DownloadResult:
    path: Path
    size_bytes: int
    sha256: str
    resumed: bool


class HTTPSOnlyRedirectHandler(HTTPRedirectHandler):
    """Reject redirects that downgrade an artifact transfer away from HTTPS."""

    def redirect_request(self, request, file_pointer, code, message, headers, new_url):
        parsed = urlsplit(new_url)
        if (
            parsed.scheme != "https"
            or not parsed.hostname
            or parsed.username is not None
            or parsed.password is not None
            or parsed.fragment
        ):
            raise DownloadError("Model artifact redirects must remain on credential-free HTTPS.")
        return super().redirect_request(
            request, file_pointer, code, message, headers, new_url
        )


class ModelDownloadManager:
    """Downloads catalogue artifacts into a managed directory on explicit calls."""

    def __init__(
        self,
        model_root: str | Path,
        *,
        timeout_seconds: float = 30.0,
        chunk_size: int = 1024 * 1024,
        reserve_disk_bytes: int = 512 * 1024 * 1024,
        opener=None,
    ) -> None:
        if timeout_seconds <= 0 or chunk_size <= 0 or reserve_disk_bytes < 0:
            raise ValueError("Download timeout, chunk size or disk reserve is invalid.")
        self.model_root = Path(model_root).expanduser().resolve()
        self.model_root.mkdir(parents=True, exist_ok=True)
        self.timeout_seconds = timeout_seconds
        self.chunk_size = chunk_size
        self.reserve_disk_bytes = reserve_disk_bytes
        self._opener = opener or build_opener(HTTPSOnlyRedirectHandler())
        self._download_lock = Lock()

    def download_artifact(
        self,
        model: CatalogueModel,
        artifact: ModelArtifact,
        *,
        progress: Callable[[int, int], None] | None = None,
        cancelled: Callable[[], bool] | None = None,
        resume: bool = True,
    ) -> DownloadResult:
        """Serialize downloads through this manager to protect partial files."""
        with self._download_lock:
            return self._download_artifact(
                model,
                artifact,
                progress=progress,
                cancelled=cancelled,
                resume=resume,
            )

    def _download_artifact(
        self,
        model: CatalogueModel,
        artifact: ModelArtifact,
        *,
        progress: Callable[[int, int], None] | None = None,
        cancelled: Callable[[], bool] | None = None,
        resume: bool = True,
    ) -> DownloadResult:
        """Download one declared artifact; caller separately registers it after success."""
        if artifact not in model.artifacts:
            raise DownloadError("Artifact is not declared by this catalogue model.")
        model_id = model.profile.model_id
        if not _MODEL_ID.fullmatch(model_id):
            raise DownloadError("Model ID contains characters unsafe for a managed directory.")

        model_dir = self.model_root / model_id
        if model_dir.is_symlink():
            raise DownloadError("Managed model directory must not be a symbolic link.")
        model_dir.mkdir(parents=True, exist_ok=True)
        resolved_dir = model_dir.resolve()
        try:
            resolved_dir.relative_to(self.model_root)
        except ValueError as exc:
            raise DownloadError("Model directory escapes the managed model root.") from exc

        destination = resolved_dir / artifact.filename
        partial = resolved_dir / f".{artifact.filename}.part"
        if destination.is_symlink():
            destination.unlink()
        if destination.exists() and not destination.is_file():
            raise DownloadError("Artifact destination is not a regular file.")
        if destination.is_file() and _matches_artifact(destination, artifact):
            return DownloadResult(destination, artifact.size_bytes, artifact.sha256, False)

        if partial.is_symlink():
            partial.unlink()
        if partial.exists() and not partial.is_file():
            raise DownloadError("Partial download path is not a regular file.")

        offset = partial.stat().st_size if resume and partial.exists() else 0
        if offset == artifact.size_bytes and _matches_artifact(partial, artifact):
            os.replace(partial, destination)
            return DownloadResult(destination, artifact.size_bytes, artifact.sha256, True)
        if offset >= artifact.size_bytes:
            partial.unlink(missing_ok=True)
            offset = 0

        required_space = artifact.size_bytes - offset + self.reserve_disk_bytes
        if shutil.disk_usage(resolved_dir).free < required_space:
            raise DownloadError("Insufficient free disk space for the model artifact and reserve.")

        headers = {"User-Agent": "Neon-Model-Manager/0.1"}
        if offset:
            headers["Range"] = f"bytes={offset}-"
        request = Request(artifact.url, headers=headers)

        try:
            with self._opener.open(request, timeout=self.timeout_seconds) as response:
                status = getattr(response, "status", 200)
                response_offset = offset
                resumed = False
                if status == 206:
                    content_range = response.headers.get("Content-Range", "")
                    match = _CONTENT_RANGE.fullmatch(content_range)
                    if match is None:
                        raise DownloadError("Server returned an invalid Content-Range header.")
                    range_start, range_end, range_total = map(int, match.groups())
                    if range_start != offset or range_total != artifact.size_bytes:
                        raise DownloadError("Server returned a mismatched partial artifact range.")
                    if (
                        range_end < range_start
                        or range_end != range_total - 1
                        or range_end >= range_total
                    ):
                        raise DownloadError("Server returned an invalid partial artifact range.")
                    resumed = offset > 0
                elif status == 200:
                    response_offset = 0
                else:
                    raise DownloadError(f"Unexpected model download HTTP status: {status}.")

                expected_remaining = artifact.size_bytes - response_offset
                content_length = response.headers.get("Content-Length")
                if content_length is not None:
                    try:
                        declared_length = int(content_length)
                    except ValueError as exc:
                        raise DownloadError("Server returned an invalid Content-Length header.") from exc
                    if declared_length != expected_remaining:
                        raise DownloadError("Server Content-Length does not match catalogue metadata.")

                mode = "ab" if resumed else "wb"
                written = response_offset
                with partial.open(mode) as output:
                    while True:
                        if cancelled is not None and cancelled():
                            output.flush()
                            os.fsync(output.fileno())
                            raise DownloadCancelled("Model download cancelled; partial data was retained.")
                        chunk = response.read(self.chunk_size)
                        if not chunk:
                            break
                        written += len(chunk)
                        if written > artifact.size_bytes:
                            raise DownloadError("Downloaded artifact exceeded its declared size.")
                        output.write(chunk)
                        if progress is not None:
                            progress(written, artifact.size_bytes)
                    output.flush()
                    os.fsync(output.fileno())
        except (HTTPError, URLError, TimeoutError, OSError) as exc:
            raise DownloadError(f"Model artifact download failed: {exc}") from exc

        if not partial.is_file() or partial.stat().st_size != artifact.size_bytes:
            raise DownloadError("Downloaded artifact size does not match the catalogue.")
        if _sha256(partial) != artifact.sha256:
            partial.unlink(missing_ok=True)
            raise DownloadError("Downloaded artifact SHA-256 does not match the catalogue.")

        os.replace(partial, destination)
        return DownloadResult(destination, artifact.size_bytes, artifact.sha256, resumed)


def _matches_artifact(path: Path, artifact: ModelArtifact) -> bool:
    return (
        path.is_file()
        and path.stat().st_size == artifact.size_bytes
        and _sha256(path) == artifact.sha256
    )


def _sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as source:
        for chunk in iter(lambda: source.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()
