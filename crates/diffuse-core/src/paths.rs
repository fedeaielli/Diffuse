use std::path::{Component, Path, PathBuf};

use crate::error::{Error, Result};

/// Canonicalize a user-picked root and reject the ones that make no sense:
/// the filesystem root, the home directory itself and system directories.
pub fn checked_root(path: &Path) -> Result<PathBuf> {
    let root = path.canonicalize()?;
    if !root.is_dir() {
        return Err(Error::NotADirectory(root));
    }
    if root.parent().is_none() {
        return Err(Error::UnsafeRoot(root));
    }
    let banned = system_dirs();
    if banned.iter().any(|dir| root == *dir) {
        return Err(Error::UnsafeRoot(root));
    }
    Ok(root)
}

fn system_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = [
        "/usr", "/etc", "/bin", "/sbin", "/lib", "/lib64", "/boot", "/proc", "/sys", "/dev",
        "/var", "/opt", "/run",
    ]
    .iter()
    .map(|dir| canonical(PathBuf::from(dir)))
    .collect();
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        let home = canonical(PathBuf::from(home));
        if let Some(parent) = home.parent() {
            dirs.push(parent.to_path_buf());
        }
        dirs.push(home);
    }
    if let Some(windows) = std::env::var_os("SystemRoot") {
        dirs.push(canonical(PathBuf::from(windows)));
    }
    dirs
}

/// Windows canonicalize returns a `\\?\` prefix; normalize so paths compare equal.
fn canonical(path: PathBuf) -> PathBuf {
    path.canonicalize().unwrap_or(path)
}

/// A file picked through the native dialog. Unlike project-relative paths it
/// is trusted as user intent, but canonicalized and kept out of system dirs.
pub fn checked_file(path: &Path) -> Result<PathBuf> {
    let file = path.canonicalize()?;
    if !file.is_file() {
        return Err(Error::Message("not a file".into()));
    }
    if system_file_dirs().iter().any(|dir| file.starts_with(dir)) {
        return Err(Error::UnsafeRoot(file));
    }
    Ok(file)
}

/// The home folder is a valid place for documents; only the OS's own tree is
/// off limits for files picked by the user.
fn system_file_dirs() -> Vec<PathBuf> {
    let mut dirs = system_dirs();
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        let home = canonical(PathBuf::from(home));
        dirs.retain(|dir| dir != &home && home.parent() != Some(dir.as_path()));
    }
    dirs
}

/// Where the pinned ONNX weights live. XDG on Linux, LocalAppData on Windows,
/// so a user-writable cache survives app updates.
pub fn models_dir() -> PathBuf {
    if let Some(data) = std::env::var_os("XDG_DATA_HOME").or_else(|| std::env::var_os("LOCALAPPDATA")) {
        return PathBuf::from(data).join("diffuse").join("models");
    }
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_default();
    home.join(".local").join("share").join("diffuse").join("models")
}

/// Resolve a frontend-supplied relative path inside `root`. Canonicalizes, so
/// `..`, absolute paths and symlinks out of the root are all refused.
pub fn resolve_in_root(root: &Path, rel: &str) -> Result<PathBuf> {
    let rel = Path::new(rel);
    if rel.is_absolute() || rel.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(Error::PathEscape(rel.display().to_string()));
    }
    let joined = root.join(rel);
    let resolved = joined.canonicalize()?;
    if !resolved.starts_with(root) {
        return Err(Error::PathEscape(rel.display().to_string()));
    }
    Ok(resolved)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_parent_and_absolute() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        std::fs::write(root.join("ok.txt"), "hi").unwrap();
        std::fs::write(dir.path().join("outside.txt"), "no").unwrap();

        assert!(resolve_in_root(&root, "ok.txt").is_ok());
        assert!(resolve_in_root(&root, "../outside.txt").is_err());
        assert!(resolve_in_root(&root, "/etc/passwd").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlink_out_of_root() {
        use std::os::unix::fs::symlink;
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("root");
        std::fs::create_dir(&root).unwrap();
        std::fs::write(dir.path().join("secret.txt"), "no").unwrap();
        symlink(dir.path().join("secret.txt"), root.join("link.txt")).unwrap();
        assert!(resolve_in_root(&root.canonicalize().unwrap(), "link.txt").is_err());
    }

    #[test]
    fn checked_file_accepts_a_document_and_refuses_a_system_file() {
        let dir = tempfile::tempdir().unwrap();
        let note = dir.path().join("note.md");
        std::fs::write(&note, "hi").unwrap();
        assert_eq!(checked_file(&note).unwrap(), note.canonicalize().unwrap());
        assert!(checked_file(std::path::Path::new("/etc/passwd")).is_err());
    }

    #[test]
    fn home_is_not_a_banned_directory_for_picked_files() {
        if let Some(home) = std::env::var_os("HOME") {
            let home = PathBuf::from(home);
            assert!(!system_file_dirs().contains(&home));
            assert!(!system_file_dirs().contains(&home.parent().unwrap().to_path_buf()));
        }
    }

    #[test]
    fn rejects_home_and_its_parent_as_root() {
        let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"));
        if let Some(home) = home {
            let home = PathBuf::from(home).canonicalize().unwrap();
            assert!(checked_root(&home).is_err());
            if let Some(parent) = home.parent() {
                assert!(checked_root(parent).is_err());
            }
        }
    }
}
