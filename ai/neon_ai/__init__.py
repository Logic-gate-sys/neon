"""Neon's modular intelligence capabilities."""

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
from .catalogue import CatalogueError, CatalogueModel, ModelCatalogue, load_catalogue
from .registry import InstalledArtifact, InstalledModel, InstalledModelRegistry, RegistryError
from .contracts import ObservedTarget, PlannedAction, PlanningContext, RiskLevel, TaskPlan
from .planner import PlanningError, create_plan
from .providers import ModelProvider, ModelProviderError, OpenAICompatibleProvider
from .routed_provider import RoutedModelProvider

__all__ = [
    "CatalogueError",
    "CatalogueModel",
    "create_plan",
    "EmbeddingCapability",
    "EmbeddingRequest",
    "EmbeddingResult",
    "InstalledArtifact",
    "InstalledModel",
    "InstalledModelRegistry",
    "load_catalogue",
    "ModelCatalogue",
    "ModelProvider",
    "ModelProviderError",
    "ObservedTarget",
    "OpenAICompatibleProvider",
    "PlannedAction",
    "PlanningContext",
    "PlanningError",
    "ReasoningCapability",
    "RegistryError",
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

]
