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
from .contracts import (
    ObservedAccessibilityElement,
    ObservedTarget,
    PlannedAction,
    PlanningContext,
    RiskLevel,
    TaskPlan,
)
from .downloader import DownloadCancelled, DownloadError, DownloadResult, ModelDownloadManager
from .hardware import current_hardware_snapshot
from .local_provider import LlamaCppPlanningProvider
from .model_manager import ModelAvailability, ModelInstallResult, ModelManager, ModelManagerError
from .planner import PlanningError, create_plan
from .provider_factory import create_planning_provider_from_env
from .providers import ModelProvider, ModelProviderError, OpenAICompatibleProvider
from .registry import InstalledArtifact, InstalledModel, InstalledModelRegistry, RegistryError
from .routed_provider import RoutedModelProvider
from .runtime import LlamaCppConfig, LlamaCppRuntime, LocalRuntimeError, RuntimeSession

__all__ = [
    "CatalogueError",
    "CatalogueModel",
    "DownloadCancelled",
    "DownloadError",
    "DownloadResult",
    "EmbeddingCapability",
    "EmbeddingRequest",
    "EmbeddingResult",
    "InstalledArtifact",
    "InstalledModel",
    "InstalledModelRegistry",
    "LlamaCppConfig",
    "LlamaCppPlanningProvider",
    "LlamaCppRuntime",
    "LocalRuntimeError",
    "ModelAvailability",
    "ModelCatalogue",
    "ModelDownloadManager",
    "ModelInstallResult",
    "ModelManager",
    "ModelManagerError",
    "ModelProvider",
    "ModelProviderError",
    "ObservedAccessibilityElement",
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
    "create_planning_provider_from_env",
    "current_hardware_snapshot",
    "load_catalogue",

]
