use std::sync::Arc;
use tokio::sync::Mutex;
use crate::types::TaskState;

#[derive(Debug, Clone)]
pub struct AppState {
  pub task_state: Arc<Mutex<TaskState>>,
}