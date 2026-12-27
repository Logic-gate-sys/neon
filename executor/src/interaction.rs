//! Executes bounded, approved application actions.

use crate::ExecutorError;
use neon_proto::v1::{ActionOutcome, ActionStep, TaskId};

/// Adapter boundary for one application action.
///
/// The harness calls this only after the plan has been approved. Implementors
/// must still enforce their own authorization and safety constraints.
pub trait InteractionAdapter {
    fn execute(
        &mut self,
        task_id: &TaskId,
        step: &ActionStep,
    ) -> Result<ActionOutcome, ExecutorError>;
}
