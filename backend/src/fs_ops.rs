//! Filesystem operations confined to the watched directory.
//!
//! Every public executor (`create_folder`, `remove_folder`, `list_folders`)
//! takes the watched root and a caller-supplied name, validates the name as a
//! single clean path component, and refuses anything that could escape the root.

use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum FsError {
    #[error("folder name must not be empty")]
    EmptyName,
    #[error("folder name must be a single path component (no '/', '\\', or '..')")]
    InvalidName,
    #[error("folder already exists: {0}")]
    AlreadyExists(String),
    #[error("folder not found: {0}")]
    NotFound(String),
    #[error("folder is not empty: {0}")]
    NotEmpty(String),
    #[error("{0}")]
    Io(String),
    #[error("file already exists: {0}")]
    FileAlreadyExists(String),
    #[error("file not found: {0}")]
    FileNotFound(String),
}

/// Validate that `name` is a single, safe path component: non-empty, no path
/// separators, no `.`/`..`, not absolute. Returns the borrowed name on success.
pub fn validate_name(name: &str) -> Result<&str, FsError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(FsError::EmptyName);
    }
    if trimmed == "." || trimmed == ".." {
        return Err(FsError::InvalidName);
    }
    if trimmed.contains('/') || trimmed.contains('\\') || trimmed.contains('\0') {
        return Err(FsError::InvalidName);
    }
    // A valid single component yields exactly one Path component equal to itself.
    let mut components = Path::new(trimmed).components();
    match (components.next(), components.next()) {
        (Some(std::path::Component::Normal(c)), None) if c == trimmed => Ok(trimmed),
        _ => Err(FsError::InvalidName),
    }
}

/// Resolve `name` to a path inside `root`, guarding against traversal. The
/// parent (`root`) must already exist so we can canonicalize it; the child need
/// not exist yet (so this works for `create_folder`).
fn safe_path(root: &Path, name: &str) -> Result<PathBuf, FsError> {
    let name = validate_name(name)?;
    let canonical_root = root
        .canonicalize()
        .map_err(|e| FsError::Io(format!("watched dir unavailable: {e}")))?;
    let candidate = canonical_root.join(name);
    // Defense in depth: the joined path's parent must still be the watched root.
    match candidate.parent() {
        Some(parent) if parent == canonical_root => Ok(candidate),
        _ => Err(FsError::InvalidName),
    }
}

/// List the immediate subdirectories of `root`, sorted ascending. Non-directory
/// entries are ignored. A missing root yields an empty list rather than erroring.
pub fn list_folders(root: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut folders: Vec<String> = entries
        .filter_map(Result::ok)
        .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    folders.sort();
    folders
}

/// Create an empty folder `name` inside `root`. Fails if it already exists.
pub fn create_folder(root: &Path, name: &str) -> Result<(), FsError> {
    let path = safe_path(root, name)?;
    if path.exists() {
        return Err(FsError::AlreadyExists(name.trim().to_string()));
    }
    std::fs::create_dir(&path).map_err(|e| FsError::Io(e.to_string()))
}

/// Remove the folder `name` inside `root`. Empty-only: a non-empty folder fails
/// with `NotEmpty` (which surfaces as a deliberate FSM `Failed` state).
pub fn remove_folder(root: &Path, name: &str) -> Result<(), FsError> {
    let path = safe_path(root, name)?;
    if !path.exists() {
        return Err(FsError::NotFound(name.trim().to_string()));
    }
    std::fs::remove_dir(&path).map_err(|e| {
        // remove_dir returns an OS error for non-empty dirs; classify it for a
        // friendlier message.
        if std::fs::read_dir(&path)
            .map(|mut d| d.next().is_some())
            .unwrap_or(false)
        {
            FsError::NotEmpty(name.trim().to_string())
        } else {
            FsError::Io(e.to_string())
        }
    })
}

pub fn list_files() {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_root(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("fsm_fs_ops_{label}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    // --- validate_name ---

    #[test]
    fn validate_name_accepts_simple_names() {
        assert_eq!(validate_name("demo"), Ok("demo"));
        assert_eq!(validate_name("my-folder_1.bak"), Ok("my-folder_1.bak"));
    }

    #[test]
    fn validate_name_trims_surrounding_whitespace() {
        assert_eq!(validate_name("  demo  "), Ok("demo"));
    }

    #[test]
    fn validate_name_rejects_empty() {
        assert_eq!(validate_name(""), Err(FsError::EmptyName));
        assert_eq!(validate_name("   "), Err(FsError::EmptyName));
    }

    #[test]
    fn validate_name_rejects_traversal_and_separators() {
        assert_eq!(validate_name(".."), Err(FsError::InvalidName));
        assert_eq!(validate_name("."), Err(FsError::InvalidName));
        assert_eq!(validate_name("a/b"), Err(FsError::InvalidName));
        assert_eq!(validate_name("../escape"), Err(FsError::InvalidName));
        assert_eq!(validate_name("/abs"), Err(FsError::InvalidName));
        assert_eq!(validate_name("a\\b"), Err(FsError::InvalidName));
    }

    // --- list_folders ---

    #[test]
    fn list_folders_returns_sorted_dirs_only() {
        let root = temp_root("list");
        fs::create_dir(root.join("zeta")).unwrap();
        fs::create_dir(root.join("alpha")).unwrap();
        fs::write(root.join("a_file.txt"), b"x").unwrap();

        assert_eq!(list_folders(&root), vec!["alpha", "zeta"]);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn list_folders_missing_root_is_empty() {
        let missing = std::env::temp_dir().join("fsm_fs_ops_definitely_missing_xyz");
        let _ = fs::remove_dir_all(&missing);
        assert!(list_folders(&missing).is_empty());
    }

    // --- create_folder / remove_folder ---

    #[test]
    fn create_then_list_then_remove() {
        let root = temp_root("crud");
        assert_eq!(create_folder(&root, "demo"), Ok(()));
        assert_eq!(list_folders(&root), vec!["demo"]);
        assert_eq!(remove_folder(&root, "demo"), Ok(()));
        assert!(list_folders(&root).is_empty());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn create_existing_fails() {
        let root = temp_root("dup");
        create_folder(&root, "demo").unwrap();
        assert_eq!(
            create_folder(&root, "demo"),
            Err(FsError::AlreadyExists("demo".into()))
        );
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn remove_missing_fails() {
        let root = temp_root("missing");
        assert_eq!(
            remove_folder(&root, "ghost"),
            Err(FsError::NotFound("ghost".into()))
        );
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn remove_non_empty_fails() {
        let root = temp_root("nonempty");
        create_folder(&root, "parent").unwrap();
        fs::write(root.join("parent").join("child.txt"), b"x").unwrap();
        assert_eq!(
            remove_folder(&root, "parent"),
            Err(FsError::NotEmpty("parent".into()))
        );
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn operations_reject_traversal() {
        let root = temp_root("traversal");
        assert_eq!(create_folder(&root, "../escape"), Err(FsError::InvalidName));
        assert_eq!(remove_folder(&root, "../escape"), Err(FsError::InvalidName));
        fs::remove_dir_all(&root).unwrap();
    }
}
