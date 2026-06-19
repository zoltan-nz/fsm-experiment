//! Filesystem watching: turns native OS change notifications into folder-list
//! broadcasts so manual changes (e.g. `mkdir` in a terminal) reach all clients.

use crate::fs_ops;
use notify::{RecommendedWatcher, RecursiveMode, Watcher, recommended_watcher};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::broadcast;

/// Start watching `watched_dir`. On every filesystem event, publish a fresh
/// folder snapshot to `folders_tx`.
///
/// The returned watcher must be kept alive for the lifetime of the process -
/// dropping it stops the watch.
pub fn start_watcher(
    watched_dir: Arc<PathBuf>,
    folders_tx: broadcast::Sender<Vec<String>>,
) -> notify::Result<RecommendedWatcher> {
    let dir = watched_dir.clone();
    let mut watcher = recommended_watcher(move |res: notify::Result<notify::Event>| {
        // The event detail is irrelevant: any change means re-list and publish,
        // because the directory itself is the source of truth. `send` is a no-op
        // when there are no subscribers.
        if res.is_ok() {
            let _ = folders_tx.send(fs_ops::list_folders(dir.as_path()));
        }
    })?;
    watcher.watch(watched_dir.as_path(), RecursiveMode::NonRecursive)?;
    Ok(watcher)
}
