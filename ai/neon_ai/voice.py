"""Local two-way Voice mode adapters sharing Neon's live context.

Audio capture/playback belongs to the surface or OS adapter. This module only
accepts audio frames and returns synthesized audio, keeping it testable and
independent of a particular microphone API.
"""
from __future__ import annotations

import io
import wave
from dataclasses import dataclass
from pathlib import Path
from typing import Any, Protocol

from .capabilities import SpeechAudio, SpeechSynthesisRequest, Transcript, TranscriptionRequest


class VoiceError(RuntimeError):
    """A local speech component is unavailable or failed."""


class VoiceActivityDetector(Protocol):
    def contains_speech(self, audio: bytes, sample_rate_hz: int) -> bool: ...


class SpeechAssistant(Protocol):
    def respond(self, transcript: str, context: list[dict[str, Any]]) -> str: ...


class SharedContext(Protocol):
    def append(self, source: str, content: str, metadata: dict[str, Any] | None = None) -> None: ...
    def snapshot(self) -> list[dict[str, Any]]: ...


class SileroVad:
    """Silero VAD adapter for mono PCM16 input."""

    def __init__(self, model: Any | None = None, *, threshold: float = 0.5) -> None:
        if not 0.0 <= threshold <= 1.0:
            raise ValueError("VAD threshold must be between zero and one.")
        self._model = model
        self.threshold = threshold

    def _get_model(self) -> Any:
        if self._model is None:
            try:
                from silero_vad import load_silero_vad
            except ImportError as exc:
                raise VoiceError("Install the optional silero-vad dependency for Voice mode.") from exc
            self._model = load_silero_vad()
        return self._model

    def contains_speech(self, audio: bytes, sample_rate_hz: int) -> bool:
        if sample_rate_hz not in (8000, 16000, 32000, 48000) or len(audio) < 2:
            raise ValueError("Silero VAD expects PCM16 audio at a supported sample rate.")
        try:
            import numpy as np
            import torch
            from silero_vad import get_speech_timestamps
        except ImportError as exc:
            raise VoiceError("Silero VAD requires numpy, torch and silero-vad.") from exc
        samples = np.frombuffer(audio, dtype=np.int16).astype(np.float32) / 32768.0
        tensor = torch.from_numpy(samples)
        spans = get_speech_timestamps(
            tensor, self._get_model(), sampling_rate=sample_rate_hz,
            threshold=self.threshold, return_seconds=False,
        )
        return bool(spans)


class FasterWhisperSTT:
    """Local faster-whisper adapter; model_path must already exist on disk."""

    def __init__(self, model_path: str | Path, *, device: str = "auto",
                 compute_type: str = "int8", model: Any | None = None) -> None:
        self.model_path = Path(model_path)
        self.device = device
        self.compute_type = compute_type
        self._model = model

    def _get_model(self) -> Any:
        if self._model is None:
            if not self.model_path.exists():
                raise VoiceError(f"Local Whisper model is not installed: {self.model_path}")
            try:
                from faster_whisper import WhisperModel
            except ImportError as exc:
                raise VoiceError("Install faster-whisper to enable local speech recognition.") from exc
            self._model = WhisperModel(
                str(self.model_path), device=self.device, compute_type=self.compute_type
            )
        return self._model

    def transcribe(self, request: TranscriptionRequest) -> Transcript:
        if request.media_type not in ("audio/pcm;format=s16le", "audio/wav"):
            raise ValueError("Voice STT accepts PCM16 or WAV audio.")
        source: Any = io.BytesIO(request.audio)
        if request.media_type == "audio/pcm;format=s16le":
            source = _pcm16_to_wav(request.audio, request.sample_rate_hz)
        segments, info = self._get_model().transcribe(
            source, language=request.language_hint, vad_filter=False
        )
        text = " ".join(segment.text.strip() for segment in segments).strip()
        return Transcript(text=text, language=getattr(info, "language", None))


class PiperTTS:
    """Local Piper TTS adapter using an already-installed voice model."""

    def __init__(self, model_path: str | Path, *, config_path: str | Path | None = None) -> None:
        self.model_path = Path(model_path)
        self.config_path = Path(config_path) if config_path else None
        self._voice: Any | None = None

    def _get_voice(self) -> Any:
        if self._voice is None:
            if not self.model_path.is_file():
                raise VoiceError(f"Local Piper voice model is not installed: {self.model_path}")
            try:
                from piper import PiperVoice
            except ImportError as exc:
                raise VoiceError("Install piper-tts to enable local speech synthesis.") from exc
            self._voice = PiperVoice.load(
                str(self.model_path),
                config_path=str(self.config_path) if self.config_path else None,
            )
        return self._voice

    def synthesize(self, request: SpeechSynthesisRequest) -> SpeechAudio:
        output = io.BytesIO()
        self._get_voice().synthesize_wav(request.text, output)
        return SpeechAudio(output.getvalue(), "audio/wav")


class KokoroTTS:
    """Local Kokoro TTS adapter. The pipeline and voice are injected or loaded lazily."""

    def __init__(self, *, language_code: str = "a", voice: str = "af_heart",
                 pipeline: Any | None = None) -> None:
        self.language_code = language_code
        self.voice = voice
        self._pipeline = pipeline

    def _get_pipeline(self) -> Any:
        if self._pipeline is None:
            raise VoiceError(
                "Kokoro requires an already-loaded local pipeline; inject it with pipeline=."
            )
        return self._pipeline

    def synthesize(self, request: SpeechSynthesisRequest) -> SpeechAudio:
        try:
            import numpy as np
            import soundfile as sf
        except ImportError as exc:
            raise VoiceError("Kokoro synthesis requires numpy and soundfile.") from exc
        chunks = [
            np.asarray(audio)
            for _graphemes, _phonemes, audio in self._get_pipeline()(
                request.text, voice=request.voice or self.voice
            )
        ]
        if not chunks:
            raise VoiceError("Kokoro did not produce speech audio.")
        output = io.BytesIO()
        sf.write(output, np.concatenate(chunks), 24000, format="WAV")
        return SpeechAudio(output.getvalue(), "audio/wav", 24000)


@dataclass(frozen=True, slots=True)
class VoiceTurn:
    transcript: str
    response: str
    speech: SpeechAudio


def _pcm16_to_wav(audio: bytes, sample_rate_hz: int) -> io.BytesIO:
    output = io.BytesIO()
    with wave.open(output, "wb") as wav:
        wav.setnchannels(1)
        wav.setsampwidth(2)
        wav.setframerate(sample_rate_hz)
        wav.writeframes(audio)
    output.seek(0)
    return output


class VoiceLoop:
    """Connects VAD, STT, the shared assistant context and local TTS."""

    def __init__(self, vad: VoiceActivityDetector, stt: Any, tts: Any,
                 assistant: SpeechAssistant, context: SharedContext) -> None:
        self.vad = vad
        self.stt = stt
        self.tts = tts
        self.assistant = assistant
        self.context = context

    def turn(self, audio: bytes, *, sample_rate_hz: int = 16000,
             media_type: str = "audio/pcm;format=s16le",
             language_hint: str | None = None) -> VoiceTurn | None:
        if media_type != "audio/pcm;format=s16le":
            raise ValueError("VoiceLoop expects mono PCM16 audio frames.")
        if not self.vad.contains_speech(audio, sample_rate_hz):
            return None
        transcript = self.stt.transcribe(
            TranscriptionRequest(audio, media_type, language_hint, sample_rate_hz)
        )
        if not transcript.text.strip():
            return None
        self.context.append("voice", transcript.text, {"language": transcript.language})
        response = self.assistant.respond(transcript.text, self.context.snapshot())
        if not isinstance(response, str) or not response.strip():
            raise VoiceError("The shared assistant returned an empty Voice response.")
        self.context.append("assistant", response, {"mode": "voice"})
        speech = self.tts.synthesize(SpeechSynthesisRequest(response))
        return VoiceTurn(transcript.text, response, speech)


class ContextualSpeechAssistant:
    """Adapts the existing routed reasoning provider to the shared Voice context."""

    def __init__(self, provider: Any) -> None:
        self.provider = provider

    def respond(self, transcript: str, context: list[dict[str, Any]]) -> str:
        import json

        prompt = json.dumps(
            {"utterance": transcript, "live_context": context[-48:]},
            ensure_ascii=False,
            separators=(",", ":"),
        )
        return self.provider.complete(
            system=(
                "You are Neon's contextual Voice capability. Respond naturally and "
                "concisely about the user's current work. Use the supplied live context "
                "from Voice, Interact and Conversation. Do not claim to have acted."
            ),
            prompt=prompt,
        ).strip()
