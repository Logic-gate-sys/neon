//! Central coordinator for context, task state and orchestration.
//!
//! The harness coordinates the other Neon components. It owns task lifecycle
//! and shared context, but does not implement computer perception or UI surfaces.

/// Current bootstrap version of the harness crate.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
