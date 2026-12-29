//! End-to-end task orchestration across the five Neon components.
//!
//! This module defines the coordinator ports. Model-backed planning and
//! concrete desktop adapters can be supplied independently.

use crate::{ApprovalError, CompletionError, TaskLifecycle, TransitionError};
use neon_executor::{
    ExecutorError, interaction::InteractionAdapter, perception::PerceptionAdapter,
    verification::VerificationAdapter,
};
use neon_proto::v1::{
    ActionCommand, ActionOutcome, ApprovalDecision, ApprovalResponse, MAX_ACCESSIBILITY_DEPTH,
    MAX_ACCESSIBILITY_ELEMENTS, MAX_ACCESSIBILITY_LABEL_CHARS, MAX_TASK_GOAL_CHARS,
    PerceptionPolicy, PerceptionSnapshot, TaskPlan, TaskRequest, TaskStatus,
    TaskVerificationSummary,
};
use neon_surface::{ApprovalPresenter, SurfaceError};
use std::collections::{HashMap, HashSet};
use thiserror::Error;

/// Replaceable planning boundary implemented by an AI capability or service.
pub trait PlanningProvider {
    fn create_plan(
        &mut self,
        request: &TaskRequest,
        observed_context: &PerceptionSnapshot,
    ) -> Result<TaskPlan, PlanningError>;
}

/// Failure returned by an AI planning implementation.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{message}")]
pub struct PlanningError {
    pub message: String,
}

impl PlanningError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

/// Outcome of one complete harness workflow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkflowResult {
    pub lifecycle: TaskLifecycle,
    pub plan: TaskPlan,
    pub approval: ApprovalResponse,
    pub action_outcomes: Vec<ActionOutcome>,
    pub verification: Option<TaskVerificationSummary>,
}

impl WorkflowResult {
    pub const fn status(&self) -> TaskStatus {
        self.lifecycle.status()
    }
}

/// Coordinates perception, AI planning, surface approval, execution and verification.
pub fn run_workflow<P, C, S>(
    request: &TaskRequest,
    planner: &mut P,
    computer: &mut C,
    surface: &mut S,
) -> Result<WorkflowResult, WorkflowError>
where
    P: PlanningProvider,
    C: PerceptionAdapter + InteractionAdapter + VerificationAdapter,
    S: ApprovalPresenter,
{
    run_workflow_with_policy(
        request,
        PerceptionPolicy::default(),
        planner,
        computer,
        surface,
    )
}

/// Runs a workflow with an explicit, caller-selected perception policy.
///
/// Content collection remains disabled by default. Callers must opt in and
/// provide a finite excerpt bound when the task requires reading app content.
pub fn run_workflow_with_policy<P, C, S>(
    request: &TaskRequest,
    perception_policy: PerceptionPolicy,
    planner: &mut P,
    computer: &mut C,
    surface: &mut S,
) -> Result<WorkflowResult, WorkflowError>
where
    P: PlanningProvider,
    C: PerceptionAdapter + InteractionAdapter + VerificationAdapter,
    S: ApprovalPresenter,
{
    run_workflow_with_yield_state(
        request,
        perception_policy,
        planner,
        computer,
        surface,
        None,
    )
}

/// Runs a workflow with an optional user-input yield state.
///
/// Pair this with `YieldState::channel` and a platform
/// `UserInputObserver`. The receiver is owned by the harness runtime; the
/// atomic state is checked before and after each action so no subsequent
/// autonomous action is scheduled after user input is observed.
pub fn run_workflow_with_yield_state<P, C, S>(
    request: &TaskRequest,
    perception_policy: PerceptionPolicy,
    planner: &mut P,
    computer: &mut C,
    surface: &mut S,
    yield_state: Option<&neon_executor::yield_guard::YieldState>,
) -> Result<WorkflowResult, WorkflowError>
where
    P: PlanningProvider,
    C: PerceptionAdapter + InteractionAdapter + VerificationAdapter,
    S: ApprovalPresenter,
{
    validate_request(request)?;

    let mut lifecycle = TaskLifecycle::new(request.task_id.clone());
    let observed_context = computer.observe(&request.context, perception_policy)?;
    validate_snapshot(request, &observed_context, perception_policy)?;
    let plan = planner.create_plan(request, &observed_context)?;
    validate_plan(request, &plan)?;

    lifecycle.mark_ready()?;
    lifecycle.request_approval()?;

    let approval = surface.request_approval(&plan)?;
    lifecycle.apply_approval(&plan, &approval)?;

    if approval.decision == ApprovalDecision::Rejected {
        return Ok(WorkflowResult {
            lifecycle,
            plan,
            approval,
            action_outcomes: Vec::new(),
            verification: None,
        });
    }

    let mut action_outcomes = Vec::with_capacity(plan.steps.len());
    for step in &plan.steps {
        if yield_state.is_some_and(neon_executor::yield_guard::YieldState::is_paused) {
            lifecycle.fail()?;
            return Err(WorkflowError::YieldedToUser);
        }
        let outcome = match computer.execute(&request.task_id, step) {
            Ok(outcome) => outcome,
            Err(error) => {
                lifecycle.fail()?;
                return Err(WorkflowError::Executor(error));
            }
        };

        if outcome.task_id != request.task_id || outcome.step_id != step.step_id {
            lifecycle.fail()?;
            return Err(WorkflowError::InvalidActionOutcome);
        }
        if !outcome.succeeded {
            lifecycle.fail()?;
            return Err(WorkflowError::ActionFailed(step.step_id.clone()));
        }
        action_outcomes.push(outcome);
        if yield_state.is_some_and(neon_executor::yield_guard::YieldState::is_paused) {
            lifecycle.fail()?;
            return Err(WorkflowError::YieldedToUser);
        }
    }

    let verification = match computer.verify(&request.task_id, &plan, &action_outcomes) {
        Ok(result) => result,
        Err(error) => {
            lifecycle.fail()?;
            return Err(WorkflowError::Executor(error));
        }
    };

    lifecycle.complete(&plan, &verification)?;

    Ok(WorkflowResult {
        lifecycle,
        plan,
        approval,
        action_outcomes,
        verification: Some(verification),
    })
}

fn validate_request(request: &TaskRequest) -> Result<(), WorkflowError> {
    if request.protocol_version != "v1" {
        return Err(WorkflowError::UnsupportedProtocol(
            request.protocol_version.clone(),
        ));
    }
    if request.goal.trim().is_empty() {
        return Err(WorkflowError::EmptyGoal);
    }
    if request.goal.chars().count() > MAX_TASK_GOAL_CHARS {
        return Err(WorkflowError::GoalTooLong);
    }
    if request.context.selected_targets.is_empty() {
        return Err(WorkflowError::NoSelectedTarget);
    }
    if request
        .context
        .selected_targets
        .iter()
        .any(|target| target.target_id.trim().is_empty())
    {
        return Err(WorkflowError::InvalidSelectedTarget);
    }
    Ok(())
}

fn validate_snapshot(
    request: &TaskRequest,
    snapshot: &PerceptionSnapshot,
    policy: PerceptionPolicy,
) -> Result<(), WorkflowError> {
    if snapshot.targets.is_empty() {
        return Err(WorkflowError::NoObservedTarget);
    }
    if snapshot.targets.len() > policy.max_targets {
        return Err(WorkflowError::PerceptionLimitExceeded);
    }

    let selected_ids: HashSet<&str> = request
        .context
        .selected_targets
        .iter()
        .map(|target| target.target_id.as_str())
        .collect();
    let mut observed_ids = HashSet::with_capacity(snapshot.targets.len());
    let mut total_text_bytes = 0_usize;

    for target in &snapshot.targets {
        if !selected_ids.contains(target.target_id.as_str())
            || !observed_ids.insert(target.target_id.as_str())
        {
            return Err(WorkflowError::UnexpectedObservedTarget);
        }
        if let Some(excerpt) = &target.content_excerpt {
            if !policy.include_content || excerpt.len() > policy.max_excerpt_bytes {
                return Err(WorkflowError::PerceptionLimitExceeded);
            }
            total_text_bytes = total_text_bytes.saturating_add(excerpt.len());
        }
    }

    if (!policy.include_accessibility && !snapshot.accessibility_elements.is_empty())
        || snapshot.accessibility_elements.len() > MAX_ACCESSIBILITY_ELEMENTS
    {
        return Err(WorkflowError::PerceptionLimitExceeded);
    }

    let mut element_ids = HashSet::with_capacity(snapshot.accessibility_elements.len());
    let mut element_depths = HashMap::with_capacity(snapshot.accessibility_elements.len());
    for element in &snapshot.accessibility_elements {
        if !selected_ids.contains(element.target_id.as_str())
            || element.element_id.trim().is_empty()
            || element.role.trim().is_empty()
            || element.role.chars().count() > 64
            || element.depth == 0
            || element.depth > MAX_ACCESSIBILITY_DEPTH
            || !element_ids.insert((element.target_id.as_str(), element.element_id.as_str()))
        {
            return Err(WorkflowError::UnexpectedObservedTarget);
        }
        if element.is_password && element.label.is_some() {
            return Err(WorkflowError::PerceptionLimitExceeded);
        }
        if let Some(label) = &element.label {
            if label.chars().count() > MAX_ACCESSIBILITY_LABEL_CHARS {
                return Err(WorkflowError::PerceptionLimitExceeded);
            }
            total_text_bytes = total_text_bytes.saturating_add(label.len());
        }
        element_depths.insert(
            (element.target_id.as_str(), element.element_id.as_str()),
            element.depth,
        );
    }
    if total_text_bytes > policy.max_excerpt_bytes {
        return Err(WorkflowError::PerceptionLimitExceeded);
    }
    for element in &snapshot.accessibility_elements {
        match &element.parent_element_id {
            Some(parent_id) => {
                let parent_depth =
                    element_depths.get(&(element.target_id.as_str(), parent_id.as_str()));
                if parent_depth.is_none_or(|depth| depth + 1 != element.depth) {
                    return Err(WorkflowError::UnexpectedObservedTarget);
                }
            }
            None if element.depth != 1 => {
                return Err(WorkflowError::UnexpectedObservedTarget);
            }
            _ => {}
        }
    }
    Ok(())
}

fn validate_plan(request: &TaskRequest, plan: &TaskPlan) -> Result<(), WorkflowError> {
    if plan.protocol_version != "v1" {
        return Err(WorkflowError::UnsupportedProtocol(
            plan.protocol_version.clone(),
        ));
    }
    if plan.task_id != request.task_id {
        return Err(WorkflowError::PlanTaskMismatch);
    }
    if plan.revision == 0 || plan.summary.trim().is_empty() || plan.steps.is_empty() {
        return Err(WorkflowError::InvalidPlan);
    }

    let mut ids = HashSet::with_capacity(plan.steps.len());
    for step in &plan.steps {
        if let Some(
            ActionCommand::FocusWindow { target_id } | ActionCommand::MinimizeWindow { target_id },
        ) = &step.command
        {
            let is_selected = request
                .context
                .selected_targets
                .iter()
                .any(|target| target.target_id == *target_id);
            if !is_selected {
                return Err(WorkflowError::UnselectedActionTarget);
            }
        }
        if !step.requires_approval {
            return Err(WorkflowError::ApprovalRequired);
        }
        if step.step_id.trim().is_empty()
            || step.description.trim().is_empty()
            || step.expected_outcome.trim().is_empty()
            || !ids.insert(step.step_id.as_str())
        {
            return Err(WorkflowError::InvalidPlan);
        }
    }
    Ok(())
}

#[derive(Debug, Error)]
pub enum WorkflowError {
    #[error("unsupported protocol version: {0}")]
    UnsupportedProtocol(String),
    #[error("task goal cannot be empty")]
    EmptyGoal,
    #[error("task goal exceeds the protocol limit")]
    GoalTooLong,
    #[error("a user-selected target is required")]
    NoSelectedTarget,
    #[error("selected target identifier cannot be empty")]
    InvalidSelectedTarget,
    #[error("perception did not return an observation for a selected target")]
    NoObservedTarget,
    #[error("perception returned an unselected or duplicate target")]
    UnexpectedObservedTarget,
    #[error("perception output exceeded the requested collection policy")]
    PerceptionLimitExceeded,
    #[error("AI plan belongs to a different task")]
    PlanTaskMismatch,
    #[error("AI returned an invalid or empty plan")]
    InvalidPlan,
    #[error("planned action targets a window the user did not select")]
    UnselectedActionTarget,
    #[error("every planned action must require explicit user approval")]
    ApprovalRequired,
    #[error("executor returned an outcome for an unexpected task or step")]
    InvalidActionOutcome,
    #[error("action step failed: {0}")]
    ActionFailed(String),
    #[error("autonomous execution yielded to user input")]
    YieldedToUser,
    #[error(transparent)]
    Planning(#[from] PlanningError),
    #[error(transparent)]
    Executor(#[from] ExecutorError),
    #[error(transparent)]
    Surface(#[from] SurfaceError),
    #[error(transparent)]
    Approval(#[from] ApprovalError),
    #[error(transparent)]
    Completion(#[from] CompletionError),
    #[error(transparent)]
    Transition(#[from] TransitionError),
}

#[cfg(test)]
mod perception_validation_tests {
    use super::*;
    use neon_proto::v1::{
        ContextTarget, ObservedElement, ObservedTarget, PerceptionSnapshot, TaskContext, TaskId,
    };

    fn request() -> TaskRequest {
        TaskRequest {
            protocol_version: "v1".into(),
            task_id: TaskId::new("perception-test").unwrap(),
            goal: "Inspect selected editor".into(),
            context: TaskContext {
                selected_targets: vec![ContextTarget {
                    target_id: "selected-window".into(),
                    application: Some("Editor".into()),
                    description: "Draft".into(),
                }],
                constraints: Vec::new(),
            },
            created_at_unix_ms: 1,
        }
    }

    fn observed(target_id: &str, content_excerpt: Option<&str>) -> PerceptionSnapshot {
        PerceptionSnapshot {
            targets: vec![ObservedTarget {
                target_id: target_id.into(),
                application: Some("Editor".into()),
                title: Some("Draft".into()),
                content_excerpt: content_excerpt.map(str::to_owned),
                observed_at_unix_ms: 2,
            }],
            accessibility_elements: Vec::new(),
            warnings: Vec::new(),
        }
    }

    #[test]
    fn rejects_plans_that_allow_actions_without_approval() {
        let mut plan = TaskPlan {
            protocol_version: "v1".into(),
            task_id: request().task_id,
            revision: 1,
            summary: "Focus selected window".into(),
            steps: vec![neon_proto::v1::ActionStep {
                step_id: "step-1".into(),
                description: "Focus the selected window".into(),
                expected_outcome: "Window is foreground".into(),
                risk: neon_proto::v1::RiskLevel::Low,
                requires_approval: false,
                command: Some(ActionCommand::FocusWindow {
                    target_id: "selected-window".into(),
                }),
            }],
        };

        assert!(matches!(
            validate_plan(&request(), &plan),
            Err(WorkflowError::ApprovalRequired)
        ));

        plan.steps[0].requires_approval = true;
        assert!(validate_plan(&request(), &plan).is_ok());
    }

    #[test]
    fn accepts_minimize_command_only_for_a_selected_target() {
        let mut plan = TaskPlan {
            protocol_version: "v1".into(),
            task_id: request().task_id,
            revision: 1,
            summary: "Minimize selected window".into(),
            steps: vec![neon_proto::v1::ActionStep {
                step_id: "step-1".into(),
                description: "Minimize the selected window".into(),
                expected_outcome: "The window is minimized".into(),
                risk: neon_proto::v1::RiskLevel::Low,
                requires_approval: true,
                command: Some(ActionCommand::MinimizeWindow {
                    target_id: "selected-window".into(),
                }),
            }],
        };
        assert!(validate_plan(&request(), &plan).is_ok());

        plan.steps[0].command = Some(ActionCommand::MinimizeWindow {
            target_id: "unselected-window".into(),
        });
        assert!(matches!(
            validate_plan(&request(), &plan),
            Err(WorkflowError::UnselectedActionTarget)
        ));
    }

    #[test]
    fn rejects_task_goals_over_the_protocol_limit() {
        let mut task = request();
        task.goal = "x".repeat(MAX_TASK_GOAL_CHARS + 1);

        assert!(matches!(
            validate_request(&task),
            Err(WorkflowError::GoalTooLong)
        ));
    }

    #[test]
    fn accepts_an_observation_for_a_selected_target() {
        assert!(
            validate_snapshot(
                &request(),
                &observed("selected-window", None),
                PerceptionPolicy::default(),
            )
            .is_ok()
        );
    }

    #[test]
    fn rejects_observations_for_unselected_targets() {
        assert!(matches!(
            validate_snapshot(
                &request(),
                &observed("other-window", None),
                PerceptionPolicy::default(),
            ),
            Err(WorkflowError::UnexpectedObservedTarget)
        ));
    }

    #[test]
    fn rejects_content_when_content_collection_is_disabled() {
        assert!(matches!(
            validate_snapshot(
                &request(),
                &observed("selected-window", Some("private text")),
                PerceptionPolicy::default(),
            ),
            Err(WorkflowError::PerceptionLimitExceeded)
        ));
    }

    #[test]
    fn allows_bounded_content_only_when_explicitly_enabled() {
        let policy = PerceptionPolicy {
            max_targets: 1,
            max_excerpt_bytes: 32,
            include_content: true,
            include_accessibility: false,
        };
        assert!(
            validate_snapshot(
                &request(),
                &observed("selected-window", Some("selected document excerpt")),
                policy,
            )
            .is_ok()
        );
    }

    #[test]
    fn rejects_content_exceeding_the_requested_bound() {
        let policy = PerceptionPolicy {
            max_targets: 1,
            max_excerpt_bytes: 4,
            include_content: true,
            include_accessibility: false,
        };
        assert!(matches!(
            validate_snapshot(
                &request(),
                &observed("selected-window", Some("this is too long")),
                policy,
            ),
            Err(WorkflowError::PerceptionLimitExceeded)
        ));
    }

    fn sample_accessibility_snapshot() -> PerceptionSnapshot {
        let mut snapshot = observed("selected-window", None);
        snapshot.accessibility_elements.push(ObservedElement {
            target_id: "selected-window".into(),
            element_id: "uia-1".into(),
            parent_element_id: None,
            role: "button".into(),
            label: Some("Save".into()),
            is_password: false,
            depth: 1,
            is_enabled: Some(true),
            is_offscreen: Some(false),
        });
        snapshot
    }

    #[test]
    fn accessibility_is_rejected_without_explicit_opt_in() {
        assert!(matches!(
            validate_snapshot(
                &request(),
                &sample_accessibility_snapshot(),
                PerceptionPolicy::default(),
            ),
            Err(WorkflowError::PerceptionLimitExceeded)
        ));
    }

    #[test]
    fn accepts_bounded_accessibility_for_the_selected_target_when_enabled() {
        let policy = PerceptionPolicy {
            max_targets: 1,
            max_excerpt_bytes: 16,
            include_content: false,
            include_accessibility: true,
        };
        assert!(validate_snapshot(&request(), &sample_accessibility_snapshot(), policy,).is_ok());
    }

    #[test]
    fn rejects_labels_on_password_controls() {
        let policy = PerceptionPolicy {
            include_accessibility: true,
            ..PerceptionPolicy::default()
        };
        let mut snapshot = sample_accessibility_snapshot();
        snapshot.accessibility_elements[0].is_password = true;
        assert!(matches!(
            validate_snapshot(&request(), &snapshot, policy),
            Err(WorkflowError::PerceptionLimitExceeded)
        ));
    }

    #[test]
    fn rejects_accessibility_elements_for_unselected_windows() {
        let policy = PerceptionPolicy {
            include_accessibility: true,
            ..PerceptionPolicy::default()
        };
        let mut snapshot = sample_accessibility_snapshot();
        snapshot.accessibility_elements[0].target_id = "other-window".into();
        assert!(matches!(
            validate_snapshot(&request(), &snapshot, policy),
            Err(WorkflowError::UnexpectedObservedTarget)
        ));
    }

    #[test]
    fn rejects_empty_perception_results() {
        assert!(matches!(
            validate_snapshot(
                &request(),
                &PerceptionSnapshot::default(),
                PerceptionPolicy::default(),
            ),
            Err(WorkflowError::NoObservedTarget)
        ));
    }
}
