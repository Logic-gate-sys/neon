//! Platform-neutral target discovery and bounded perception ports.

use crate::ExecutorError;
use neon_proto::v1::{AvailableTarget, PerceptionPolicy, PerceptionSnapshot, TaskContext};

/// Lists candidate targets without reading their contents.
///
/// The surface can present these descriptors so the user can choose what Neon
/// is allowed to inspect. Implementations must not silently select a target.
pub trait TargetDiscoveryAdapter {
    fn discover_targets(&mut self) -> Result<Vec<AvailableTarget>, ExecutorError>;
}

/// Observes only targets explicitly selected in the task context.
///
/// Implementations should prefer accessibility or application metadata over
/// screenshots, enforce the supplied bounds, and keep native handles private.
pub trait PerceptionAdapter {
    fn observe(
        &mut self,
        selected: &TaskContext,
        policy: PerceptionPolicy,
    ) -> Result<PerceptionSnapshot, ExecutorError>;
}
