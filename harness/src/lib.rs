//! Central coordinator for context, task state and orchestration.
//!
//! The harness owns lifecycle decisions and coordinates perception, AI,
//! execution and user-facing surfaces through the shared protocol contracts.

pub mod task;
pub mod workflow;

pub use task::{ApprovalError, CompletionError, TaskLifecycle, TransitionError};
pub use workflow::{
    PlanningError, PlanningProvider, WorkflowError, WorkflowResult, run_workflow,
    run_workflow_with_policy,
};

/// Current bootstrap version of the harness crate.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
