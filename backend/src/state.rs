use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::broadcast;

/// Shared application state.
///
/// `folders_tx` is the fan-out channel: the filesystem watcher (and the `List`
/// command) publish folder snapshots here, and every connected WebSocket
/// subscribes, so a change made anywhere - the UI or a manual `mkdir` in a
/// terminal - reaches all clients.
#[derive(Debug, Clone)]
pub struct AppState {
    pub watched_dir: Arc<PathBuf>,
    pub folders_tx: broadcast::Sender<Vec<String>>,
}
