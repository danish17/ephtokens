use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OperatingMode {
    /// Loopback URL proxy (`http://127.0.0.1:<port>/p/<service>/*`) — zero CA required.
    #[default]
    Loopback,
    /// Transparent HTTPS CONNECT proxy (`HTTPS_PROXY=http://127.0.0.1:<port>`) with local Root CA.
    HttpsProxy,
}

impl OperatingMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            OperatingMode::Loopback => "loopback",
            OperatingMode::HttpsProxy => "https-proxy",
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            OperatingMode::Loopback => {
                "Loopback URL Proxy (zero CA, injects *_BASE_URL + eph_ tokens)"
            }
            OperatingMode::HttpsProxy => {
                "Transparent HTTPS Proxy (local CA + HTTPS_PROXY, no base-URL overrides needed)"
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default)]
    pub mode: OperatingMode,
    #[serde(default = "default_port")]
    pub proxy_port: u16,
}

fn default_port() -> u16 {
    8787
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            mode: OperatingMode::Loopback,
            proxy_port: default_port(),
        }
    }
}

impl AppConfig {
    pub fn config_dir() -> Result<PathBuf> {
        if let Ok(path) = std::env::var("EPH_CONFIG_DIR") {
            return Ok(PathBuf::from(path));
        }
        let base = dirs::home_dir()
            .map(|h| h.join(".config"))
            .or_else(dirs::config_dir)
            .context("could not determine user config directory")?;
        Ok(base.join("ephtokens"))
    }

    pub fn config_path() -> Result<PathBuf> {
        Ok(Self::config_dir()?.join("config.toml"))
    }

    pub fn ca_dir() -> Result<PathBuf> {
        Ok(Self::config_dir()?.join("ca"))
    }

    pub fn load_default() -> Result<Self> {
        let path = Self::config_path()?;
        Self::load(&path)
    }

    pub fn load(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let raw = std::fs::read_to_string(path)
            .with_context(|| format!("failed reading config at {}", path.display()))?;
        let cfg: Self = toml::from_str(&raw)
            .with_context(|| format!("invalid TOML in config at {}", path.display()))?;
        Ok(cfg)
    }

    pub fn save_default(&self) -> Result<()> {
        let path = Self::config_path()?;
        self.save(&path)
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700));
            }
        }
        let rendered = toml::to_string_pretty(self)?;
        std::fs::write(path, rendered)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }
}
