//! Bounded, human-readable presentation of completed task outcomes.

use neon_proto::v1::{
    ActionOutcome, TaskPlan, TaskStatus, TaskVerificationSummary,
};

const MAX_RESULT_CHARS: usize = 3_000;
const MAX_TEXT_CHARS: usize = 320;

/// Formats the result of a workflow without treating an attempted action as proof
/// of success. Verification evidence is shown separately from execution outcomes.
pub fn format_task_result(
    status: TaskStatus,
    plan: &TaskPlan,
    outcomes: &[ActionOutcome],
    verification: Option<&TaskVerificationSummary>,
) -> String {
    let mut output = String::from("NEON TASK RESULT\n");
    output.push_str(&format!("Task: {}\n", plan.task_id.as_str()));
    output.push_str(&format!("Status: {}\n\n", status_label(status)));
    output.push_str(&truncate(&plan.summary, MAX_TEXT_CHARS));
    output.push_str("\n\nACTIONS\n");

    for (index, step) in plan.steps.iter().take(8).enumerate() {
        let outcome = outcomes.iter().find(|item| item.step_id == step.step_id);
        let state = match outcome {
            Some(item) if item.succeeded => "Executed",
            Some(_) => "Failed",
            None => "Not executed",
        };
        output.push_str(&format!(
            "{}. {} — {}\n",
            index + 1,
            truncate(&step.description, MAX_TEXT_CHARS),
            state
        ));
    }

    output.push_str("\nVERIFICATION\n");
    match verification {
        Some(summary) if summary.all_steps_verified => {
            output.push_str("Verified: all planned steps\n");
            output.push_str(&truncate(&summary.evidence_summary, MAX_TEXT_CHARS));
        }
        Some(summary) => {
            output.push_str("Not fully verified\n");
            output.push_str(&truncate(&summary.evidence_summary, MAX_TEXT_CHARS));
        }
        None if status == TaskStatus::Cancelled => {
            output.push_str("No action was taken; the plan was not approved.");
        }
        None if status == TaskStatus::Failed => {
            output.push_str("The workflow failed before verification completed.");
        }
        None => output.push_str("No verification evidence is available."),
    }

    if output.chars().count() > MAX_RESULT_CHARS {
        output = output.chars().take(MAX_RESULT_CHARS - 1).collect();
        output.push('…');
    }
    output
}

fn status_label(status: TaskStatus) -> &'static str {
    match status {
        TaskStatus::Draft => "Draft",
        TaskStatus::Ready => "Ready",
        TaskStatus::AwaitingApproval => "Awaiting approval",
        TaskStatus::Running => "Running",
        TaskStatus::Paused => "Paused",
        TaskStatus::Completed => "Completed",
        TaskStatus::Failed => "Failed",
        TaskStatus::Cancelled => "Cancelled",
        TaskStatus::HandedBack => "Handed back",
    }
}

fn truncate(value: &str, max_chars: usize) -> String {
    let mut output = String::new();
    for character in value.chars().take(max_chars) {
        output.push(if character.is_control() { ' ' } else { character });
    }
    if value.chars().count() > max_chars {
        output.push('…');
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use neon_proto::v1::{
        ActionCommand, ActionStep, RiskLevel, TaskId, VerificationStatus,
    };

    fn plan() -> TaskPlan {
        TaskPlan {
            protocol_version: "v1".into(),
            task_id: TaskId::new("result-01").unwrap(),
            revision: 1,
            summary: "Focus the selected application".into(),
            steps: vec![ActionStep {
                step_id: "step-1".into(),
                description: "Bring the selected window forward".into(),
                expected_outcome: "The selected window is foreground".into(),
                risk: RiskLevel::Low,
                requires_approval: true,
                command: Some(ActionCommand::FocusWindow {
                    target_id: "window-1".into(),
                }),
            }],
        }
    }

    #[test]
    fn result_distinguishes_execution_from_verification() {
        let plan = plan();
        let outcome = ActionOutcome {
            task_id: plan.task_id.clone(),
            step_id: "step-1".into(),
            description: "Focus selected window".into(),
            succeeded: true,
            observed_at_unix_ms: 1,
        };
        let verification = TaskVerificationSummary {
            task_id: plan.task_id.clone(),
            plan_revision: 1,
            verified_step_ids: vec!["step-1".into()],
            all_steps_verified: true,
            evidence_summary: "Foreground window matches selected target.".into(),
            checked_at_unix_ms: 2,
        };

        let text = format_task_result(
            TaskStatus::Completed,
            &plan,
            &[outcome],
            Some(&verification),
        );

        assert!(text.contains("Status: Completed"));
        assert!(text.contains("Executed"));
        assert!(text.contains("Verified: all planned steps"));
        assert!(text.contains("Foreground window matches selected target."));
    }

    #[test]
    fn rejected_plan_is_not_reported_as_executed() {
        let plan = plan();
        let text = format_task_result(TaskStatus::Cancelled, &plan, &[], None);

        assert!(text.contains("Not executed"));
        assert!(text.contains("No action was taken"));
        assert!(!text.contains("Verified: all planned steps"));
    }

    #[test]
    fn result_text_is_bounded() {
        let mut plan = plan();
        plan.summary = "x".repeat(MAX_RESULT_CHARS * 2);
        let text = format_task_result(TaskStatus::Completed, &plan, &[], None);

        assert!(text.chars().count() <= MAX_RESULT_CHARS);
    }
}
