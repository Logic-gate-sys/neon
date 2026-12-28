"""Optional llama.cpp local inference adapter.

Neon does not install runtimes or model weights. This adapter starts an
already-installed llama-server executable only for a verified local model
registered by the user. It binds exclusively to loopback and exposes the
server through the existing OpenAI-compatible provider boundary.
"""
from __future__ import annotations

import shutil
import socket
import subprocess
import time
from collections.abc import Callable
from dataclasses import dataclass
from pathlib import Path
from urllib.error import HTTPError, URLError
from urllib.request import urlopen

from .catalogue import CatalogueModel
from .model_routing import Capability, ExecutionLocation
from .registry import InstalledModelRegistry


class LocalRuntimeError(RuntimeError):
    """A local model runtime could not be started or managed."""


@dataclass(frozen=True, slots=True)
class LlamaCppConfig:
    executable: str | Path
    context_size: int = 4096
    threads: int = 4
    gpu_layers: int = 0
    startup_timeout_seconds: float = 120.0
    shutdown_timeout_seconds: float = 5.0

    def __post_init__(self) -> None:
        if self.context_size <= 0 or self.threads <= 0 or self.gpu_layers < 0:
            raise ValueError("Runtime context, thread and GPU layer settings are invalid.")
        if self.startup_timeout_seconds <= 0 or self.shutdown_timeout_seconds <= 0:
            raise ValueError("Runtime timeouts must be positive.")


@dataclass(slots=True)
class RuntimeSession:
    model_id: str
    base_url: str
    port: int
    _process: subprocess.Popen[bytes]


class LlamaCppRuntime:
    """Manages one local llama.cpp server process at a time."""

    def __init__(
        self,
        registry: InstalledModelRegistry,
        config: LlamaCppConfig,
        *,
        process_factory: Callable[..., subprocess.Popen[bytes]] = subprocess.Popen,
        health_probe: Callable[[str, float], bool] | None = None,
    ) -> None:
        self._registry = registry
        self._config = config
        self._process_factory = process_factory
        self._health_probe = health_probe or _probe_health
        self._session: RuntimeSession | None = None

    @property
    def session(self) -> RuntimeSession | None:
        if self._session is not None and self._session._process.poll() is not None:
            self._session = None
        return self._session

    def start(self, model: CatalogueModel) -> RuntimeSession:
        """Start an installed model after verifying its catalogue and registry state."""
        if self.session is not None:
            if self._session.model_id == model.profile.model_id:
                return self._session
            # The router has explicitly selected a different eligible local model.
            # Unload the previous model before admitting the next one.
            self.stop()

        if model.profile.location is not ExecutionLocation.LOCAL:
            raise LocalRuntimeError("The llama.cpp adapter only runs local models.")
        if model.runtime != "llama.cpp":
            raise LocalRuntimeError(f"Model runtime '{model.runtime}' is not supported by this adapter.")
        if Capability.REASONING not in model.profile.capabilities:
            raise LocalRuntimeError("This initial llama.cpp adapter supports reasoning models only.")

        installed = self._registry.get(model.profile.model_id)
        if installed is None:
            raise LocalRuntimeError("Model is not installed in Neon's local registry.")
        expected_capabilities = tuple(sorted(value.value for value in model.profile.capabilities))
        if (
            installed.revision != model.revision
            or installed.license_id != model.license_id
            or installed.runtime != model.runtime
            or installed.capabilities != expected_capabilities
            or not {
                artifact.filename for artifact in model.artifacts
            }.issubset({artifact.filename for artifact in installed.artifacts})
            or not self._registry.verify(model.profile.model_id)
        ):
            raise LocalRuntimeError("Installed model is stale or failed integrity verification.")

        gguf_files = [
            artifact
            for artifact in installed.artifacts
            if artifact.filename.lower().endswith(".gguf")
        ]
        if len(gguf_files) != 1:
            raise LocalRuntimeError("This adapter requires exactly one registered GGUF model file.")
        model_path = (self._registry.model_root / gguf_files[0].relative_path).resolve()
        try:
            model_path.relative_to(self._registry.model_root)
        except ValueError as exc:
            raise LocalRuntimeError("Registered model path escapes the managed model directory.") from exc

        executable = self._resolve_executable(self._config.executable)
        port = _available_loopback_port()
        command = [
            str(executable),
            "--model",
            str(model_path),
            "--alias",
            model.profile.model_id,
            "--no-webui",
            "--host",
            "127.0.0.1",
            "--port",
            str(port),
            "--ctx-size",
            str(self._config.context_size),
            "--threads",
            str(self._config.threads),
            "--n-gpu-layers",
            str(self._config.gpu_layers),
        ]
        try:
            process = self._process_factory(
                command,
                stdin=subprocess.DEVNULL,
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
                shell=False,
                close_fds=True,
            )
        except OSError as exc:
            raise LocalRuntimeError(f"Could not launch llama-server: {exc}") from exc

        base_url = f"http://127.0.0.1:{port}/v1"
        deadline = time.monotonic() + self._config.startup_timeout_seconds
        while time.monotonic() < deadline:
            return_code = process.poll()
            if return_code is not None:
                raise LocalRuntimeError(f"llama-server exited during startup (code {return_code}).")
            if self._health_probe(f"http://127.0.0.1:{port}/health", 1.0):
                self._session = RuntimeSession(
                    model_id=model.profile.model_id,
                    base_url=base_url,
                    port=port,
                    _process=process,
                )
                return self._session
            time.sleep(0.1)

        _stop_process(process, self._config.shutdown_timeout_seconds)
        raise LocalRuntimeError("llama-server did not become healthy before the startup timeout.")

    def stop(self) -> None:
        """Stop the active server and release its process resources."""
        session = self._session
        self._session = None
        if session is not None:
            _stop_process(session._process, self._config.shutdown_timeout_seconds)

    def shutdown(self) -> None:
        self.stop()

    def _resolve_executable(self, configured: str | Path) -> Path:
        value = str(configured)
        candidate = Path(value).expanduser()
        if candidate.is_file():
            return candidate.resolve()
        located = shutil.which(value)
        if located is None:
            raise LocalRuntimeError(
                "llama-server was not found. Install llama.cpp separately and configure its executable path."
            )
        return Path(located).resolve()


def _available_loopback_port() -> int:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as listener:
        listener.bind(("127.0.0.1", 0))
        return int(listener.getsockname()[1])


def _probe_health(url: str, timeout: float) -> bool:
    try:
        with urlopen(url, timeout=timeout) as response:
            return 200 <= response.status < 300
    except (HTTPError, URLError, TimeoutError, OSError):
        return False


def _stop_process(process: subprocess.Popen[bytes], timeout: float) -> None:
    if process.poll() is not None:
        return
    process.terminate()
    try:
        process.wait(timeout=timeout)
    except subprocess.TimeoutExpired:
        process.kill()
        process.wait(timeout=timeout)
