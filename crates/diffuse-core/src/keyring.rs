use crate::error::{Error, Result};

const SERVICE: &str = "diffuse";

fn entry(name: &str) -> Result<keyring::Entry> {
    keyring::Entry::new(SERVICE, name).map_err(|e| Error::Keyring(e.to_string()))
}

/// Writes a secret once. The app never reads it back into the frontend.
pub fn set_secret(name: &str, value: &str) -> Result<()> {
    entry(name)?
        .set_password(value)
        .map_err(|e| Error::Keyring(e.to_string()))
}

pub fn get_secret(name: &str) -> Result<Option<String>> {
    match entry(name)?.get_password() {
        Ok(secret) => Ok(Some(secret)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(Error::Keyring(e.to_string())),
    }
}

pub fn clear_secret(name: &str) -> Result<()> {
    match entry(name)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(Error::Keyring(e.to_string())),
    }
}

/// Lets the UI say "key stored" without ever sending the value back.
pub fn has_secret(name: &str) -> bool {
    matches!(get_secret(name), Ok(Some(_)))
}
