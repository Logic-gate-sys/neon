//! Version 1 of Neon's cross-component contracts.

use serde::{Deserialize, Serialize};

/// Stable identifier assigned to one user task.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String")]
pub struct TaskId(String);

impl TaskId {
    pub fn new(value: impl Into<String>) -> Result<Self, ContractError> {
        Self::try_from(value.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for TaskId {
    type Error = ContractError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        if value.trim().is_empty() {
            return Err(ContractError::EmptyTaskId);
        }
        Ok(Self(value))
    }
}

/// A reference to a user-selected target, without embedding platform handles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContextTarget {
    pub target_id: String,
    pub application: Option<String>,
    pub description: String,
}

/// Bounded context supplied to the harness for a task.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskContext {
    #[serde(default)]
    pub selected_targets: Vec<ContextTarget>,
    #[serde(default)]
    pub constraints: Vec<String>,
}

/// A candidate application/window exposed for explicit user selection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AvailableTarget {
    pub target_id: String,
    pub application: String,
    pub title: String,
}

/// A bounded observation of a target selected by the user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObservedTarget {
    pub target_id: String,
    pub application: Option<String>,
    pub title: Option<String>,
    /// Optional, policy-limited text from an accessibility or application API.
    pub content_excerpt: Option<String>,
    pub observed_at_unix_ms: u64,
}

/// A bounded, non-interactive element description from an explicitly selected window.
///
/// Labels are limited to safe control types; password controls never expose labels.
/// Element identifiers are synthetic and valid only within one perception snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObservedElement {
    pub target_id: String,
    pub element_id: String,
    pub parent_element_id: Option<String>,
    pub role: String,
    pub label: Option<String>,
    pub is_password: bool,
    pub depth: u8,
    pub is_enabled: Option<bool>,
    pub is_offscreen: Option<bool>,
}

/// Hard upper bounds for one accessibility observation.
pub const MAX_ACCESSIBILITY_ELEMENTS: usize = 64;
pub const MAX_ACCESSIBILITY_DEPTH: u8 = 4;
pub const MAX_ACCESSIBILITY_LABEL_CHARS: usize = 120;

/// Explicit limits applied to one perception pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PerceptionPolicy {
    pub max_targets: usize,
    pub max_excerpt_bytes: usize,
    pub include_content: bool,
    /// Enables bounded UI Automation structure and safe control labels.
    /// Disabled by default because accessible names can contain private data.
    #[serde(default)]
    pub include_accessibility: bool,
}

impl Default for PerceptionPolicy {
    fn default() -> Self {
        Self {
            max_targets: 4,
            max_excerpt_bytes: 4_096,
            include_content: false,
            include_accessibility: false,
        }
    }
}

/// Structured result of observing selected targets only.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PerceptionSnapshot {
    pub targets: Vec<ObservedTarget>,
    #[serde(default)]
    pub accessibility_elements: Vec<ObservedElement>,
    pub warnings: Vec<String>,
}

/// Maximum user goal length accepted by protocol-v1 task requests.
pub const MAX_TASK_GOAL_CHARS: usize = 512;

/// A task request entering the harness.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskRequest {
    pub protocol_version: String,
    pub task_id: TaskId,
    pub goal: String,
    pub context: TaskContext,
    pub created_at_unix_ms: u64,
}

/// Coarse-grained lifecycle state exposed across component boundaries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    Draft,
    Ready,
    AwaitingApproval,
    Running,
    Paused,
    Completed,
    Failed,
    Cancelled,
    HandedBack,
}

/// Relative impact classification used to communicate action risk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RiskLevel {
    Low,
    Moderate,
    High,
}

/// A typed, narrowly scoped computer operation. Platform handles never cross this boundary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ActionCommand {
    /// Bring an explicitly selected desktop window to the foreground.
    FocusWindow { target_id: String },
    /// Minimize an explicitly selected desktop window; this is reversible by focusing it again.
    MinimizeWindow { target_id: String },
}

/// One bounded action proposed by an intelligence capability.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionStep {
    pub step_id: String,
    pub description: String,
    pub expected_outcome: String,
    pub risk: RiskLevel,
    pub requires_approval: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<ActionCommand>,
}

/// A plan is a proposal; it is not permission to execute its steps.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskPlan {
    pub protocol_version: String,
    pub task_id: TaskId,
    pub revision: u32,
    pub summary: String,
    pub steps: Vec<ActionStep>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalDecision {
    Approved,
    Rejected,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovalResponse {
    pub task_id: TaskId,
    pub plan_revision: u32,
    pub decision: ApprovalDecision,
    pub decided_at_unix_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionOutcome {
    pub task_id: TaskId,
    pub step_id: String,
    pub description: String,
    pub succeeded: bool,
    pub observed_at_unix_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerificationStatus {
    Verified,
    NotVerified,
    Inconclusive,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerificationResult {
    pub task_id: TaskId,
    pub step_id: String,
    pub status: VerificationStatus,
    pub evidence_summary: String,
    pub checked_at_unix_ms: u64,
}

/// Task-level evidence that every planned step reached its expected outcome.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskVerificationSummary {
    pub task_id: TaskId,
    pub plan_revision: u32,
    pub verified_step_ids: Vec<String>,
    pub all_steps_verified: bool,
    pub evidence_summary: String,
    pub checked_at_unix_ms: u64,
}

/// Physical-pixel geometry shared by platform adapters. Coordinates are never DPI-logical.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PhysicalRect {
    pub coordinate_space: CoordinateSpace,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CoordinateSpace {
    PhysicalPixels,
}

/// Stable, platform-neutral reference to an open window, file, or UI region.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ContextRef {
    Window {
        target_id: String,
    },
    File {
        uri: String,
        page: Option<u32>,
        line_start: Option<u32>,
        line_end: Option<u32>,
    },
    UiRegion {
        target_id: String,
        region_id: String,
        bounds: PhysicalRect,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContextRelation {
    References,
    DerivedFrom,
    SynchronizedWith,
    Explains,
    MapsTo,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContextLink {
    pub protocol_version: String,
    pub link_id: String,
    pub source: ContextRef,
    pub destination: ContextRef,
    pub relation: ContextRelation,
    pub label: Option<String>,
    pub created_at_unix_ms: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DockMode {
    Voice,
    Interact,
    Conversation,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DockState {
    pub visible: bool,
    pub collapsed: bool,
    pub active_mode: Option<DockMode>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FocusEmphasis {
    Subtle,
    Active,
    Uncertain,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FocusRing {
    pub target_id: String,
    pub bounds: PhysicalRect,
    pub emphasis: FocusEmphasis,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GhostWipe {
    pub target_id: String,
    pub before_ref: String,
    pub after_ref: String,
    /// Divider position from 0.0 (before) to 1.0 (after).
    pub position: f32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PillTone {
    Neutral,
    Info,
    Success,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurfacePill {
    pub text: String,
    pub tone: PillTone,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CanvasElementKind {
    Text,
    Image,
    Plot,
    Diagram,
    Slider,
    Button,
    Connector,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CanvasElement {
    pub element_id: String,
    pub kind: CanvasElementKind,
    pub bounds: PhysicalRect,
    pub label: Option<String>,
    pub data_ref: Option<String>,
    pub interactive: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CanvasSpec {
    pub canvas_id: String,
    pub bounds: PhysicalRect,
    pub elements: Vec<CanvasElement>,
}

/// Declarative surface instruction; it contains no native window or OS handle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "payload", rename_all = "snake_case")]
pub enum SurfaceCommand {
    DockState(DockState),
    FocusRing(FocusRing),
    GhostWipe(GhostWipe),
    StatusPill(SurfacePill),
    PlanPill(SurfacePill),
    OutcomePill(SurfacePill),
    Canvas(CanvasSpec),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SurfaceCommandEnvelope {
    pub protocol_version: String,
    pub command_id: String,
    #[serde(flatten)]
    pub command: SurfaceCommand,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "payload", rename_all = "snake_case")]
pub enum VoiceEvent {
    VadStarted {
        session_id: Option<String>,
    },
    VadStopped {
        session_id: Option<String>,
    },
    Transcript {
        text: String,
        final_result: bool,
        locale: Option<String>,
    },
    SpokenIntent {
        intent_id: String,
        utterance: String,
        confidence: Option<f32>,
    },
    TtsStarted {
        session_id: Option<String>,
        audio_ref: Option<String>,
    },
    TtsStopped {
        session_id: Option<String>,
    },
    TtsInterrupted {
        session_id: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VoiceEventEnvelope {
    pub protocol_version: String,
    pub event_id: String,
    pub occurred_at_unix_ms: u64,
    #[serde(flatten)]
    pub event: VoiceEvent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckpointScope {
    Item,
    Global,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckpointState {
    Captured,
    Revertible,
    Reverting,
    Reverted,
    Expired,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckpointUndo {
    pub protocol_version: String,
    pub checkpoint_id: String,
    pub task_id: Option<String>,
    pub scope: CheckpointScope,
    pub item_id: Option<String>,
    pub state: CheckpointState,
    pub parent_checkpoint_id: Option<String>,
    pub revert_token: Option<String>,
    pub created_at_unix_ms: u64,
    pub expires_at_unix_ms: Option<u64>,
    pub summary: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillProvenanceKind {
    Documentation,
    WatchedDemo,
    UserFeedback,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillProvenance {
    pub kind: SkillProvenanceKind,
    pub source_ref: String,
    pub captured_at_unix_ms: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LearnedSkillStep {
    pub step_id: String,
    pub instruction: String,
    pub target_hint: Option<String>,
    pub expected_outcome: Option<String>,
    pub requires_confirmation: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LearnedSkill {
    pub protocol_version: String,
    pub skill_id: String,
    pub name: String,
    pub description: Option<String>,
    pub revision: u32,
    pub provenance: Vec<SkillProvenance>,
    pub steps: Vec<LearnedSkillStep>,
    pub feedback_summary: Option<String>,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ContractError {
    #[error("task identifier cannot be empty")]
    EmptyTaskId,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn task_id_rejects_blank_values() {
        assert_eq!(TaskId::new("  "), Err(ContractError::EmptyTaskId));
        assert!(serde_json::from_str::<TaskId>(r#""  ""#).is_err());
    }

    #[test]
    fn task_request_round_trips_as_json() {
        let request = TaskRequest {
            protocol_version: "v1".into(),
            task_id: TaskId::new("task-01").unwrap(),
            goal: "Summarize the selected document".into(),
            context: TaskContext::default(),
            created_at_unix_ms: 1,
        };
        let json = serde_json::to_string(&request).unwrap();
        let decoded: TaskRequest = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, request);
    }
}
