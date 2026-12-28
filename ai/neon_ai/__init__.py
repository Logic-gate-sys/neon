"""Neon's modular intelligence capabilities."""

from .catalogue import CatalogueError, CatalogueModel, ModelCatalogue, load_catalogue
from .capabilities import (
    EmbeddingCapability,
    EmbeddingRequest,
    EmbeddingResult,
    ReasoningCapability,
    SpeechAudio,
    SpeechGenerationCapability,
    SpeechRecognitionCapability,
    SpeechSynthesisRequest,
    Transcript,
    TranscriptionRequest,
    VisionCapability,
    VisionRequest,
    VisionResult,
    VisualObservation,
)
from .contracts import ObservedTarget, PlannedAction, PlanningContext, RiskLevel, TaskPlan
from .planner import PlanningError, create_plan
from .providers import ModelProvider, ModelProviderError, OpenAICompatibleProvider
from .routed_provider import RoutedModelProvider

__all__ = [
    "CatalogueError",
    "CatalogueModel",
    "ModelCatalogue",
    "load_catalogue",
    "EmbeddingCapability",
    "EmbeddingRequest",
    "EmbeddingResult",
    "ModelProvider",
    "ModelProviderError",
    "ObservedTarget",
    "OpenAICompatibleProvider",
    "PlannedAction",
    "PlanningContext",
    "PlanningError",
    "ReasoningCapability",
    "RiskLevel",
    "RoutedModelProvider",
    "SpeechAudio",
    "SpeechGenerationCapability",
    "SpeechRecognitionCapability",
    "SpeechSynthesisRequest",
    "TaskPlan",
    "Transcript",
    "TranscriptionRequest",
    "VisionCapability",
    "VisionRequest",
    "VisionResult",
    "VisualObservation",
    "create_plan",
]
