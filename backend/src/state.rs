use crate::types::TaskState;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::Mutex;

#[derive(Debug, Clone)]
pub struct AppState {
    pub task_state: Arc<Mutex<TaskState>>,
    /// Root directory every task subprocess is confined to (its CWD).
    pub sandbox_root: Arc<PathBuf>,
}
