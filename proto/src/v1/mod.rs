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

/// Origin of an observation. Platform-specific implementations map native
/// accessibility and application APIs into these stable values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObservationSource {
    Accessibility,
    ApplicationApi,
    Visual,
}

/// Sensitivity classification applied before observed content is sent to AI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentSensitivity {
    Public,
    Personal,
    Sensitive,
    Unknown,
}

/// A normalized item observed inside a selected application target.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObservedElement {
    pub element_id: String,
    pub role: String,
    pub label: Option<String>,
    pub value: Option<String>,
    pub sensitivity: ContentSensitivity,
    pub actionable: bool,
}

/// Structured observation of one explicitly selected application target.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TargetObservation {
    pub target_id: String,
    pub application: Option<String>,
    pub window_title: Option<String>,
    pub window_title_sensitivity: ContentSensitivity,
    pub source: ObservationSource,
    pub observed_at_unix_ms: u64,
    pub elements: Vec<ObservedElement>,
}

/// Result of perceiving the user-selected targets for a task.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObservedContext {
    pub targets: Vec<TargetObservation>,
    pub constraints: Vec<String>,
    pub observed_at_unix_ms: u64,
}

impl ObservedContext {
    /// Return the subset safe to pass to a general reasoning provider.
    ///
    /// Only explicitly public element content is forwarded. Personal,
    /// sensitive and unclassified values are removed by default.
    pub fn for_reasoning(&self) -> Self {
        let mut context = self.clone();
        for target in &mut context.targets {
            if target.window_title_sensitivity != ContentSensitivity::Public {
                target.window_title = None;
            }
            for element in &mut target.elements {
                if element.sensitivity != ContentSensitivity::Public {
                    element.label = None;
                    element.value = None;
                }
            }
        }
        context
    }
}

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

/// One bounded action proposed by an intelligence capability.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionStep {
    pub step_id: String,
    pub description: String,
    pub expected_outcome: String,
    pub risk: RiskLevel,
    pub requires_approval: bool,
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
    fn reasoning_context_redacts_non_public_element_content() {
        let context = ObservedContext {
            targets: vec![TargetObservation {
                target_id: "target-01".into(),
                application: Some("Example Editor".into()),
                window_title: Some("Private file - notes".into()),
                window_title_sensitivity: ContentSensitivity::Sensitive,
                source: ObservationSource::Accessibility,
                observed_at_unix_ms: 10,
                elements: vec![
                    ObservedElement {
                        element_id: "public".into(),
                        role: "heading".into(),
                        label: Some("Document title".into()),
                        value: Some("Project notes".into()),
                        sensitivity: ContentSensitivity::Public,
                        actionable: false,
                    },
                    ObservedElement {
                        element_id: "private".into(),
                        role: "text_field".into(),
                        label: Some("Password".into()),
                        value: Some("not-for-model".into()),
                        sensitivity: ContentSensitivity::Sensitive,
                        actionable: true,
                    },
                    ObservedElement {
                        element_id: "unknown".into(),
                        role: "text".into(),
                        label: Some("Unclassified".into()),
                        value: Some("unknown data".into()),
                        sensitivity: ContentSensitivity::Unknown,
                        actionable: false,
                    },
                ],
            }],
            constraints: vec![],
            observed_at_unix_ms: 10,
        };

        let reasoning = context.for_reasoning();
        assert_eq!(reasoning.targets[0].window_title, None);
        assert_eq!(
            reasoning.targets[0].elements[0].value.as_deref(),
            Some("Project notes")
        );
        assert_eq!(reasoning.targets[0].elements[1].label, None);
        assert_eq!(reasoning.targets[0].elements[1].value, None);
        assert_eq!(reasoning.targets[0].elements[2].label, None);
        assert_eq!(reasoning.targets[0].elements[2].value, None);
        assert_eq!(
            context.targets[0].elements[1].value.as_deref(),
            Some("not-for-model")
        );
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
