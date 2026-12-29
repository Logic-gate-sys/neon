"""Stable contracts for Neon's independently replaceable AI capabilities.

These protocols describe capability inputs and outputs, not model APIs. A
provider adapter is responsible for translating between these contracts and
the selected model/runtime.
"""
from __future__ import annotations

from dataclasses import dataclass
from typing import Protocol

from .contracts import PlanningContext, TaskPlan


@dataclass(frozen=True, slots=True)
class VisionRequest:
    image: bytes
    media_type: str
    instruction: str
    context: str | None = None


@dataclass(frozen=True, slots=True)
class VisualObservation:
    description: str
    region: tuple[float, float, float, float] | None = None


@dataclass(frozen=True, slots=True)
class VisionResult:
    summary: str
    observations: tuple[VisualObservation, ...]


class VisionCapability(Protocol):
    def analyze(self, request: VisionRequest) -> VisionResult: ...


@dataclass(frozen=True, slots=True)
class TranscriptionRequest:
    audio: bytes
    media_type: str
    language_hint: str | None = None
    sample_rate_hz: int = 16000


@dataclass(frozen=True, slots=True)
class Transcript:
    text: str
    language: str | None = None
    confidence: float | None = None


class SpeechRecognitionCapability(Protocol):
    def transcribe(self, request: TranscriptionRequest) -> Transcript: ...


@dataclass(frozen=True, slots=True)
class SpeechSynthesisRequest:
    text: str
    voice: str | None = None
    locale: str | None = None
    output_format: str = "wav"


@dataclass(frozen=True, slots=True)
class SpeechAudio:
    audio: bytes
    media_type: str
    sample_rate_hz: int | None = None


class SpeechGenerationCapability(Protocol):
    def synthesize(self, request: SpeechSynthesisRequest) -> SpeechAudio: ...


@dataclass(frozen=True, slots=True)
class EmbeddingRequest:
    texts: tuple[str, ...]
    purpose: str = "retrieval"


@dataclass(frozen=True, slots=True)
class EmbeddingResult:
    vectors: tuple[tuple[float, ...], ...]
    dimensions: int
    model_id: str


class EmbeddingCapability(Protocol):
    def embed(self, request: EmbeddingRequest) -> EmbeddingResult: ...


class ReasoningCapability(Protocol):
    def plan(self, context: PlanningContext) -> TaskPlan: ...
