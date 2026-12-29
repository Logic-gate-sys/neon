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
from collections import deque
from collections.abc import Callable, Iterator
from contextlib import contextmanager
from dataclasses import dataclass
from pathlib import Path
from threading import RLock
from typing import Any, ClassVar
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


# Capability services below are deliberately separate from LlamaCppRuntime:
# speech/vision adapters are optional and never alter model catalogue/routing.
class SharedLiveContext:
    """Bounded in-memory context shared by Voice, Interact and Conversation."""

    _SOURCES: ClassVar[frozenset[str]] = frozenset({"voice", "interact", "conversation", "assistant", "system"})

    def __init__(self, *, max_events: int = 256) -> None:
        if max_events < 1:
            raise ValueError("max_events must be positive.")
        self._events: deque[dict[str, object]] = deque(maxlen=max_events)
        self._lock = RLock()

    def append(
        self, source: str, content: str, metadata: dict[str, object] | None = None
    ) -> None:
        if source not in self._SOURCES:
            raise ValueError("Unknown live-context source.")
        if not isinstance(content, str) or not content.strip() or len(content) > 16_000:
            raise ValueError("Live-context content must be non-empty and bounded.")
        safe_metadata = dict(metadata or {})
        if len(safe_metadata) > 24:
            raise ValueError("Live-context metadata is too large.")
        with self._lock:
            self._events.append({
                "source": source,
                "content": content,
                "metadata": safe_metadata,
                "timestamp_ms": int(time.time() * 1000),
            })

    def snapshot(self) -> list[dict[str, object]]:
        with self._lock:
            return [dict(event) for event in self._events]


class CapabilityRuntime:
    """Dispatches the four optional AI capabilities behind one bridge boundary.

    Frame handles are resolved by the host-provided resolver. No screenshot
    serialization or window-management API is introduced in this process.
    """

    def __init__(
        self,
        *,
        grounding: Any | None = None,
        frame_resolver: Callable[[str], Any] | None = None,
        voice: Any | None = None,
        generation: Any | None = None,
        learning: Any | None = None,
        context: SharedLiveContext | None = None,
        skill_verifier: Callable[[Any], bool] | None = None,
    ) -> None:
        from .generation import VisualGenerationService
        from .learning import SkillLearningService

        self.context = context or SharedLiveContext()
        self.grounding = grounding
        self.frame_resolver = frame_resolver
        self.voice = voice
        self.generation = generation or VisualGenerationService()
        self.learning = learning or SkillLearningService()
        self.skill_verifier = skill_verifier


    def configure_voice(self, provider: Any, *, kokoro_pipeline: Any | None = None) -> None:
        """Configure local VAD/STT/TTS adapters around the selected reasoning provider."""
        import os

        from .voice import (
            ContextualSpeechAssistant,
            FasterWhisperSTT,
            KokoroTTS,
            PiperTTS,
            SileroVad,
            VoiceLoop,
        )

        whisper_path = os.environ.get("NEON_WHISPER_MODEL_PATH")
        if not whisper_path:
            raise LocalRuntimeError(
                "Set NEON_WHISPER_MODEL_PATH to an installed local faster-whisper model."
            )
        stt = FasterWhisperSTT(
            whisper_path,
            device=os.environ.get("NEON_WHISPER_DEVICE", "auto"),
            compute_type=os.environ.get("NEON_WHISPER_COMPUTE", "int8"),
        )
        piper_path = os.environ.get("NEON_PIPER_MODEL_PATH")
        if piper_path:
            tts = PiperTTS(piper_path, config_path=os.environ.get("NEON_PIPER_CONFIG_PATH"))
        elif os.environ.get("NEON_VOICE_TTS", "piper").lower() == "kokoro":
            if kokoro_pipeline is None:
                raise LocalRuntimeError(
                    "Kokoro mode requires an already-loaded local pipeline supplied by the host."
                )
            tts = KokoroTTS(
                language_code=os.environ.get("NEON_KOKORO_LANGUAGE", "a"),
                voice=os.environ.get("NEON_KOKORO_VOICE", "af_heart"),
                pipeline=kokoro_pipeline,
            )
        else:
            raise LocalRuntimeError(
                "Configure NEON_PIPER_MODEL_PATH or select NEON_VOICE_TTS=kokoro."
            )
        self.voice = VoiceLoop(
            SileroVad(), stt, tts, ContextualSpeechAssistant(provider), self.context
        )

    def dispatch(self, operation: str, payload: dict[str, Any]) -> dict[str, Any]:
        """Execute a bounded capability request; optional adapters are injected."""
        if operation == "context.append":
            self.context.append(
                str(payload.get("source", "")),
                str(payload.get("content", "")),
                payload.get("metadata") if isinstance(payload.get("metadata"), dict) else None,
            )
            return {"accepted": True, "events": len(self.context.snapshot())}
        if operation == "context.snapshot":
            return {"events": self.context.snapshot()}
        if operation == "grounding.detect":
            from .grounding import (
                ChangedRegion,
                GroundingError,
                OnnxUiElementDetector,
                SharedMemoryFrameResolver,
            )

            if self.grounding is None:
                try:
                    self.grounding = OnnxUiElementDetector.from_env()
                except GroundingError as exc:
                    raise LocalRuntimeError(
                        f"Local ONNX DirectML grounding is not configured: {exc}"
                    ) from exc
            if self.frame_resolver is None:
                self.frame_resolver = SharedMemoryFrameResolver()

            frame_id = payload.get("frame_id")
            raw_regions = payload.get("changed_regions")
            if not isinstance(frame_id, str) or not isinstance(raw_regions, list):
                raise ValueError("Grounding requires a frame_id and changed_regions list.")
            if len(raw_regions) > 256:
                raise ValueError("Grounding changed-region count exceeds the limit.")
            regions = tuple(
                ChangedRegion(
                    int(region["x"]), int(region["y"]),
                    int(region["width"]), int(region["height"]),
                )
                for region in raw_regions
                if isinstance(region, dict)
            )
            if len(regions) != len(raw_regions):
                raise ValueError("Grounding contains an invalid changed region.")
            if hasattr(self.frame_resolver, "resolve"):
                frame = self.frame_resolver.resolve(
                    frame_id,
                    width=int(payload.get("width", 0)),
                    height=int(payload.get("height", 0)),
                    channels=int(payload.get("channels", 4)),
                )
            else:
                frame = self.frame_resolver(frame_id)
            try:
                detections = self.grounding.detect_changed_regions(frame, regions)
            finally:
                close = getattr(frame, "close", None)
                if callable(close):
                    close()
            return {"detections": [
                {
                    "label": item.label, "score": item.score,
                    "bounds": {
                        "x": item.bounds.x, "y": item.bounds.y,
                        "width": item.bounds.width, "height": item.bounds.height,
                    },
                    "class_id": item.class_id,
                }
                for item in detections
            ]}
        if operation == "voice.turn":
            if self.voice is None:
                raise LocalRuntimeError("Local Voice adapters are not configured.")
            import base64

            encoded = payload.get("audio_base64")
            if not isinstance(encoded, str) or len(encoded) > 900_000:
                raise ValueError("Voice request requires bounded base64 audio.")
            try:
                audio = base64.b64decode(encoded, validate=True)
            except ValueError as exc:
                raise ValueError("Voice audio is not valid base64.") from exc
            turn = self.voice.turn(
                audio,
                sample_rate_hz=int(payload.get("sample_rate_hz", 16000)),
                media_type=str(payload.get("media_type", "audio/pcm;format=s16le")),
                language_hint=payload.get("language_hint"),
            )
            if turn is None:
                return {"status": "no_speech"}
            return {
                "status": "complete",
                "transcript": turn.transcript,
                "response": turn.response,
                "speech_base64": base64.b64encode(turn.speech.audio).decode("ascii"),
                "speech_media_type": turn.speech.media_type,
                "sample_rate_hz": turn.speech.sample_rate_hz,
            }
        if operation == "generation.create":
            return {"visual_spec": self.generation.create(payload.get("spec", {}))}
        if operation == "learning.ingest":
            count = self.learning.ingest_documentation(
                str(payload.get("app_id", "")),
                str(payload.get("source", "")),
                str(payload.get("content", "")),
            )
            return {"chunks_ingested": count}
        if operation == "learning.demo.start":
            self.learning.recorder.start(
                str(payload.get("app_id", "")),
                user_authorized=payload.get("user_authorized") is True,
            )
            return {"recording": True}
        if operation == "learning.demo.record":
            from .learning import DemonstrationEvent

            raw_event = payload.get("event")
            if not isinstance(raw_event, dict):
                raise ValueError("Demo recording requires an event object.")
            event = DemonstrationEvent(
                app_id=str(raw_event.get("app_id", "")),
                action=str(raw_event.get("action", "")),
                control_role=str(raw_event.get("control_role", "")),
                target_label=raw_event.get("target_label"),
                timestamp_ms=int(raw_event.get("timestamp_ms", 0)),
            )
            return {"recorded": self.learning.recorder.record(event)}
        if operation == "learning.demo.stop":
            events = self.learning.recorder.stop()
            return {"events": [
                {
                    "app_id": event.app_id, "action": event.action,
                    "control_role": event.control_role, "target_label": event.target_label,
                    "timestamp_ms": event.timestamp_ms,
                }
                for event in events
            ]}
        if operation == "learning.skill.propose":
            skill = self.learning.propose_recorded_skill(
                str(payload.get("app_id", "")), str(payload.get("name", ""))
            )
            return {"skill_id": skill.skill_id, "status": skill.status}
        if operation == "learning.skill.verify":
            verifier = self.skill_verifier
            evidence_id = None
            if verifier is None:
                evidence = payload.get("executor_verification")
                if not isinstance(evidence, dict):
                    raise LocalRuntimeError(
                        "Workflow skill replay verification is not connected to the executor."
                    )
                evidence_id = evidence.get("evidence_id")
                outcomes = evidence.get("outcomes")
                if (
                    not isinstance(evidence_id, str)
                    or not evidence_id
                    or len(evidence_id) > 128
                    or not isinstance(outcomes, list)
                    or not outcomes
                    or len(outcomes) > 128
                    or not all(
                        isinstance(outcome, dict)
                        and isinstance(outcome.get("verified"), bool)
                        for outcome in outcomes
                    )
                ):
                    raise ValueError("Executor verification evidence is invalid.")
                passed = all(outcome["verified"] for outcome in outcomes)

                def verifier(_skill: Any) -> bool:
                    return passed
            skill = self.learning.verify_skill(
                str(payload.get("skill_id", "")), verifier
            )
            return {
                "skill_id": skill.skill_id,
                "status": skill.status,
                "verified": skill.verified,
                "evidence_id": evidence_id,
            }
        if operation == "learning.skill.feedback":
            skill = self.learning.feedback(
                str(payload.get("skill_id", "")),
                str(payload.get("feedback", "")),
                payload.get("correction"),
            )
            return {
                "skill_id": skill.skill_id, "status": skill.status,
                "verified": skill.verified, "correction": skill.correction,
            }
        raise ValueError(f"Unknown AI capability operation: {operation}")
