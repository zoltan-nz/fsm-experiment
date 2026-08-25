use crate::types::WsPayloadEntries;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::broadcast;

/// Shared application state.
///
/// `entries_tx` is the fan-out channel: the filesystem watcher (and mutating
/// commands) publish one addressed directory snapshot per changed directory,
/// and every connected WebSocket subscribes. A change made anywhere - the UI or
/// a manual `mkdir` in a terminal - reaches all clients, and the `path` field
/// tells each client exactly which directory to refresh.
#[derive(Debug, Clone)]
pub struct AppState {
    pub watched_dir: Arc<PathBuf>,
    pub entries_tx: broadcast::Sender<WsPayloadEntries>,
}
