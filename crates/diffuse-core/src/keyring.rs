use std::path::{Path, PathBuf};

use crate::error::{Error, Result};

const SERVICE: &str = "diffuse";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Store {
    Keyring,
    File,
}

fn entry(name: &str) -> std::result::Result<keyring::Entry, keyring::Error> {
    keyring::Entry::new(SERVICE, name)
}

fn fallback_path(dir: &Path, name: &str) -> PathBuf {
    dir.join(name)
}

fn unavailable(error: &keyring::Error) -> bool {
    matches!(
        error,
        keyring::Error::PlatformFailure(_) | keyring::Error::NoStorageAccess(_)
    )
}

#[cfg(unix)]
fn write_fallback(dir: &Path, name: &str, value: &str) -> Result<()> {
    use std::io::Write;
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(fallback_path(dir, name))?;
    // mode() only applies on create: fix a pre-existing file before writing.
    file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    // ponytail: in-place write; a crash mid-save means re-saving the key, move
    // to tmp+rename if partial keys become a support issue.
    file.write_all(value.as_bytes())?;
    Ok(())
}

#[cfg(not(unix))]
fn write_fallback(_dir: &Path, _name: &str, _value: &str) -> Result<()> {
    Err(Error::Message(
        "no protected-file fallback on this platform".into(),
    ))
}

#[cfg(unix)]
fn read_fallback(dir: &Path, name: &str) -> Result<Option<String>> {
    match std::fs::read_to_string(fallback_path(dir, name)) {
        Ok(value) if value.trim().is_empty() => Ok(None),
        Ok(value) => Ok(Some(value.trim().to_string())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

#[cfg(not(unix))]
fn read_fallback(_dir: &Path, _name: &str) -> Result<Option<String>> {
    Ok(None)
}

#[cfg(unix)]
fn remove_fallback(dir: &Path, name: &str) -> Result<()> {
    match std::fs::remove_file(fallback_path(dir, name)) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
    }
}

#[cfg(not(unix))]
fn remove_fallback(_dir: &Path, _name: &str) -> Result<()> {
    Ok(())
}

/// Writes a secret once. The app never reads it back into the frontend.
/// The OS keyring wins; the 0600 file is used only when the keyring is down.
pub fn set_secret(dir: &Path, name: &str, value: &str) -> Result<Store> {
    match entry(name).and_then(|entry| entry.set_password(value)) {
        Ok(()) => {
            // Drop a stale fallback so the keyring stays the single source.
            let _ = remove_fallback(dir, name);
            Ok(Store::Keyring)
        }
        Err(keyring_error) => {
            write_fallback(dir, name, value).map_err(|file_error| {
                Error::Message(format!(
                    "keyring unavailable ({keyring_error}); protected-file fallback failed: {file_error}"
                ))
            })?;
            Ok(Store::File)
        }
    }
}

pub fn get_secret(dir: &Path, name: &str) -> Result<Option<String>> {
    match entry(name).and_then(|entry| entry.get_password()) {
        Ok(secret) => Ok(Some(secret)),
        Err(keyring::Error::NoEntry) => read_fallback(dir, name),
        Err(keyring_error) => match read_fallback(dir, name)? {
            Some(secret) => Ok(Some(secret)),
            None => Err(Error::Keyring(keyring_error.to_string())),
        },
    }
}

pub fn clear_secret(dir: &Path, name: &str) -> Result<()> {
    let keyring_result = entry(name).and_then(|entry| entry.delete_credential());
    remove_fallback(dir, name)?;
    match keyring_result {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        // Keyring unreachable and the file is gone: nothing is readable.
        Err(error) if unavailable(&error) => Ok(()),
        Err(error) => Err(Error::Keyring(error.to_string())),
    }
}

/// Lets the UI say "key stored" without ever sending the value back.
pub fn has_secret(dir: &Path, name: &str) -> bool {
    matches!(get_secret(dir, name), Ok(Some(_)))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn fallback_file_is_owner_only_and_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        write_fallback(dir.path(), "provider-key", "sk-test").unwrap();
        let path = fallback_path(dir.path(), "provider-key");
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        assert_eq!(
            read_fallback(dir.path(), "provider-key").unwrap().as_deref(),
            Some("sk-test")
        );
        remove_fallback(dir.path(), "provider-key").unwrap();
        assert_eq!(read_fallback(dir.path(), "provider-key").unwrap(), None);
    }
}
