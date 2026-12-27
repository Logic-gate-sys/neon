//! Verifies observable outcomes against the approved plan.

use crate::ExecutorError;
use neon_proto::v1::{ActionOutcome, TaskId, TaskPlan, TaskVerificationSummary};

/// Adapter boundary for verifying the complete result of a task.
///
/// A successful return must identify exactly which planned steps were
/// verified. The harness independently checks that evidence covers the plan.
pub trait VerificationAdapter {
    fn verify(
        &mut self,
        task_id: &TaskId,
        plan: &TaskPlan,
        outcomes: &[ActionOutcome],
    ) -> Result<TaskVerificationSummary, ExecutorError>;
}
