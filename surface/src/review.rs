//! Human-readable rendering of a proposed plan for approval surfaces.

use neon_proto::v1::{RiskLevel, TaskPlan};

const MAX_SUMMARY_CHARS: usize = 640;
const MAX_STEP_CHARS: usize = 320;

/// Formats a bounded plan preview shared by native approval surfaces.
pub fn format_plan_review(plan: &TaskPlan) -> String {
    let mut output = format!(
        "NEON PLAN REVIEW\nTask: {}\n\n{}\n",
        plan.task_id.as_str(),
        truncate(&plan.summary, MAX_SUMMARY_CHARS)
    );

    for (index, step) in plan.steps.iter().take(8).enumerate() {
        let risk = match step.risk {
            RiskLevel::Low => "LOW",
            RiskLevel::Moderate => "MODERATE",
            RiskLevel::High => "HIGH",
        };
        output.push_str(&format!(
            "\n{}. {}\n   Expected: {}\n   Risk: {} · Approval required\n",
            index + 1,
            truncate(&step.description, MAX_STEP_CHARS),
            truncate(&step.expected_outcome, MAX_STEP_CHARS),
            risk
        ));
    }

    if plan.steps.len() > 8 {
        output.push_str(&format!(
            "\n{} additional steps are not shown in this preview.\n",
            plan.steps.len() - 8
        ));
    }

    output.push_str(
        "\nNothing will run until you approve. Choose Yes to approve or No to reject.",
    );
    output
}

fn truncate(value: &str, max_chars: usize) -> String {
    let mut chars = value.chars();
    let truncated: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{truncated}…")
    } else {
        truncated
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use neon_proto::v1::{ActionStep, TaskId};

    fn plan() -> TaskPlan {
        TaskPlan {
            protocol_version: "v1".into(),
            task_id: TaskId::new("review-01").unwrap(),
            revision: 1,
            summary: "Focus the selected editor".into(),
            steps: vec![ActionStep {
                step_id: "step-1".into(),
                description: "Bring the selected editor window forward".into(),
                expected_outcome: "The editor becomes the foreground window".into(),
                risk: RiskLevel::Low,
                requires_approval: true,
                command: None,
            }],
        }
    }

    #[test]
    fn preview_includes_expected_outcome_risk_and_explicit_choice() {
        let preview = format_plan_review(&plan());

        assert!(preview.contains("Expected: The editor becomes the foreground window"));
        assert!(preview.contains("Risk: LOW · Approval required"));
        assert!(preview.contains("Nothing will run until you approve"));
    }

    #[test]
    fn preview_truncates_untrusted_model_text() {
        let mut value = plan();
        value.summary = "x".repeat(MAX_SUMMARY_CHARS + 20);

        let preview = format_plan_review(&value);

        assert!(preview.contains("…"));
        assert!(!preview.contains(&"x".repeat(MAX_SUMMARY_CHARS + 1)));
    }
}
