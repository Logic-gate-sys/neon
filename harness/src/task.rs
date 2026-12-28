//! Task lifecycle state machine owned by the central harness.

use neon_proto::v1::{
    ApprovalDecision, ApprovalResponse, TaskId, TaskPlan, TaskStatus, TaskVerificationSummary,
};
use std::collections::HashSet;
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskLifecycle {
    task_id: TaskId,
    status: TaskStatus,
}

impl TaskLifecycle {
    pub fn new(task_id: TaskId) -> Self {
        Self {
            task_id,
            status: TaskStatus::Draft,
        }
    }

    pub const fn status(&self) -> TaskStatus {
        self.status
    }

    pub fn mark_ready(&mut self) -> Result<(), TransitionError> {
        self.transition(TaskStatus::Ready)
    }

    pub fn request_approval(&mut self) -> Result<(), TransitionError> {
        self.transition(TaskStatus::AwaitingApproval)
    }

    /// Starts execution only when approval matches this task and exact plan revision.
    pub fn apply_approval(
        &mut self,
        plan: &TaskPlan,
        response: &ApprovalResponse,
    ) -> Result<(), ApprovalError> {
        if self.status != TaskStatus::AwaitingApproval {
            return Err(ApprovalError::NotAwaitingApproval);
        }
        if plan.task_id != self.task_id || response.task_id != self.task_id {
            return Err(ApprovalError::TaskMismatch);
        }
        if response.plan_revision != plan.revision {
            return Err(ApprovalError::PlanRevisionMismatch {
                expected: plan.revision,
                received: response.plan_revision,
            });
        }

        match response.decision {
            ApprovalDecision::Approved => self
                .transition(TaskStatus::Running)
                .map_err(ApprovalError::InvalidTransition),
            ApprovalDecision::Rejected => self
                .transition(TaskStatus::Ready)
                .map_err(ApprovalError::InvalidTransition),
        }
    }

    pub fn pause(&mut self) -> Result<(), TransitionError> {
        self.transition(TaskStatus::Paused)
    }

    pub fn resume(&mut self) -> Result<(), TransitionError> {
        self.transition(TaskStatus::Running)
    }

    /// Completes only when verification covers every step in the approved plan.
    pub fn complete(
        &mut self,
        plan: &TaskPlan,
        verification: &TaskVerificationSummary,
    ) -> Result<(), CompletionError> {
        if self.status != TaskStatus::Running {
            return Err(CompletionError::InvalidTransition(TransitionError {
                from: self.status,
                to: TaskStatus::Completed,
            }));
        }
        if plan.task_id != self.task_id || verification.task_id != self.task_id {
            return Err(CompletionError::TaskMismatch);
        }
        if verification.plan_revision != plan.revision {
            return Err(CompletionError::PlanRevisionMismatch {
                expected: plan.revision,
                received: verification.plan_revision,
            });
        }

        let expected: HashSet<&str> = plan
            .steps
            .iter()
            .map(|step| step.step_id.as_str())
            .collect();
        let verified: HashSet<&str> = verification
            .verified_step_ids
            .iter()
            .map(String::as_str)
            .collect();
        let every_step_verified = verification.all_steps_verified
            && !plan.steps.is_empty()
            && expected.len() == plan.steps.len()
            && verified.len() == verification.verified_step_ids.len()
            && expected == verified;

        if !every_step_verified {
            return Err(CompletionError::IncompleteVerification);
        }

        self.transition(TaskStatus::Completed)
            .map_err(CompletionError::InvalidTransition)
    }

    pub fn fail(&mut self) -> Result<(), TransitionError> {
        self.transition(TaskStatus::Failed)
    }

    pub fn retry(&mut self) -> Result<(), TransitionError> {
        self.transition(TaskStatus::Ready)
    }

    pub fn cancel(&mut self) -> Result<(), TransitionError> {
        self.transition(TaskStatus::Cancelled)
    }

    pub fn hand_back(&mut self) -> Result<(), TransitionError> {
        self.transition(TaskStatus::HandedBack)
    }

    fn transition(&mut self, next: TaskStatus) -> Result<(), TransitionError> {
        use TaskStatus as S;

        let allowed = matches!(
            (self.status, next),
            (S::Draft, S::Ready | S::Cancelled)
                | (S::Ready, S::AwaitingApproval | S::Cancelled)
                | (S::AwaitingApproval, S::Running | S::Ready | S::Cancelled)
                | (
                    S::Running,
                    S::Paused | S::Completed | S::Failed | S::Cancelled | S::HandedBack
                )
                | (S::Paused, S::Running | S::Cancelled | S::HandedBack)
                | (S::Failed, S::Ready | S::Cancelled | S::HandedBack)
        );

        if !allowed {
            return Err(TransitionError {
                from: self.status,
                to: next,
            });
        }

        tracing::debug!(
            task_id = %self.task_id.as_str(),
            from = ?self.status,
            to = ?next,
            "task lifecycle transition"
        );
        self.status = next;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("invalid task transition: {from:?} -> {to:?}")]
pub struct TransitionError {
    pub from: TaskStatus,
    pub to: TaskStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ApprovalError {
    #[error("task is not waiting for approval")]
    NotAwaitingApproval,
    #[error("approval or plan belongs to a different task")]
    TaskMismatch,
    #[error("approval is for plan revision {received}, expected {expected}")]
    PlanRevisionMismatch { expected: u32, received: u32 },
    #[error(transparent)]
    InvalidTransition(#[from] TransitionError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum CompletionError {
    #[error("verification belongs to a different task")]
    TaskMismatch,
    #[error("verification is for plan revision {received}, expected {expected}")]
    PlanRevisionMismatch { expected: u32, received: u32 },
    #[error("not every planned step has been verified")]
    IncompleteVerification,
    #[error(transparent)]
    InvalidTransition(#[from] TransitionError),
}

#[cfg(test)]
mod tests {
    use super::*;
    use neon_proto::v1::{ActionStep, RiskLevel};

    fn fixture() -> (TaskLifecycle, TaskPlan) {
        let task_id = TaskId::new("task-01").unwrap();
        let plan = TaskPlan {
            protocol_version: "v1".into(),
            task_id: task_id.clone(),
            revision: 2,
            summary: "Complete a bounded task".into(),
            steps: vec![ActionStep {
                step_id: "step-01".into(),
                description: "Perform the proposed action".into(),
                expected_outcome: "The selected item is updated".into(),
                risk: RiskLevel::Low,
                requires_approval: true,
                command: None,
            }],
        };

        (TaskLifecycle::new(task_id), plan)
    }

    fn approval(task_id: TaskId, revision: u32, decision: ApprovalDecision) -> ApprovalResponse {
        ApprovalResponse {
            task_id,
            plan_revision: revision,
            decision,
            decided_at_unix_ms: 10,
        }
    }

    fn approve_task(task: &mut TaskLifecycle, plan: &TaskPlan) {
        task.mark_ready().unwrap();
        task.request_approval().unwrap();
        let response = approval(
            plan.task_id.clone(),
            plan.revision,
            ApprovalDecision::Approved,
        );
        task.apply_approval(plan, &response).unwrap();
    }

    #[test]
    fn execution_requires_matching_explicit_approval() {
        let (mut task, plan) = fixture();
        approve_task(&mut task, &plan);
        assert_eq!(task.status(), TaskStatus::Running);
    }

    #[test]
    fn approval_for_another_task_is_rejected() {
        let (mut task, plan) = fixture();
        task.mark_ready().unwrap();
        task.request_approval().unwrap();

        let other_id = TaskId::new("task-02").unwrap();
        let response = approval(other_id, 2, ApprovalDecision::Approved);

        assert_eq!(
            task.apply_approval(&plan, &response),
            Err(ApprovalError::TaskMismatch)
        );
        assert_eq!(task.status(), TaskStatus::AwaitingApproval);
    }

    #[test]
    fn stale_plan_approval_is_rejected() {
        let (mut task, plan) = fixture();
        task.mark_ready().unwrap();
        task.request_approval().unwrap();

        let response = approval(plan.task_id.clone(), 1, ApprovalDecision::Approved);

        assert_eq!(
            task.apply_approval(&plan, &response),
            Err(ApprovalError::PlanRevisionMismatch {
                expected: 2,
                received: 1,
            })
        );
    }

    #[test]
    fn rejected_plan_returns_to_ready_state() {
        let (mut task, plan) = fixture();
        task.mark_ready().unwrap();
        task.request_approval().unwrap();

        let response = approval(plan.task_id.clone(), 2, ApprovalDecision::Rejected);
        task.apply_approval(&plan, &response).unwrap();

        assert_eq!(task.status(), TaskStatus::Ready);
    }

    #[test]
    fn task_can_be_paused_and_resumed() {
        let (mut task, plan) = fixture();
        approve_task(&mut task, &plan);

        task.pause().unwrap();
        task.resume().unwrap();

        assert_eq!(task.status(), TaskStatus::Running);
    }

    #[test]
    fn completed_task_is_terminal() {
        let (mut task, plan) = fixture();
        approve_task(&mut task, &plan);
        let verification = TaskVerificationSummary {
            task_id: plan.task_id.clone(),
            plan_revision: plan.revision,
            verified_step_ids: vec!["step-01".into()],
            all_steps_verified: true,
            evidence_summary: "The expected outcome was observed".into(),
            checked_at_unix_ms: 20,
        };
        task.complete(&plan, &verification).unwrap();

        assert!(task.resume().is_err());
    }

    #[test]
    fn incomplete_verification_cannot_complete_task() {
        let (mut task, plan) = fixture();
        approve_task(&mut task, &plan);
        let verification = TaskVerificationSummary {
            task_id: plan.task_id.clone(),
            plan_revision: plan.revision,
            verified_step_ids: vec![],
            all_steps_verified: false,
            evidence_summary: "The expected outcome is not yet verified".into(),
            checked_at_unix_ms: 20,
        };

        assert_eq!(
            task.complete(&plan, &verification),
            Err(CompletionError::IncompleteVerification)
        );
        assert_eq!(task.status(), TaskStatus::Running);
    }

    #[test]
    fn invalid_transition_does_not_mutate_state() {
        let (mut task, plan) = fixture();
        let verification = TaskVerificationSummary {
            task_id: plan.task_id.clone(),
            plan_revision: plan.revision,
            verified_step_ids: vec!["step-01".into()],
            all_steps_verified: true,
            evidence_summary: "The expected outcome was observed".into(),
            checked_at_unix_ms: 20,
        };

        assert!(matches!(
            task.complete(&plan, &verification),
            Err(CompletionError::InvalidTransition(_))
        ));
        assert_eq!(task.status(), TaskStatus::Draft);
    }
}
