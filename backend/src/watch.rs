//! Filesystem watching: turns native OS change notifications into *addressed*
//! directory-snapshot broadcasts, so a change made outside the app (e.g. `mkdir`
//! in a terminal) reaches every client and refreshes exactly the directory that
//! changed - not the whole tree.
//!
//! The watch is recursive and debounced; the payload is not. A debounced batch
//! is mapped by the pure [`affected_dirs`] classifier to the set of directories
//! it touched, and only those are re-listed and broadcast.

use crate::fs_ops::{self, RelPath};
use crate::types::WsPayloadEntries;
use notify::{RecommendedWatcher, RecursiveMode};
use notify_debouncer_full::{new_debouncer, DebounceEventResult, Debouncer, RecommendedCache};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::broadcast;

const DEBOUNCE_TIMEOUT: Duration = Duration::from_millis(250);

/// Map a debounced batch of changed paths to the set of root-relative directory
/// addresses that need re-listing. A change to `root/a/note.txt` marks `a`; a
/// change directly in the root marks `""`. Paths outside the canonical root are
/// dropped.
///
/// Pure and deterministic (via `BTreeSet`), so the whole watcher classification
/// is unit-testable without a running debouncer.
pub fn affected_dirs(canonical_root: &Path, changed: &[PathBuf]) -> BTreeSet<String> {
    changed
        .iter()
        .filter_map(|path| path.parent())
        .filter_map(|dir| dir.strip_prefix(canonical_root).ok())
        .map(|relative| relative.to_string_lossy().into_owned())
        .collect()
}

/// Re-list every affected directory and broadcast one addressed snapshot each.
fn broadcast_affected(
    canonical_root: &Path,
    changed: &[PathBuf],
    entries_tx: &broadcast::Sender<WsPayloadEntries>,
) {
    for path in affected_dirs(canonical_root, changed) {
        let Ok(relative) = RelPath::parse(&path) else {
            continue;
        };
        // The directory may have been removed between the event and this re-list;
        // a failed listing just means nothing to broadcast for it.
        if let Ok(entries) = fs_ops::list_entries(canonical_root, &relative) {
            let _ = entries_tx.send(WsPayloadEntries { path, entries });
        }
    }
}

/// Start watching `watched_dir` recursively with a 250 ms debounce. Each
/// debounced batch broadcasts one addressed snapshot per affected directory.
///
/// The returned debouncer must be kept alive for the lifetime of the process -
/// dropping it stops the watch.
pub fn start_watcher(
    watched_dir: Arc<PathBuf>,
    entries_tx: broadcast::Sender<WsPayloadEntries>,
) -> notify::Result<Debouncer<RecommendedWatcher, RecommendedCache>> {
    // Canonicalize once: FSEvents reports canonical paths, so `strip_prefix` in
    // `affected_dirs` must compare against the canonical root.
    let canonical_root = watched_dir.canonicalize().map_err(notify::Error::from)?;

    let mut debouncer = new_debouncer(
        DEBOUNCE_TIMEOUT,
        None,
        move |result: DebounceEventResult| {
            if let Ok(events) = result {
                let changed: Vec<PathBuf> = events
                    .iter()
                    .flat_map(|event| event.paths.iter().cloned())
                    .collect();
                broadcast_affected(&canonical_root, &changed, &entries_tx);
            }
        },
    )?;

    debouncer.watch(watched_dir.as_path(), RecursiveMode::Recursive)?;
    Ok(debouncer)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> PathBuf {
        PathBuf::from("/watched")
    }

    #[test]
    fn maps_file_change_to_its_parent_directory() {
        let changed = vec![PathBuf::from("/watched/a/note.txt")];
        let dirs = affected_dirs(&root(), &changed);
        assert_eq!(dirs, BTreeSet::from(["a".to_string()]));
    }

    #[test]
    fn maps_root_level_change_to_empty_string() {
        let changed = vec![PathBuf::from("/watched/newdir")];
        let dirs = affected_dirs(&root(), &changed);
        assert_eq!(dirs, BTreeSet::from([String::new()]));
    }

    #[test]
    fn collapses_repeated_events_to_unique_dirs() {
        let changed = vec![
            PathBuf::from("/watched/a/one.txt"),
            PathBuf::from("/watched/a/two.txt"),
            PathBuf::from("/watched/a/three.txt"),
        ];
        let dirs = affected_dirs(&root(), &changed);
        assert_eq!(dirs, BTreeSet::from(["a".to_string()]));
    }

    #[test]
    fn maps_directory_removal_to_its_parent() {
        // Removing `/watched/a/b` changes the listing of `a`, not of `a/b`.
        let changed = vec![PathBuf::from("/watched/a/b")];
        let dirs = affected_dirs(&root(), &changed);
        assert_eq!(dirs, BTreeSet::from(["a".to_string()]));
    }

    #[test]
    fn drops_paths_outside_the_canonical_root() {
        let changed = vec![
            PathBuf::from("/elsewhere/x/y.txt"),
            PathBuf::from("/watched/keep.txt"),
        ];
        let dirs = affected_dirs(&root(), &changed);
        assert_eq!(dirs, BTreeSet::from([String::new()]));
    }
}
