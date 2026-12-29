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
from .generation import VisualGenerationService, VisualSpec, VisualSpecError, validate_visual_spec
from .grounding import ChangedRegion, GroundedElement, GroundingError, OnnxUiElementDetector
from .hardware import current_hardware_snapshot
from .learning import DemoRecorder, LearningError, SkillLearningService, WorkflowSkill
from .local_provider import LlamaCppPlanningProvider
from .model_manager import ModelAvailability, ModelInstallResult, ModelManager, ModelManagerError
from .planner import PlanningError, create_plan
from .provider_factory import create_planning_provider_from_env
from .providers import ModelProvider, ModelProviderError, OpenAICompatibleProvider
from .registry import InstalledArtifact, InstalledModel, InstalledModelRegistry, RegistryError
from .routed_provider import RoutedModelProvider
from .runtime import (
    CapabilityRuntime,
    LlamaCppConfig,
    LlamaCppRuntime,
    LocalRuntimeError,
    RuntimeSession,
    SharedLiveContext,
)
from .voice import (
    ContextualSpeechAssistant,
    FasterWhisperSTT,
    KokoroTTS,
    PiperTTS,
    SileroVad,
    VoiceLoop,
    VoiceTurn,
)

__all__ = [
    "CapabilityRuntime",
    "CatalogueError",
    "CatalogueModel",
    "ChangedRegion",
    "ContextualSpeechAssistant",
    "DemoRecorder",
    "DownloadCancelled",
    "DownloadError",
    "DownloadResult",
    "EmbeddingCapability",
    "EmbeddingRequest",
    "EmbeddingResult",
    "FasterWhisperSTT",
    "GroundedElement",
    "GroundingError",
    "InstalledArtifact",
    "InstalledModel",
    "InstalledModelRegistry",
    "KokoroTTS",
    "LearningError",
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
    "OnnxUiElementDetector",
    "OpenAICompatibleProvider",
    "PiperTTS",
    "PlannedAction",
    "PlanningContext",
    "PlanningError",
    "ReasoningCapability",
    "RegistryError",
    "RiskLevel",
    "RoutedModelProvider",
    "RuntimeSession",
    "SharedLiveContext",
    "SileroVad",
    "SkillLearningService",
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
    "VisualGenerationService",
    "VisualObservation",
    "VisualSpec",
    "VisualSpecError",
    "VoiceLoop",
    "VoiceTurn",
    "WorkflowSkill",
    "create_plan",
    "create_planning_provider_from_env",
    "current_hardware_snapshot",
    "load_catalogue",
    "validate_visual_spec",
]
