use neon_executor::{
    ExecutorError, interaction::InteractionAdapter, perception::PerceptionAdapter,
    verification::VerificationAdapter,
};
use neon_harness::{PlanningError, PlanningProvider, run_workflow};
use neon_proto::v1::{
    ActionOutcome, ActionStep, ApprovalDecision, ApprovalResponse, ContextTarget, ObservedTarget,
    PerceptionPolicy, PerceptionSnapshot, RiskLevel, TaskContext, TaskId, TaskPlan, TaskRequest,
    TaskVerificationSummary,
};
use neon_surface::{ApprovalPresenter, SurfaceError};

struct DemoPlanner;

impl PlanningProvider for DemoPlanner {
    fn create_plan(
        &mut self,
        request: &TaskRequest,
        _observed_context: &PerceptionSnapshot,
    ) -> Result<TaskPlan, PlanningError> {
        Ok(TaskPlan {
            protocol_version: "v1".into(),
            task_id: request.task_id.clone(),
            revision: 1,
            summary: "Rename the selected document".into(),
            steps: vec![ActionStep {
                step_id: "rename-document".into(),
                description: "Rename the selected document to Notes".into(),
                expected_outcome: "The document title is Notes".into(),
                risk: RiskLevel::Low,
                requires_approval: true,
                command: None,
            }],
        })
    }
}

struct DemoComputer {
    executed: usize,
}

impl PerceptionAdapter for DemoComputer {
    fn observe(
        &mut self,
        selected: &TaskContext,
        _policy: PerceptionPolicy,
    ) -> Result<PerceptionSnapshot, ExecutorError> {
        Ok(PerceptionSnapshot {
            targets: selected
                .selected_targets
                .iter()
                .map(|target| ObservedTarget {
                    target_id: target.target_id.clone(),
                    application: target.application.clone(),
                    title: Some(target.description.clone()),
                    content_excerpt: None,
                    observed_at_unix_ms: 10,
                })
                .collect(),
            accessibility_elements: Vec::new(),
            warnings: Vec::new(),
        })
    }
}

impl InteractionAdapter for DemoComputer {
    fn execute(
        &mut self,
        task_id: &TaskId,
        step: &ActionStep,
    ) -> Result<ActionOutcome, ExecutorError> {
        self.executed += 1;
        Ok(ActionOutcome {
            task_id: task_id.clone(),
            step_id: step.step_id.clone(),
            description: "Simulated document title update".into(),
            succeeded: true,
            observed_at_unix_ms: 100,
        })
    }
}

impl VerificationAdapter for DemoComputer {
    fn verify(
        &mut self,
        task_id: &TaskId,
        plan: &TaskPlan,
        outcomes: &[ActionOutcome],
    ) -> Result<TaskVerificationSummary, ExecutorError> {
        let verified_step_ids = outcomes
            .iter()
            .filter(|outcome| outcome.succeeded)
            .map(|outcome| outcome.step_id.clone())
            .collect::<Vec<_>>();

        Ok(TaskVerificationSummary {
            task_id: task_id.clone(),
            plan_revision: plan.revision,
            all_steps_verified: verified_step_ids.len() == plan.steps.len(),
            verified_step_ids,
            evidence_summary: "The simulated document title matches the expected value".into(),
            checked_at_unix_ms: 200,
        })
    }
}

struct DemoSurface {
    decision: ApprovalDecision,
}

impl ApprovalPresenter for DemoSurface {
    fn request_approval(&mut self, plan: &TaskPlan) -> Result<ApprovalResponse, SurfaceError> {
        Ok(ApprovalResponse {
            task_id: plan.task_id.clone(),
            plan_revision: plan.revision,
            decision: self.decision,
            decided_at_unix_ms: 50,
        })
    }
}

fn request() -> TaskRequest {
    TaskRequest {
        protocol_version: "v1".into(),
        task_id: TaskId::new("vertical-slice-01").unwrap(),
        goal: "Rename the selected document to Notes".into(),
        context: TaskContext {
            selected_targets: vec![ContextTarget {
                target_id: "demo-document-1".into(),
                application: Some("Demo Editor".into()),
                description: "The document currently open in the demo editor".into(),
            }],
            constraints: vec!["Only rename the selected document".into()],
        },
        created_at_unix_ms: 1,
    }
}

#[test]
fn approved_task_runs_and_is_verified_end_to_end() {
    let mut planner = DemoPlanner;
    let mut computer = DemoComputer { executed: 0 };
    let mut surface = DemoSurface {
        decision: ApprovalDecision::Approved,
    };

    let result = run_workflow(&request(), &mut planner, &mut computer, &mut surface).unwrap();

    assert_eq!(result.status(), neon_proto::v1::TaskStatus::Completed);
    assert_eq!(result.action_outcomes.len(), 1);
    assert!(result.verification.unwrap().all_steps_verified);
    assert_eq!(computer.executed, 1);
}

#[test]
fn rejected_plan_never_reaches_the_executor() {
    let mut planner = DemoPlanner;
    let mut computer = DemoComputer { executed: 0 };
    let mut surface = DemoSurface {
        decision: ApprovalDecision::Rejected,
    };

    let result = run_workflow(&request(), &mut planner, &mut computer, &mut surface).unwrap();

    assert_eq!(result.status(), neon_proto::v1::TaskStatus::Ready);
    assert!(result.action_outcomes.is_empty());
    assert!(result.verification.is_none());
    assert_eq!(computer.executed, 0);
}
