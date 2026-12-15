use std::collections::HashMap;
use std::sync::RwLock;

use anyhow::{Context, Result};
use thiserror::Error;
use zeroize::Zeroizing;

const KEYRING_SERVICE: &str = "ephtokens";

#[derive(Debug, Error)]
pub enum VaultError {
    #[error("secret not found for service '{0}'")]
    NotFound(String),
    #[error("keychain error: {0}")]
    Backend(String),
}

mod sealed {
    use super::*;

    pub trait RawSecret {
        fn get_raw_secret(&self, service: &str) -> Result<Zeroizing<String>>;
    }
}

/// Mask a secret for safe display (e.g. `ghp_real_secret_123` -> `ghp_..._123`).
/// Short secrets (<= 8 chars) are fully masked as `****`.
pub fn mask_secret(secret: &str) -> String {
    let chars: Vec<char> = secret.chars().collect();
    if chars.len() <= 8 {
        return "****".to_string();
    }
    let prefix: String = chars[..4].iter().collect();
    let suffix: String = chars[chars.len() - 4..].iter().collect();
    format!("{prefix}...{suffix}")
}

#[allow(private_bounds)]
pub trait SecretVault: sealed::RawSecret + Send + Sync {
    fn set_secret(&self, service: &str, secret: &str) -> Result<()>;
    /// Returns a masked representation of the stored secret (never the raw value).
    fn get_secret(&self, service: &str) -> Result<String> {
        let raw = self.get_raw_secret(service)?;
        Ok(mask_secret(&raw))
    }
    fn delete_secret(&self, service: &str) -> Result<()>;
    fn has_secret(&self, service: &str) -> bool {
        self.get_raw_secret(service).is_ok()
    }
}

pub(crate) fn read_raw_secret(vault: &dyn SecretVault, service: &str) -> Result<Zeroizing<String>> {
    vault.get_raw_secret(service)
}

#[derive(Debug, Default)]
pub struct KeyringVault;

impl KeyringVault {
    fn entry(service: &str) -> Result<keyring::Entry> {
        let account = format!("svc:{service}");
        keyring::Entry::new(KEYRING_SERVICE, &account)
            .map_err(|e| VaultError::Backend(e.to_string()))
            .context("failed to open OS keychain entry")
    }
}

impl sealed::RawSecret for KeyringVault {
    fn get_raw_secret(&self, service: &str) -> Result<Zeroizing<String>> {
        let entry = Self::entry(service)?;
        match entry.get_password() {
            Ok(pw) => Ok(Zeroizing::new(pw)),
            Err(keyring::Error::NoEntry) => Err(VaultError::NotFound(service.to_string()).into()),
            Err(e) => Err(VaultError::Backend(e.to_string()).into()),
        }
    }
}

impl SecretVault for KeyringVault {
    fn set_secret(&self, service: &str, secret: &str) -> Result<()> {
        let entry = Self::entry(service)?;
        entry
            .set_password(secret)
            .map_err(|e| VaultError::Backend(e.to_string()))?;
        Ok(())
    }

    fn delete_secret(&self, service: &str) -> Result<()> {
        let entry = Self::entry(service)?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(VaultError::Backend(e.to_string()).into()),
        }
    }
}

#[derive(Debug, Default)]
pub struct MemoryVault {
    secrets: RwLock<HashMap<String, Zeroizing<String>>>,
}

impl MemoryVault {
    pub fn new() -> Self {
        Self::default()
    }
}

impl sealed::RawSecret for MemoryVault {
    fn get_raw_secret(&self, service: &str) -> Result<Zeroizing<String>> {
        let guard = self
            .secrets
            .read()
            .map_err(|_| VaultError::Backend("memory vault lock poisoned".to_string()))?;
        guard
            .get(service)
            .cloned()
            .ok_or_else(|| VaultError::NotFound(service.to_string()).into())
    }
}

impl SecretVault for MemoryVault {
    fn set_secret(&self, service: &str, secret: &str) -> Result<()> {
        let mut guard = self
            .secrets
            .write()
            .map_err(|_| VaultError::Backend("memory vault lock poisoned".to_string()))?;
        guard.insert(service.to_string(), Zeroizing::new(secret.to_string()));
        Ok(())
    }

    fn delete_secret(&self, service: &str) -> Result<()> {
        let mut guard = self
            .secrets
            .write()
            .map_err(|_| VaultError::Backend("memory vault lock poisoned".to_string()))?;
        guard.remove(service);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_secret_returns_masked_value() {
        let vault = MemoryVault::new();
        vault
            .set_secret("github", "ghp_real_secret_value_1234")
            .unwrap();
        assert_eq!(vault.get_secret("github").unwrap(), "ghp_...1234");

        vault.set_secret("short", "abc123").unwrap();
        assert_eq!(vault.get_secret("short").unwrap(), "****");
    }
}
