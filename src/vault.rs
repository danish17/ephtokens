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

pub trait SecretVault: Send + Sync {
    fn set_secret(&self, service: &str, secret: &str) -> Result<()>;
    fn get_secret(&self, service: &str) -> Result<Zeroizing<String>>;
    fn delete_secret(&self, service: &str) -> Result<()>;
    fn has_secret(&self, service: &str) -> bool {
        self.get_secret(service).is_ok()
    }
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

impl SecretVault for KeyringVault {
    fn set_secret(&self, service: &str, secret: &str) -> Result<()> {
        let entry = Self::entry(service)?;
        entry
            .set_password(secret)
            .map_err(|e| VaultError::Backend(e.to_string()))?;
        Ok(())
    }

    fn get_secret(&self, service: &str) -> Result<Zeroizing<String>> {
        let entry = Self::entry(service)?;
        match entry.get_password() {
            Ok(pw) => Ok(Zeroizing::new(pw)),
            Err(keyring::Error::NoEntry) => Err(VaultError::NotFound(service.to_string()).into()),
            Err(e) => Err(VaultError::Backend(e.to_string()).into()),
        }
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

impl SecretVault for MemoryVault {
    fn set_secret(&self, service: &str, secret: &str) -> Result<()> {
        let mut guard = self
            .secrets
            .write()
            .map_err(|_| VaultError::Backend("memory vault lock poisoned".to_string()))?;
        guard.insert(service.to_string(), Zeroizing::new(secret.to_string()));
        Ok(())
    }

    fn get_secret(&self, service: &str) -> Result<Zeroizing<String>> {
        let guard = self
            .secrets
            .read()
            .map_err(|_| VaultError::Backend("memory vault lock poisoned".to_string()))?;
        guard
            .get(service)
            .cloned()
            .ok_or_else(|| VaultError::NotFound(service.to_string()).into())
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
