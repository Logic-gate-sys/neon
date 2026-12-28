//! Observes explicitly selected computer/application context.

use crate::ExecutorError;
use neon_proto::v1::{ObservedContext, TaskContext};

/// Adapter boundary for observing user-selected targets.
///
/// Native accessibility, application API and visual implementations live
/// behind this port. They normalize results into ObservedContext and must not
/// widen observation beyond the selected targets.
pub trait PerceptionAdapter {
    fn observe(&mut self, selected: &TaskContext) -> Result<ObservedContext, ExecutorError>;
}
