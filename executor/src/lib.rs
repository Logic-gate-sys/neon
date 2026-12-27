//! Computer perception, application interaction and outcome verification.
//!
//! These ports are platform-neutral. Concrete OS-specific implementations
//! belong behind adapters inside this component.

pub mod interaction;
pub mod perception;
pub mod verification;

use thiserror::Error;

/// Failure reported by a perception, interaction or verification adapter.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{message}")]
pub struct ExecutorError {
    pub message: String,
}

impl ExecutorError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}
