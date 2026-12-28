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
from .contracts import ObservedTarget, PlannedAction, PlanningContext, RiskLevel, TaskPlan
from .planner import PlanningError, create_plan
from .providers import ModelProvider, ModelProviderError, OpenAICompatibleProvider
from .registry import InstalledArtifact, InstalledModel, InstalledModelRegistry, RegistryError
from .routed_provider import RoutedModelProvider
from .runtime import LlamaCppConfig, LlamaCppRuntime, LocalRuntimeError, RuntimeSession

__all__ = [
    "CatalogueError",
    "CatalogueModel",
    "EmbeddingCapability",
    "EmbeddingRequest",
    "EmbeddingResult",
    "InstalledArtifact",
    "InstalledModel",
    "InstalledModelRegistry",
    "LlamaCppConfig",
    "LlamaCppRuntime",
    "LocalRuntimeError",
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
    "RuntimeSession",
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
    "load_catalogue",

]
