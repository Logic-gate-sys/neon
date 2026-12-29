//! Native overlay, Layer Dock and interactive visual experiences.
//!
//! This component exposes platform-neutral approval and result presentation
//! contracts. Native overlays and other UI implementations can implement them.

use neon_proto::v1::{
    ActionOutcome, ApprovalResponse, TaskPlan, TaskStatus, TaskVerificationSummary,
};

pub mod anchor;
pub mod dock;
pub mod models;
pub mod result;
pub mod review;
pub use anchor::{
    AnchorUpdate, AnchorUpdateSink, CoordinateAnchor, SurfaceAnchorUpdateReceiver,
    SurfaceAnchorUpdateSender, anchor_update_channel,
};
pub use dock::{DockAction, DockMode, TargetSelection};
pub use models::{
    ModelArtifactInfo, ModelArtifactSelection, ModelCatalogueEntry, ModelCatalogueSnapshot,
    ModelInstallationState,
};
pub use result::format_task_result;
pub use review::format_plan_review;

#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
mod windows_dock;
#[cfg(target_os = "windows")]
mod windows_models;
#[cfg(target_os = "windows")]
mod windows_result;
use thiserror::Error;
#[cfg(target_os = "windows")]
pub use windows::WindowsApprovalPresenter;
#[cfg(target_os = "windows")]
pub use windows_dock::WindowsLayerDock;
#[cfg(target_os = "windows")]
pub use windows_models::WindowsModelManager;
#[cfg(target_os = "windows")]
pub use windows_result::WindowsResultPresenter;

/// Failure to present a plan or obtain a user decision.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{message}")]
pub struct SurfaceError {
    pub message: String,
}

impl SurfaceError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

/// Presents a proposed plan and returns the user's explicit decision.
///
/// Implementations must not infer approval from dismissal, timeout or lack of
/// response. They should return an explicit approved/rejected decision.
pub trait ApprovalPresenter {
    fn request_approval(&mut self, plan: &TaskPlan) -> Result<ApprovalResponse, SurfaceError>;
}

/// Presents the outcome and independent verification evidence for a workflow.
pub trait ResultPresenter {
    fn present_result(
        &mut self,
        status: TaskStatus,
        plan: &TaskPlan,
        outcomes: &[ActionOutcome],
        verification: Option<&TaskVerificationSummary>,
    ) -> Result<(), SurfaceError>;
}
