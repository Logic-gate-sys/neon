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
import threading
import time
from collections.abc import Callable, Iterator
from contextlib import contextmanager
from dataclasses import dataclass
from pathlib import Path
from urllib.error import HTTPError, URLError
from urllib.request import urlopen

from .catalogue import CatalogueModel
from .model_routing import Capability, ExecutionLocation
from .process_metrics import ProcessResourceUsage, measure_process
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
    idle_timeout_seconds: float = 300.0
    idle_check_interval_seconds: float = 5.0

    def __post_init__(self) -> None:
        if self.context_size <= 0 or self.threads <= 0 or self.gpu_layers < 0:
            raise ValueError("Runtime context, thread and GPU layer settings are invalid.")
        if (
            self.startup_timeout_seconds <= 0
            or self.shutdown_timeout_seconds <= 0
            or self.idle_timeout_seconds < 0
            or self.idle_check_interval_seconds <= 0
        ):
            raise ValueError("Runtime timeouts must be positive; idle timeout may be zero.")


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
        metrics_reader: Callable[[subprocess.Popen[bytes]], ProcessResourceUsage] = measure_process,
    ) -> None:
        self._registry = registry
        self._config = config
        self._process_factory = process_factory
        self._health_probe = health_probe or _probe_health
        self._metrics_reader = metrics_reader
        self._session: RuntimeSession | None = None
        self._lock = threading.RLock()
        self._monitor_stop = threading.Event()
        self._active_requests = 0
        self._last_used = time.monotonic()
        self._closed = False
        self._monitor: threading.Thread | None = None
        if config.idle_timeout_seconds > 0:
            self._monitor = threading.Thread(
                target=self._monitor_idle,
                name="neon-local-model-idle-monitor",
                daemon=True,
            )
            self._monitor.start()

    @property
    def session(self) -> RuntimeSession | None:
        with self._lock:
            return self._live_session_locked()

    def resource_usage(self) -> ProcessResourceUsage | None:
        """Return live process metrics, or None when no model is loaded."""
        with self._lock:
            session = self._live_session_locked()
            if session is None:
                return None
            try:
                return self._metrics_reader(session._process)
            except (OSError, RuntimeError, ValueError) as exc:
                raise LocalRuntimeError(f"Could not measure local model resource use: {exc}") from exc

    def _live_session_locked(self) -> RuntimeSession | None:
        if self._session is not None and self._session._process.poll() is not None:
            self._session = None
        return self._session

    def start(self, model: CatalogueModel) -> RuntimeSession:
        """Start an installed model after verifying its catalogue and registry state."""
        with self._lock:
            return self._start_locked(model)

    def _start_locked(self, model: CatalogueModel) -> RuntimeSession:
        if self._closed:
            raise LocalRuntimeError("The local model runtime has been shut down.")
        if model.profile.location is not ExecutionLocation.LOCAL:
            raise LocalRuntimeError("The llama.cpp adapter only runs local models.")
        if model.runtime != "llama.cpp":
            raise LocalRuntimeError(f"Model runtime '{model.runtime}' is not supported by this adapter.")
        if Capability.REASONING not in model.profile.capabilities:
            raise LocalRuntimeError("This initial llama.cpp adapter supports reasoning models only.")

        active_session = self._live_session_locked()
        if active_session is not None and active_session.model_id == model.profile.model_id:
            self._last_used = time.monotonic()
            return active_session
        if self._active_requests:
            raise LocalRuntimeError("Cannot switch or restart models while a model request is active.")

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
        # Keep the current model available if the newly selected model fails validation.
        if active_session is not None:
            self._stop_locked()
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
                self._last_used = time.monotonic()
                return self._session
            time.sleep(0.1)

        _stop_process(process, self._config.shutdown_timeout_seconds)
        raise LocalRuntimeError("llama-server did not become healthy before the startup timeout.")

    @contextmanager
    def activity(self, model: CatalogueModel) -> Iterator[RuntimeSession]:
        """Protect a model from idle unloading while a request is in flight."""
        with self._lock:
            session = self._start_locked(model)
            self._active_requests += 1
            self._last_used = time.monotonic()
        try:
            yield session
        finally:
            with self._lock:
                self._active_requests = max(0, self._active_requests - 1)
                self._last_used = time.monotonic()

    def unload_if_idle(self, *, now: float | None = None) -> bool:
        """Unload the model after the configured idle interval."""
        with self._lock:
            if self._active_requests or self._live_session_locked() is None:
                return False
            current_time = time.monotonic() if now is None else now
            if current_time - self._last_used < self._config.idle_timeout_seconds:
                return False
            self._stop_locked()
            return True

    def _monitor_idle(self) -> None:
        while not self._monitor_stop.wait(self._config.idle_check_interval_seconds):
            self.unload_if_idle()

    def _stop_locked(self) -> None:
        session = self._session
        self._session = None
        if session is not None:
            _stop_process(session._process, self._config.shutdown_timeout_seconds)

    def stop(self) -> None:
        """Stop the active server and release its process resources."""
        with self._lock:
            if self._active_requests:
                raise LocalRuntimeError("Cannot stop the local model while a request is active.")
            self._stop_locked()

    def shutdown(self) -> None:
        """Stop idle monitoring and release the active model."""
        if self._closed:
            return
        self._monitor_stop.set()
        if self._monitor is not None and self._monitor is not threading.current_thread():
            self._monitor.join(timeout=self._config.shutdown_timeout_seconds + 1)
        with self._lock:
            if self._active_requests:
                raise LocalRuntimeError("Cannot shut down the local model while a request is active.")
            self._stop_locked()
            self._closed = True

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
