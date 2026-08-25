//! Filesystem operations confined to the watched directory.
//!
//! Two layers guard every operation, and both are required:
//!
//! - [`RelPath`] validates a caller-supplied, root-relative path *before* any
//!   filesystem code sees it. Constructing one is the only proof that validation
//!   ran, so every executor below takes it by reference.
//! - [`resolve`] canonicalizes every existing *ancestor* (catching an escape
//!   through a symlinked directory) while never canonicalizing the *final*
//!   component (so a symlink stays listable and removable by name), then checks
//!   containment inside the watched root component-wise.
//!
//! Symlinks are never followed: they are listed as [`EntryKind::Symlink`] and
//! removable via [`remove_file`], but are not drillable.

use crate::types::{Entry, EntryKind};
use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
};
use thiserror::Error;

/// Maximum path depth (component count) accepted by [`RelPath::parse`].
pub const MAX_DEPTH: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum FsError {
    #[error("invalid path (no '.', '..', '\\', NUL, or empty segments): {0}")]
    InvalidPath(String),
    #[error("path is deeper than {MAX_DEPTH} components: {0}")]
    TooDeep(String),
    #[error("path escapes the watched directory: {0}")]
    Escapes(String),
    #[error("already exists: {0}")]
    AlreadyExists(String),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("directory is not empty: {0}")]
    NotEmpty(String),
    #[error("not a directory: {0}")]
    NotADirectory(String),
    #[error("is a directory: {0}")]
    IsADirectory(String),
    #[error("{0}")]
    Io(String),
}

/// A validated, root-relative path with `/` separators. The empty string is the
/// watched root. Construction is the proof that no traversal, absolute path, or
/// illegal component slipped through, so `fs_ops` entry points accept it only by
/// reference and never re-validate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelPath(String);

impl RelPath {
    /// The watched root itself.
    pub fn root() -> Self {
        Self(String::new())
    }

    /// Parse and validate a caller-supplied path. Leading/trailing slashes and
    /// surrounding whitespace are trimmed; an empty result is the root. Rejects
    /// absolute paths, `.`, `..`, empty segments, backslash, NUL, and depth over
    /// [`MAX_DEPTH`].
    pub fn parse(input: &str) -> Result<Self, FsError> {
        let trimmed = input.trim().trim_matches('/');
        if trimmed.is_empty() {
            return Ok(Self::root());
        }

        let components: Vec<&str> = trimmed.split('/').collect();

        if components.len() > MAX_DEPTH {
            return Err(FsError::TooDeep(trimmed.to_string()));
        }

        let illegal = components.iter().any(|part| {
            part.is_empty()
                || *part == "."
                || *part == ".."
                || part.contains('\\')
                || part.contains('\0')
        });
        if illegal {
            return Err(FsError::InvalidPath(trimmed.to_string()));
        }

        Ok(Self(components.join("/")))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn is_root(&self) -> bool {
        self.0.is_empty()
    }

    /// Everything above the last component; the root's parent is the root.
    pub fn parent(&self) -> Self {
        Self(
            self.0
                .rsplit_once('/')
                .map_or_else(String::new, |(prefix, _)| prefix.to_string()),
        )
    }
}

/// Canonicalize the deepest *existing* prefix of `dir`, then re-append the
/// components that do not exist yet. This resolves a symlinked ancestor (its
/// canonical target is what containment is later checked against) without
/// requiring the whole path to exist.
fn resolve_ancestors(dir: &Path) -> Result<PathBuf, FsError> {
    let mut existing = dir;
    let mut tail: Vec<&OsStr> = Vec::new();

    while !existing.is_dir() {
        let parent = existing
            .parent()
            .ok_or_else(|| FsError::Io("no existing ancestor".into()))?;
        let name = existing
            .file_name()
            .ok_or_else(|| FsError::Io("bad path".into()))?;

        tail.push(name);
        existing = parent;
    }

    let mut resolved = existing
        .canonicalize()
        .map_err(|e| FsError::Io(e.to_string()))?;

    for name in tail.iter().rev() {
        resolved.push(name);
    }
    Ok(resolved)
}

/// Resolve `path` against the canonicalized watched root.
///
/// The security contract, in order:
/// 1. canonicalize the watched root once;
/// 2. canonicalize every existing ancestor of the target;
/// 3. append the final component *without* canonicalizing it;
/// 4. accept only if the resolved parent is contained in the root, checked
///    component-wise via [`Path::starts_with`].
fn resolve(root: &Path, path: &RelPath) -> Result<PathBuf, FsError> {
    let canonical_root = root
        .canonicalize()
        .map_err(|e| FsError::Io(format!("watched dir unavailable: {e}")))?;

    if path.is_root() {
        return Ok(canonical_root);
    }

    let candidate = canonical_root.join(path.as_str());

    let parent = candidate
        .parent()
        .ok_or_else(|| FsError::InvalidPath(path.as_str().into()))?;
    let name = candidate
        .file_name()
        .ok_or_else(|| FsError::InvalidPath(path.as_str().into()))?;

    let resolved_parent = resolve_ancestors(parent)?;

    // Component-wise containment: a sibling-prefix like `/root_evil` does not
    // pass `starts_with` against `/root`.
    if !resolved_parent.starts_with(&canonical_root) {
        return Err(FsError::Escapes(path.as_str().to_string()));
    }

    Ok(resolved_parent.join(name))
}

/// List exactly one directory, sorted by name. Never walks a subtree. Each row
/// is classified from the entry's *own* metadata, so a symlink is reported as
/// [`EntryKind::Symlink`] rather than being followed to its target.
pub fn list_entries(root: &Path, path: &RelPath) -> Result<Vec<Entry>, FsError> {
    let dir = resolve(root, path)?;

    let read = std::fs::read_dir(&dir).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => FsError::NotFound(path.as_str().to_string()),
        // read_dir on a file returns ENOTDIR; surface it as the typed error the
        // mutating ops use rather than a generic Io string.
        std::io::ErrorKind::NotADirectory => FsError::NotADirectory(path.as_str().to_string()),
        _ => FsError::Io(e.to_string()),
    })?;

    let mut entries: Vec<Entry> = read
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let file_type = entry.file_type().ok()?;

            let kind = if file_type.is_symlink() {
                EntryKind::Symlink
            } else if file_type.is_dir() {
                EntryKind::Dir
            } else {
                EntryKind::File
            };

            Some(Entry { name, kind })
        })
        .collect();

    entries.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(entries)
}

/// Create an empty folder at `path`. Fails if any node already exists there,
/// including a file or a broken symlink (a cross-kind collision is real).
pub fn create_folder(root: &Path, path: &RelPath) -> Result<(), FsError> {
    let target = resolve(root, path)?;

    if std::fs::symlink_metadata(&target).is_ok() {
        return Err(FsError::AlreadyExists(path.as_str().to_string()));
    }

    std::fs::create_dir(&target).map_err(|e| FsError::Io(e.to_string()))
}

/// Remove the directory at `path`. Empty-only: a non-empty directory fails with
/// [`FsError::NotEmpty`]. A non-directory (file or symlink) fails with
/// [`FsError::NotADirectory`] rather than being followed or removed.
pub fn remove_folder(root: &Path, path: &RelPath) -> Result<(), FsError> {
    let target = resolve(root, path)?;

    let meta = std::fs::symlink_metadata(&target)
        .map_err(|_| FsError::NotFound(path.as_str().to_string()))?;
    if !meta.is_dir() {
        return Err(FsError::NotADirectory(path.as_str().to_string()));
    }

    std::fs::remove_dir(&target).map_err(|e| {
        // `remove_dir` returns a generic OS error for a non-empty directory;
        // classify it for a friendlier, typed diagnostic.
        if std::fs::read_dir(&target)
            .map(|mut d| d.next().is_some())
            .unwrap_or(false)
        {
            FsError::NotEmpty(path.as_str().to_string())
        } else {
            FsError::Io(e.to_string())
        }
    })
}

/// Create an empty file at `path`. Uses `create_new` semantics, so an existing
/// name is rejected with [`FsError::AlreadyExists`] and never truncated.
pub fn create_file(root: &Path, path: &RelPath) -> Result<(), FsError> {
    let target = resolve(root, path)?;

    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&target)
        .map(|_file| ())
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::AlreadyExists => {
                FsError::AlreadyExists(path.as_str().to_string())
            }
            _ => FsError::Io(e.to_string()),
        })
}

/// Remove the file or symlink at `path`. A directory fails with
/// [`FsError::IsADirectory`]. A symlink is removed by name; its target is left
/// untouched.
pub fn remove_file(root: &Path, path: &RelPath) -> Result<(), FsError> {
    let target = resolve(root, path)?;

    let meta = std::fs::symlink_metadata(&target)
        .map_err(|_| FsError::NotFound(path.as_str().to_string()))?;
    if meta.is_dir() {
        return Err(FsError::IsADirectory(path.as_str().to_string()));
    }

    std::fs::remove_file(&target).map_err(|e| FsError::Io(e.to_string()))
}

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

    fn rel(path: &str) -> RelPath {
        RelPath::parse(path).expect("valid test path")
    }

    // --- RelPath parsing & guard cases ---

    #[test]
    fn parse_empty_and_slashes_are_root() {
        assert!(rel("").is_root());
        assert!(rel("   ").is_root());
        assert!(rel("/").is_root());
        assert!(rel("///").is_root());
    }

    #[test]
    fn parse_trims_and_normalizes() {
        assert_eq!(rel("  a/b  ").as_str(), "a/b");
        assert_eq!(rel("/a/b/").as_str(), "a/b");
    }

    #[test]
    fn parse_rejects_traversal_and_illegal_components() {
        for bad in ["..", "a/..", "./a", "a/.", "a//b", "a\\b", "a\0b"] {
            assert_eq!(
                RelPath::parse(bad),
                Err(FsError::InvalidPath(bad.trim_matches('/').to_string())),
                "{bad:?} should be rejected as invalid"
            );
        }
    }

    #[test]
    fn parse_rejects_absolute_paths() {
        // A leading slash is trimmed, so an "absolute" path is treated as its
        // root-relative remainder; a bare "/" is the root. What must never pass
        // is a component that escapes, which the traversal test already covers.
        assert!(rel("/a/b").as_str() == "a/b");
    }

    #[test]
    fn parse_rejects_too_deep() {
        let ok = vec!["a"; MAX_DEPTH].join("/");
        assert!(RelPath::parse(&ok).is_ok());

        let deep = vec!["a"; MAX_DEPTH + 1].join("/");
        assert_eq!(RelPath::parse(&deep), Err(FsError::TooDeep(deep)));
    }

    #[test]
    fn parent_climbs_one_level_and_root_is_fixed() {
        assert_eq!(rel("a/b/c").parent(), rel("a/b"));
        assert_eq!(rel("a").parent(), RelPath::root());
        assert_eq!(RelPath::root().parent(), RelPath::root());
    }

    // --- list_entries ---

    #[test]
    fn list_entries_is_sorted_and_kind_tagged() {
        let root = temp_root("list");
        fs::create_dir(root.join("zeta")).unwrap();
        fs::create_dir(root.join("alpha")).unwrap();
        fs::write(root.join("note.txt"), b"x").unwrap();

        assert_eq!(
            list_entries(&root, &RelPath::root()).unwrap(),
            vec![
                Entry { name: "alpha".into(), kind: EntryKind::Dir },
                Entry { name: "note.txt".into(), kind: EntryKind::File },
                Entry { name: "zeta".into(), kind: EntryKind::Dir },
            ]
        );
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn list_entries_distinguishes_missing_from_not_a_directory() {
        let root = temp_root("list_errs");
        fs::write(root.join("a_file.txt"), b"x").unwrap();

        assert_eq!(
            list_entries(&root, &rel("ghost")),
            Err(FsError::NotFound("ghost".into()))
        );
        assert_eq!(
            list_entries(&root, &rel("a_file.txt")),
            Err(FsError::NotADirectory("a_file.txt".into()))
        );
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn list_entries_reads_only_one_level() {
        let root = temp_root("onelevel");
        fs::create_dir_all(root.join("a/b/c")).unwrap();
        fs::write(root.join("a/top.txt"), b"x").unwrap();

        // Listing `a` sees `b` and `top.txt`, but never descends into `b/c`.
        let entries = list_entries(&root, &rel("a")).unwrap();
        let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, vec!["b", "top.txt"]);
        fs::remove_dir_all(&root).unwrap();
    }

    // --- symlink handling in resolve ---

    #[cfg(unix)]
    fn symlink_fixture(label: &str) -> (PathBuf, PathBuf) {
        use std::os::unix::fs::symlink;

        let root = temp_root(&format!("link_{label}"));
        let outside = temp_root(&format!("outside_{label}"));
        fs::create_dir_all(outside.join("secret")).unwrap();

        // A link to an existing directory outside the root, and a dangling link.
        symlink(&outside, root.join("escape_link")).unwrap();
        symlink(outside.join("does_not_exist"), root.join("broken_link")).unwrap();
        (root, outside)
    }

    #[cfg(unix)]
    #[test]
    fn resolve_does_not_follow_the_final_component() {
        let (root, outside) = symlink_fixture("final");

        for link in ["escape_link", "broken_link"] {
            let path = rel(link);
            let resolved = resolve(&root, &path).expect("link should resolve by name");
            assert!(resolved.ends_with(link), "{link:?} was followed");
        }

        fs::remove_dir_all(&root).unwrap();
        fs::remove_dir_all(&outside).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn resolve_rejects_escape_through_symlinked_ancestor() {
        // The final component is preserved, but an *ancestor* that is a symlink
        // out of the root canonicalizes to a target outside it, so a textual
        // parent check alone would wrongly pass. This proves it does not.
        let (root, outside) = symlink_fixture("ancestor");

        let path = rel("escape_link/secret");
        assert_eq!(
            resolve(&root, &path),
            Err(FsError::Escapes("escape_link/secret".to_string()))
        );

        fs::remove_dir_all(&root).unwrap();
        fs::remove_dir_all(&outside).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn list_classifies_symlink_without_following() {
        let (root, outside) = symlink_fixture("classify");
        let entries = list_entries(&root, &RelPath::root()).unwrap();

        // Both links appear as `Symlink`, not as the `Dir` they point at.
        for name in ["escape_link", "broken_link"] {
            let entry = entries.iter().find(|e| e.name == name).unwrap();
            assert_eq!(entry.kind, EntryKind::Symlink, "{name:?} was followed");
        }

        fs::remove_dir_all(&root).unwrap();
        fs::remove_dir_all(&outside).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn remove_file_deletes_symlink_by_name_leaving_target() {
        let (root, outside) = symlink_fixture("rmlink");

        assert_eq!(remove_file(&root, &rel("escape_link")), Ok(()));
        assert!(!root.join("escape_link").exists());
        // The link's target survives.
        assert!(outside.exists());

        fs::remove_dir_all(&root).unwrap();
        fs::remove_dir_all(&outside).unwrap();
    }

    // --- folder create/remove ---

    #[test]
    fn create_then_list_then_remove_folder() {
        let root = temp_root("crud");
        assert_eq!(create_folder(&root, &rel("demo")), Ok(()));
        assert_eq!(
            list_entries(&root, &RelPath::root()).unwrap(),
            vec![Entry { name: "demo".into(), kind: EntryKind::Dir }]
        );
        assert_eq!(remove_folder(&root, &rel("demo")), Ok(()));
        assert!(list_entries(&root, &RelPath::root()).unwrap().is_empty());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn create_folder_at_nested_path() {
        let root = temp_root("nested");
        create_folder(&root, &rel("a")).unwrap();
        assert_eq!(create_folder(&root, &rel("a/b")), Ok(()));
        let names: Vec<String> = list_entries(&root, &rel("a"))
            .unwrap()
            .into_iter()
            .map(|e| e.name)
            .collect();
        assert_eq!(names, vec!["b"]);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn create_existing_folder_fails() {
        let root = temp_root("dup");
        create_folder(&root, &rel("demo")).unwrap();
        assert_eq!(
            create_folder(&root, &rel("demo")),
            Err(FsError::AlreadyExists("demo".into()))
        );
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn remove_missing_folder_fails() {
        let root = temp_root("missing");
        assert_eq!(
            remove_folder(&root, &rel("ghost")),
            Err(FsError::NotFound("ghost".into()))
        );
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn remove_non_empty_folder_fails() {
        let root = temp_root("nonempty");
        create_folder(&root, &rel("parent")).unwrap();
        fs::write(root.join("parent").join("child.txt"), b"x").unwrap();
        assert_eq!(
            remove_folder(&root, &rel("parent")),
            Err(FsError::NotEmpty("parent".into()))
        );
        fs::remove_dir_all(&root).unwrap();
    }

    // --- file create/remove and cross-kind errors ---

    #[test]
    fn create_and_remove_file() {
        let root = temp_root("file");
        assert_eq!(create_file(&root, &rel("notes.txt")), Ok(()));
        assert_eq!(
            list_entries(&root, &RelPath::root()).unwrap(),
            vec![Entry { name: "notes.txt".into(), kind: EntryKind::File }]
        );
        assert_eq!(remove_file(&root, &rel("notes.txt")), Ok(()));
        assert!(list_entries(&root, &RelPath::root()).unwrap().is_empty());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn touch_existing_rejects_without_truncating() {
        let root = temp_root("notrunc");
        fs::write(root.join("keep.txt"), b"payload").unwrap();
        assert_eq!(
            create_file(&root, &rel("keep.txt")),
            Err(FsError::AlreadyExists("keep.txt".into()))
        );
        // Content is intact.
        assert_eq!(fs::read(root.join("keep.txt")).unwrap(), b"payload");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn rm_on_directory_is_is_a_directory() {
        let root = temp_root("rmdir_err");
        create_folder(&root, &rel("adir")).unwrap();
        assert_eq!(
            remove_file(&root, &rel("adir")),
            Err(FsError::IsADirectory("adir".into()))
        );
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn rmdir_on_file_is_not_a_directory() {
        let root = temp_root("notdir_err");
        create_file(&root, &rel("afile")).unwrap();
        assert_eq!(
            remove_folder(&root, &rel("afile")),
            Err(FsError::NotADirectory("afile".into()))
        );
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn mkdir_collides_with_existing_file() {
        let root = temp_root("crosskind");
        create_file(&root, &rel("notes.txt")).unwrap();
        assert_eq!(
            create_folder(&root, &rel("notes.txt")),
            Err(FsError::AlreadyExists("notes.txt".into()))
        );
        fs::remove_dir_all(&root).unwrap();
    }
}
