use crate::types::TaskState;
use thiserror::Error;

/// The full set of FSM triggers. `transition` implements every one and the
/// tests exercise them all; the WebSocket command layer currently fires only
/// `Start`/`Success`/`Error`, so `Timeout`/`Abort`/`Retry` are reserved contract
/// awaiting cancel/retry/timeout wiring.
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq)]
pub enum TaskEvent {
    Start,
    Success,
    Error { reason: String },
    Timeout { reason: String },
    Abort,
    Retry,
}

#[derive(Debug, Clone, PartialEq, Error)]
#[error("Invalid transition from {state:?} with event {event:?}")]
pub struct InvalidTransition {
    pub state: TaskState,
    pub event: TaskEvent,
}

pub fn transition(state: TaskState, event: TaskEvent) -> Result<TaskState, InvalidTransition> {
    match (&state, &event) {
        (TaskState::Pending, TaskEvent::Start) => Ok(TaskState::Running),
        (TaskState::Pending, TaskEvent::Abort) => Ok(TaskState::Cancelled),
        (TaskState::Running, TaskEvent::Success) => Ok(TaskState::Completed),
        (TaskState::Running, TaskEvent::Error { reason }) => Ok(TaskState::Failed {
            reason: reason.clone(),
        }),
        (TaskState::Running, TaskEvent::Timeout { reason }) => Ok(TaskState::Failed {
            reason: reason.clone(),
        }),
        (TaskState::Running, TaskEvent::Abort) => Ok(TaskState::Cancelled),
        (TaskState::Failed { .. }, TaskEvent::Retry) => Ok(TaskState::Pending),
        _ => Err(InvalidTransition { state, event }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pending_start_becomes_running() {
        assert_eq!(
            transition(TaskState::Pending, TaskEvent::Start),
            Ok(TaskState::Running)
        );
    }

    #[test]
    fn test_pending_abort_becomes_cancelled() {
        assert_eq!(
            transition(TaskState::Pending, TaskEvent::Abort),
            Ok(TaskState::Cancelled)
        );
    }

    #[test]
    fn test_running_success_becomes_completed() {
        assert_eq!(
            transition(TaskState::Running, TaskEvent::Success),
            Ok(TaskState::Completed)
        );
    }

    #[test]
    fn test_running_error_becomes_failed() {
        assert_eq!(
            transition(
                TaskState::Running,
                TaskEvent::Error {
                    reason: "test".into()
                }
            ),
            Ok(TaskState::Failed {
                reason: "test".into()
            })
        );
    }

    #[test]
    fn test_running_timeout_becomes_failed() {
        assert_eq!(
            transition(
                TaskState::Running,
                TaskEvent::Timeout {
                    reason: "test".into()
                }
            ),
            Ok(TaskState::Failed {
                reason: "test".into()
            })
        );
    }

    #[test]
    fn test_running_abort_becomes_cancelled() {
        assert_eq!(
            transition(TaskState::Running, TaskEvent::Abort),
            Ok(TaskState::Cancelled)
        );
    }

    #[test]
    fn test_failed_retry_becomes_pending() {
        assert_eq!(
            transition(
                TaskState::Failed {
                    reason: "test".into()
                },
                TaskEvent::Retry
            ),
            Ok(TaskState::Pending)
        );
    }

    #[test]
    fn test_invalid_transition_returns_invalid_transition() {
        assert_eq!(
            transition(TaskState::Pending, TaskEvent::Success),
            Err(InvalidTransition {
                state: TaskState::Pending,
                event: TaskEvent::Success
            })
        );
    }
}
