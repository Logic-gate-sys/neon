//! Native overlay, Layer Dock and interactive visual experiences.
//!
//! This component exposes a platform-neutral approval surface contract.
//! Native overlays and other UI implementations can implement this contract.

use neon_proto::v1::{ApprovalResponse, TaskPlan};

pub mod dock;
pub mod review;
pub use dock::{DockMode, TargetSelection};
pub use review::format_plan_review;

#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
mod windows_dock;
use thiserror::Error;
#[cfg(target_os = "windows")]
pub use windows::WindowsApprovalPresenter;
#[cfg(target_os = "windows")]
pub use windows_dock::WindowsLayerDock;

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
