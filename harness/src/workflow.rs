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
    ActionOutcome, ApprovalDecision, ApprovalResponse, ObservedContext, TaskContext, TaskPlan,
    TaskRequest, TaskStatus, TaskVerificationSummary,
};
use neon_surface::{ApprovalPresenter, SurfaceError};
use std::collections::HashSet;
use thiserror::Error;

/// Replaceable planning boundary implemented by an AI capability or service.
pub trait PlanningProvider {
    fn create_plan(
        &mut self,
        request: &TaskRequest,
        observed_context: &ObservedContext,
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
    validate_request(request)?;

    let mut lifecycle = TaskLifecycle::new(request.task_id.clone());
    let observed_context = computer.observe(&request.context)?;
    validate_observation(&request.context, &observed_context)?;
    let reasoning_context = observed_context.for_reasoning();
    let plan = planner.create_plan(request, &reasoning_context)?;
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
    if request.context.selected_targets.is_empty() {
        return Err(WorkflowError::NoSelectedTarget);
    }
    let selected_ids: HashSet<&str> = request
        .context
        .selected_targets
        .iter()
        .map(|target| target.target_id.as_str())
        .collect();
    if selected_ids.len() != request.context.selected_targets.len()
        || selected_ids.iter().any(|target_id| target_id.trim().is_empty())
    {
        return Err(WorkflowError::InvalidSelectedTarget);
    }
    Ok(())
}

fn validate_observation(
    selected: &TaskContext,
    observed: &ObservedContext,
) -> Result<(), WorkflowError> {
    let selected_ids: HashSet<&str> = selected
        .selected_targets
        .iter()
        .map(|target| target.target_id.as_str())
        .collect();
    let observed_ids: HashSet<&str> = observed
        .targets
        .iter()
        .map(|target| target.target_id.as_str())
        .collect();

    if observed.targets.len() != observed_ids.len()
        || observed_ids.len() != selected_ids.len()
        || observed_ids != selected_ids
    {
        return Err(WorkflowError::ObservationTargetMismatch);
    }

    for target in &observed.targets {
        let mut element_ids = HashSet::with_capacity(target.elements.len());
        if target.elements.iter().any(|element| {
            element.element_id.trim().is_empty()
                || element.role.trim().is_empty()
                || !element_ids.insert(element.element_id.as_str())
        }) {
            return Err(WorkflowError::InvalidObservation);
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
    #[error("a user-selected target is required")]
    NoSelectedTarget,
    #[error("selected target identifier cannot be empty")]
    InvalidSelectedTarget,
    #[error("perception returned missing, duplicate or unselected targets")]
    ObservationTargetMismatch,
    #[error("perception returned an invalid or duplicate element")]
    InvalidObservation,
    #[error("AI plan belongs to a different task")]
    PlanTaskMismatch,
    #[error("AI returned an invalid or empty plan")]
    InvalidPlan,
    #[error("executor returned an outcome for an unexpected task or step")]
    InvalidActionOutcome,
    #[error("action step failed: {0}")]
    ActionFailed(String),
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
