//! Human-readable rendering of a proposed plan for approval surfaces.

use neon_proto::v1::{ActionCommand, RiskLevel, TaskPlan};

const MAX_SUMMARY_CHARS: usize = 640;
const MAX_STEP_CHARS: usize = 320;

/// Formats a bounded plan preview shared by native approval surfaces.
pub fn format_plan_review(plan: &TaskPlan) -> String {
    let newline = char::from(10);
    let mut output = String::from("NEON PLAN REVIEW");
    output.push(newline);
    output.push_str(&format!(
        "Task: {} · Revision {}",
        plan.task_id.as_str(),
        plan.revision
    ));
    output.push(newline);
    output.push(newline);
    output.push_str(&truncate(&plan.summary, MAX_SUMMARY_CHARS));
    output.push(newline);

    for (index, step) in plan.steps.iter().take(8).enumerate() {
        let risk = match step.risk {
            RiskLevel::Low => "LOW",
            RiskLevel::Moderate => "MODERATE",
            RiskLevel::High => "HIGH",
        };
        output.push(newline);
        output.push_str(&format!(
            "{}. {}",
            index + 1,
            truncate(&step.description, MAX_STEP_CHARS)
        ));
        output.push(newline);
        let operation = match &step.command {
            Some(ActionCommand::FocusWindow { .. }) => "Focus the selected window",
            Some(ActionCommand::MinimizeWindow { .. }) => "Minimize the selected window",
            None => "Unspecified operation",
        };
        output.push_str("   Operation: ");
        output.push_str(operation);
        output.push(newline);
        output.push_str("   Expected: ");
        output.push_str(&truncate(&step.expected_outcome, MAX_STEP_CHARS));
        output.push(newline);
        output.push_str(&format!("   Risk: {risk} · Approval required"));
        output.push(newline);
    }

    if plan.steps.len() > 8 {
        output.push(newline);
        output.push_str(&format!(
            "{} additional steps are not shown in this preview.",
            plan.steps.len() - 8
        ));
        output.push(newline);
    }

    output.push(newline);
    output.push_str(
        "Nothing runs until you approve. Select Approve plan to continue or Reject to cancel.",
    );
    output
}

fn truncate(value: &str, max_chars: usize) -> String {
    let mut output = String::new();
    let mut char_count = 0;
    let mut previous_was_space = false;
    let mut truncated = false;

    for character in value.chars() {
        let character = if character.is_control() || character.is_whitespace() {
            ' '
        } else {
            character
        };
        if character == ' ' && previous_was_space {
            continue;
        }
        if char_count == max_chars {
            truncated = true;
            break;
        }
        output.push(character);
        char_count += 1;
        previous_was_space = character == ' ';
    }

    if truncated {
        output.push('…');
    }
    output.trim_end().to_owned()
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
                command: Some(ActionCommand::FocusWindow {
                    target_id: "window-1".into(),
                }),
            }],
        }
    }

    #[test]
    fn preview_includes_expected_outcome_risk_and_explicit_choice() {
        let preview = format_plan_review(&plan());

        assert!(preview.contains("Operation: Focus the selected window"));
        assert!(preview.contains("Expected: The editor becomes the foreground window"));
        assert!(preview.contains("Risk: LOW · Approval required"));
        assert!(preview.contains("Nothing runs until you approve"));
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
