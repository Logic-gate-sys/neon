//! User-input preemption for autonomous execution.
//!
//! The guard is deliberately independent of the harness runtime. The harness
//! owns the receiver and must stop scheduling work as soon as it receives an
//! event. Windows installs low-level hooks on a dedicated message-pump thread.

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Receiver, Sender},
};

/// Input that requires autonomous work to yield immediately.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum YieldReason {
    MouseMoved,
    KeyboardInput,
}

/// A timestamp-free signal: receipt, rather than wall-clock comparison,
/// establishes the ordering boundary for the harness.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct YieldEvent {
    pub reason: YieldReason,
}

/// Shared pause state used by the executor and the input observer.
#[derive(Clone, Debug)]
pub struct YieldState {
    paused: Arc<AtomicBool>,
    events: Arc<Sender<YieldEvent>>,
}

impl YieldState {
    pub fn channel() -> (Self, Receiver<YieldEvent>) {
        let (sender, receiver) = mpsc::channel();
        (
            Self {
                paused: Arc::new(AtomicBool::new(false)),
                events: Arc::new(sender),
            },
            receiver,
        )
    }

    /// Called by the platform input callback. This path performs no blocking
    /// work: it flips the pause bit and enqueues a small event.
    pub fn yield_to_user(&self, reason: YieldReason) {
        self.paused.store(true, Ordering::Release);
        let _ = self.events.send(YieldEvent { reason });
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::Acquire)
    }

    /// Resume only after the harness has acknowledged the user interaction.
    pub fn resume(&self) {
        self.paused.store(false, Ordering::Release);
    }
}

/// A platform observer must deliver input notifications without blocking the
/// operating-system hook callback.
pub trait UserInputObserver {
    fn start(&mut self, state: YieldState) -> Result<(), crate::ExecutorError>;
    fn stop(&mut self);
}

#[cfg(target_os = "windows")]
pub mod windows;
