//! Computer perception, application interaction and outcome verification.
//!
//! Platform-native APIs are isolated behind adapter implementations. The
//! shared contracts expose no OS handles or platform-specific types.

pub mod checkpoint;
pub mod interaction;
pub mod perception;
pub mod verification;
pub mod yield_guard;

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

#[cfg(target_os = "windows")]
pub mod windows;

#[cfg(target_os = "windows")]
pub mod windows_ocr;

#[cfg(target_os = "windows")]
pub mod windows_capture;
