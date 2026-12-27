//! Task lifecycle state machine owned by the central harness.

use neon_proto::v1::TaskStatus;
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskLifecycle {
    status: TaskStatus,
}

impl Default for TaskLifecycle {
    fn default() -> Self {
        Self::new()
    }
}

impl TaskLifecycle {
    pub const fn new() -> Self {
        Self { status: TaskStatus::Draft }
    }

    pub const fn status(&self) -> TaskStatus {
        self.status
    }

    /// Apply a validated state transition. Invalid transitions leave state unchanged.
    pub fn transition(&mut self, next: TaskStatus) -> Result<(), TransitionError> {
        use TaskStatus as S;
        let allowed = matches!(
            (self.status, next),
            (S::Draft, S::Ready | S::Cancelled)
                | (S::Ready, S::AwaitingApproval | S::Cancelled)
                | (S::AwaitingApproval, S::Running | S::Ready | S::Cancelled)
                | (S::Running, S::Paused | S::Completed | S::Failed | S::Cancelled | S::HandedBack)
                | (S::Paused, S::Running | S::Cancelled | S::HandedBack)
                | (S::Failed, S::Ready | S::Cancelled | S::HandedBack)
        );

        if !allowed {
            return Err(TransitionError { from: self.status, to: next });
        }
        self.status = next;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("invalid task transition: {from:?} -> {to:?}")]
pub struct TransitionError {
    pub from: TaskStatus,
    pub to: TaskStatus,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn task_requires_approval_before_running() {
        let mut task = TaskLifecycle::new();
        task.transition(TaskStatus::Ready).unwrap();
        assert!(task.transition(TaskStatus::Running).is_err());
        task.transition(TaskStatus::AwaitingApproval).unwrap();
        task.transition(TaskStatus::Running).unwrap();
        assert_eq!(task.status(), TaskStatus::Running);
    }

    #[test]
    fn rejected_plan_returns_to_ready_state() {
        let mut task = TaskLifecycle::new();
        task.transition(TaskStatus::Ready).unwrap();
        task.transition(TaskStatus::AwaitingApproval).unwrap();
        task.transition(TaskStatus::Ready).unwrap();
        assert_eq!(task.status(), TaskStatus::Ready);
    }

    #[test]
    fn completed_task_is_terminal() {
        let mut task = TaskLifecycle::new();
        task.transition(TaskStatus::Ready).unwrap();
        task.transition(TaskStatus::AwaitingApproval).unwrap();
        task.transition(TaskStatus::Running).unwrap();
        task.transition(TaskStatus::Completed).unwrap();
        assert!(task.transition(TaskStatus::Running).is_err());
    }

    #[test]
    fn invalid_transition_does_not_mutate_state() {
        let mut task = TaskLifecycle::new();
        assert!(task.transition(TaskStatus::Completed).is_err());
        assert_eq!(task.status(), TaskStatus::Draft);
    }
}
