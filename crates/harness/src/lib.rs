//! Coordinates context, task state, planning and execution.
 //!
 //! The harness owns task lifecycle and orchestration. It must depend on
 //! platform-neutral contracts rather than concrete OS implementations.

/// Current bootstrap version of the harness crate.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
