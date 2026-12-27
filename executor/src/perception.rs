//! Observes explicitly selected computer/application context.

use crate::ExecutorError;
use neon_proto::v1::TaskContext;

/// Adapter boundary for observing a user-selected target.
///
/// Implementations may use accessibility APIs, application APIs or visual
/// perception. The protocol does not expose platform-native handles.
pub trait PerceptionAdapter {
    fn observe(&mut self, selected: &TaskContext) -> Result<TaskContext, ExecutorError>;
}
