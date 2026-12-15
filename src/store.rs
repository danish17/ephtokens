use std::path::{Path, PathBuf};
use std::sync::Mutex;

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::policy::is_request_allowed;
use crate::presets::AuthType;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceRecord {
    pub name: String,
    pub display_name: Option<String>,
    pub description: Option<String>,
    pub tags: Vec<String>,
    pub upstream_url: String,
    pub auth_type: AuthType,
    pub auth_header: String,
    pub env_token_var: Option<String>,
    pub env_url_var: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenRecord {
    pub id: String,
    pub token_hash: String,
    pub service: String,
    pub allowed_methods: Vec<String>,
    pub allowed_paths: Vec<String>,
    pub max_requests: Option<i64>,
    pub request_count: i64,
    pub expires_at: DateTime<Utc>,
    pub revoked_at: Option<DateTime<Utc>>,
    pub label: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditDecision {
    Allow,
    DenyExpired,
    DenyRevoked,
    DenyQuota,
    DenyScope,
    DenyInvalid,
}

impl AuditDecision {
    pub fn as_str(&self) -> &'static str {
        match self {
            AuditDecision::Allow => "ALLOW",
            AuditDecision::DenyExpired => "DENY_EXPIRED",
            AuditDecision::DenyRevoked => "DENY_REVOKED",
            AuditDecision::DenyQuota => "DENY_QUOTA",
            AuditDecision::DenyScope => "DENY_SCOPE",
            AuditDecision::DenyInvalid => "DENY_INVALID",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct NewAuditEntry<'a> {
    pub token_id: Option<&'a str>,
    pub service: &'a str,
    pub method: &'a str,
    pub path: &'a str,
    pub decision: AuditDecision,
    pub upstream_status: Option<u16>,
    pub latency_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditLogRecord {
    pub id: i64,
    pub timestamp: DateTime<Utc>,
    pub token_id: Option<String>,
    pub service: String,
    pub method: String,
    pub path: String,
    pub decision: String,
    pub upstream_status: Option<u16>,
    pub latency_ms: i64,
}

#[derive(Debug)]
pub enum TokenCheckOutcome {
    Allowed {
        token_id: String,
        service: ServiceRecord,
    },
    Denied {
        token_id: Option<String>,
        decision: AuditDecision,
        reason: String,
    },
}

pub struct Store {
    conn: Mutex<Connection>,
}

impl Store {
    pub fn default_db_path() -> Result<PathBuf> {
        if let Ok(path) = std::env::var("EPH_DB_PATH") {
            return Ok(PathBuf::from(path));
        }
        let base = dirs::home_dir()
            .map(|h| h.join(".config"))
            .or_else(dirs::config_dir)
            .context("could not determine user config directory")?;
        Ok(base.join("ephtokens").join("state.db"))
    }

    pub fn open_default() -> Result<Self> {
        let path = Self::default_db_path()?;
        Self::open(&path)
    }

    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).with_context(|| {
                format!("failed to create state directory {}", parent.display())
            })?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700));
            }
        }
        let conn = Connection::open(path)
            .with_context(|| format!("failed to open SQLite database at {}", path.display()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
        }
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA journal_mode = WAL;
             PRAGMA busy_timeout = 5000;",
        )?;
        let store = Self {
            conn: Mutex::new(conn),
        };
        store.migrate()?;
        Ok(store)
    }

    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        let store = Self {
            conn: Mutex::new(conn),
        };
        store.migrate()?;
        Ok(store)
    }

    fn migrate(&self) -> Result<()> {
        let conn = self.conn.lock().expect("store lock poisoned");
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS services (
                name TEXT PRIMARY KEY,
                display_name TEXT,
                description TEXT,
                tags TEXT NOT NULL DEFAULT '[]',
                upstream_url TEXT NOT NULL,
                auth_type TEXT NOT NULL,
                auth_header TEXT NOT NULL,
                env_token_var TEXT,
                env_url_var TEXT,
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS tokens (
                id TEXT PRIMARY KEY,
                token_hash TEXT NOT NULL UNIQUE,
                service TEXT NOT NULL REFERENCES services(name) ON DELETE CASCADE,
                allowed_methods TEXT NOT NULL,
                allowed_paths TEXT NOT NULL,
                max_requests INTEGER,
                request_count INTEGER NOT NULL DEFAULT 0,
                expires_at TEXT NOT NULL,
                revoked_at TEXT,
                label TEXT,
                created_at TEXT NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_tokens_hash ON tokens(token_hash);
            CREATE INDEX IF NOT EXISTS idx_tokens_service ON tokens(service);

            CREATE TABLE IF NOT EXISTS audit_logs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                timestamp TEXT NOT NULL,
                token_id TEXT,
                service TEXT NOT NULL,
                method TEXT NOT NULL,
                path TEXT NOT NULL,
                decision TEXT NOT NULL,
                upstream_status INTEGER,
                latency_ms INTEGER NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_audit_timestamp ON audit_logs(timestamp DESC);",
        )?;
        // Backward-compatible column migrations for existing state.db files.
        for sql in [
            "ALTER TABLE services ADD COLUMN display_name TEXT",
            "ALTER TABLE services ADD COLUMN description TEXT",
            "ALTER TABLE services ADD COLUMN tags TEXT NOT NULL DEFAULT '[]'",
        ] {
            let _ = conn.execute(sql, []);
        }
        Ok(())
    }

    pub fn upsert_service(&self, svc: &ServiceRecord) -> Result<()> {
        let conn = self.conn.lock().expect("store lock poisoned");
        let tags_json = serde_json::to_string(&svc.tags)?;
        conn.execute(
            "INSERT INTO services (name, display_name, description, tags, upstream_url, auth_type, auth_header, env_token_var, env_url_var, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT(name) DO UPDATE SET
               display_name = excluded.display_name,
               description = excluded.description,
               tags = excluded.tags,
               upstream_url = excluded.upstream_url,
               auth_type = excluded.auth_type,
               auth_header = excluded.auth_header,
               env_token_var = excluded.env_token_var,
               env_url_var = excluded.env_url_var",
            params![
                svc.name,
                svc.display_name,
                svc.description,
                tags_json,
                svc.upstream_url,
                svc.auth_type.as_str(),
                svc.auth_header,
                svc.env_token_var,
                svc.env_url_var,
                svc.created_at.to_rfc3339(),
            ],
        )?;
        Ok(())
    }

    pub fn get_service(&self, name: &str) -> Result<Option<ServiceRecord>> {
        let conn = self.conn.lock().expect("store lock poisoned");
        Self::get_service_with_conn(&conn, name)
    }

    pub fn find_service_by_host(&self, host: &str) -> Result<Option<ServiceRecord>> {
        let target = host.to_ascii_lowercase();
        let services = self.list_services()?;
        for svc in services {
            if let Ok(parsed) = url::Url::parse(&svc.upstream_url)
                && let Some(svc_host) = parsed.host_str()
                && svc_host.eq_ignore_ascii_case(&target)
            {
                return Ok(Some(svc));
            }
        }
        Ok(None)
    }

    fn get_service_with_conn(conn: &Connection, name: &str) -> Result<Option<ServiceRecord>> {
        conn.query_row(
            "SELECT name, display_name, description, tags, upstream_url, auth_type, auth_header, env_token_var, env_url_var, created_at
             FROM services WHERE name = ?1",
            params![name],
            Self::map_service_row,
        )
        .optional()
        .map_err(Into::into)
    }

    fn map_service_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ServiceRecord> {
        let tags_str: String = row.get(3)?;
        let auth_str: String = row.get(5)?;
        let created_str: String = row.get(9)?;
        Ok(ServiceRecord {
            name: row.get(0)?,
            display_name: row.get(1)?,
            description: row.get(2)?,
            tags: serde_json::from_str(&tags_str).unwrap_or_default(),
            upstream_url: row.get(4)?,
            auth_type: AuthType::parse(&auth_str).unwrap_or(AuthType::Bearer),
            auth_header: row.get(6)?,
            env_token_var: row.get(7)?,
            env_url_var: row.get(8)?,
            created_at: DateTime::parse_from_rfc3339(&created_str)
                .map(|dt| dt.with_timezone(&Utc))
                .unwrap_or_else(|_| Utc::now()),
        })
    }

    pub fn list_services(&self) -> Result<Vec<ServiceRecord>> {
        let conn = self.conn.lock().expect("store lock poisoned");
        let mut stmt = conn.prepare(
            "SELECT name, display_name, description, tags, upstream_url, auth_type, auth_header, env_token_var, env_url_var, created_at
             FROM services ORDER BY name ASC",
        )?;
        let rows = stmt.query_map([], Self::map_service_row)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn remove_service(&self, name: &str) -> Result<bool> {
        let conn = self.conn.lock().expect("store lock poisoned");
        let affected = conn.execute("DELETE FROM services WHERE name = ?1", params![name])?;
        Ok(affected > 0)
    }

    pub fn insert_token(&self, tok: &TokenRecord) -> Result<()> {
        let conn = self.conn.lock().expect("store lock poisoned");
        let methods_json = serde_json::to_string(&tok.allowed_methods)?;
        let paths_json = serde_json::to_string(&tok.allowed_paths)?;
        conn.execute(
            "INSERT INTO tokens (id, token_hash, service, allowed_methods, allowed_paths, max_requests, request_count, expires_at, revoked_at, label, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                tok.id,
                tok.token_hash,
                tok.service,
                methods_json,
                paths_json,
                tok.max_requests,
                tok.request_count,
                tok.expires_at.to_rfc3339(),
                tok.revoked_at.map(|dt| dt.to_rfc3339()),
                tok.label,
                tok.created_at.to_rfc3339(),
            ],
        )?;
        Ok(())
    }

    pub fn list_tokens(&self, service_filter: Option<&str>) -> Result<Vec<TokenRecord>> {
        let conn = self.conn.lock().expect("store lock poisoned");
        let query = if service_filter.is_some() {
            "SELECT id, token_hash, service, allowed_methods, allowed_paths, max_requests, request_count, expires_at, revoked_at, label, created_at
             FROM tokens WHERE service = ?1 ORDER BY created_at DESC"
        } else {
            "SELECT id, token_hash, service, allowed_methods, allowed_paths, max_requests, request_count, expires_at, revoked_at, label, created_at
             FROM tokens ORDER BY created_at DESC"
        };
        let mut stmt = conn.prepare(query)?;
        let mapper = |row: &rusqlite::Row<'_>| -> rusqlite::Result<TokenRecord> {
            let methods_str: String = row.get(3)?;
            let paths_str: String = row.get(4)?;
            let expires_str: String = row.get(7)?;
            let revoked_str: Option<String> = row.get(8)?;
            let created_str: String = row.get(10)?;
            Ok(TokenRecord {
                id: row.get(0)?,
                token_hash: row.get(1)?,
                service: row.get(2)?,
                allowed_methods: serde_json::from_str(&methods_str).unwrap_or_default(),
                allowed_paths: serde_json::from_str(&paths_str).unwrap_or_default(),
                max_requests: row.get(5)?,
                request_count: row.get(6)?,
                expires_at: DateTime::parse_from_rfc3339(&expires_str)
                    .map(|dt| dt.with_timezone(&Utc))
                    .unwrap_or_else(|_| Utc::now()),
                revoked_at: revoked_str.and_then(|s| {
                    DateTime::parse_from_rfc3339(&s)
                        .map(|dt| dt.with_timezone(&Utc))
                        .ok()
                }),
                label: row.get(9)?,
                created_at: DateTime::parse_from_rfc3339(&created_str)
                    .map(|dt| dt.with_timezone(&Utc))
                    .unwrap_or_else(|_| Utc::now()),
            })
        };

        let mut out = Vec::new();
        if let Some(svc) = service_filter {
            for r in stmt.query_map(params![svc], mapper)? {
                out.push(r?);
            }
        } else {
            for r in stmt.query_map([], mapper)? {
                out.push(r?);
            }
        }
        Ok(out)
    }

    pub fn revoke_token(&self, id: &str) -> Result<bool> {
        let conn = self.conn.lock().expect("store lock poisoned");
        let now = Utc::now().to_rfc3339();
        let affected = conn.execute(
            "UPDATE tokens SET revoked_at = ?1 WHERE id = ?2 AND revoked_at IS NULL",
            params![now, id],
        )?;
        Ok(affected > 0)
    }

    pub fn revoke_by_service(&self, service: &str) -> Result<usize> {
        let conn = self.conn.lock().expect("store lock poisoned");
        let now = Utc::now().to_rfc3339();
        let affected = conn.execute(
            "UPDATE tokens SET revoked_at = ?1 WHERE service = ?2 AND revoked_at IS NULL",
            params![now, service],
        )?;
        Ok(affected)
    }

    pub fn revoke_all(&self) -> Result<usize> {
        let conn = self.conn.lock().expect("store lock poisoned");
        let now = Utc::now().to_rfc3339();
        let affected = conn.execute(
            "UPDATE tokens SET revoked_at = ?1 WHERE revoked_at IS NULL",
            params![now],
        )?;
        Ok(affected)
    }

    pub fn validate_and_consume_token(
        &self,
        token_hash: &str,
        service_name: &str,
        method: &str,
        normalized_path: &str,
    ) -> Result<TokenCheckOutcome> {
        let conn = self.conn.lock().expect("store lock poisoned");
        let tok: Option<TokenRecord> = conn
            .query_row(
                "SELECT id, token_hash, service, allowed_methods, allowed_paths, max_requests, request_count, expires_at, revoked_at, label, created_at
                 FROM tokens WHERE token_hash = ?1",
                params![token_hash],
                |row| {
                    let methods_str: String = row.get(3)?;
                    let paths_str: String = row.get(4)?;
                    let expires_str: String = row.get(7)?;
                    let revoked_str: Option<String> = row.get(8)?;
                    let created_str: String = row.get(10)?;
                    Ok(TokenRecord {
                        id: row.get(0)?,
                        token_hash: row.get(1)?,
                        service: row.get(2)?,
                        allowed_methods: serde_json::from_str(&methods_str).unwrap_or_default(),
                        allowed_paths: serde_json::from_str(&paths_str).unwrap_or_default(),
                        max_requests: row.get(5)?,
                        request_count: row.get(6)?,
                        expires_at: DateTime::parse_from_rfc3339(&expires_str)
                            .map(|dt| dt.with_timezone(&Utc))
                            .unwrap_or_else(|_| Utc::now()),
                        revoked_at: revoked_str.and_then(|s| {
                            DateTime::parse_from_rfc3339(&s)
                                .map(|dt| dt.with_timezone(&Utc))
                                .ok()
                        }),
                        label: row.get(9)?,
                        created_at: DateTime::parse_from_rfc3339(&created_str)
                            .map(|dt| dt.with_timezone(&Utc))
                            .unwrap_or_else(|_| Utc::now()),
                    })
                },
            )
            .optional()?;

        let Some(tok) = tok else {
            return Ok(TokenCheckOutcome::Denied {
                token_id: None,
                decision: AuditDecision::DenyInvalid,
                reason: "invalid or unknown ephemeral token".to_string(),
            });
        };

        if tok.service != service_name {
            return Ok(TokenCheckOutcome::Denied {
                token_id: Some(tok.id),
                decision: AuditDecision::DenyScope,
                reason: format!("token is not valid for service '{service_name}'"),
            });
        }

        if tok.revoked_at.is_some() {
            return Ok(TokenCheckOutcome::Denied {
                token_id: Some(tok.id),
                decision: AuditDecision::DenyRevoked,
                reason: "ephemeral token has been revoked".to_string(),
            });
        }

        if Utc::now() >= tok.expires_at {
            return Ok(TokenCheckOutcome::Denied {
                token_id: Some(tok.id),
                decision: AuditDecision::DenyExpired,
                reason: "ephemeral token has expired".to_string(),
            });
        }

        if !is_request_allowed(
            &tok.allowed_methods,
            &tok.allowed_paths,
            method,
            normalized_path,
        ) {
            return Ok(TokenCheckOutcome::Denied {
                token_id: Some(tok.id),
                decision: AuditDecision::DenyScope,
                reason: format!("request '{method} {normalized_path}' is outside token scope"),
            });
        }

        if let Some(max) = tok.max_requests
            && tok.request_count >= max
        {
            return Ok(TokenCheckOutcome::Denied {
                token_id: Some(tok.id),
                decision: AuditDecision::DenyQuota,
                reason: format!("token max_requests quota ({max}) exhausted"),
            });
        }

        let updated = conn.execute(
            "UPDATE tokens
             SET request_count = request_count + 1
             WHERE id = ?1 AND revoked_at IS NULL AND (max_requests IS NULL OR request_count < max_requests)",
            params![tok.id],
        )?;

        if updated == 0 {
            return Ok(TokenCheckOutcome::Denied {
                token_id: Some(tok.id),
                decision: AuditDecision::DenyQuota,
                reason: "token quota exhausted or token revoked concurrently".to_string(),
            });
        }

        let Some(service) = Self::get_service_with_conn(&conn, service_name)? else {
            return Ok(TokenCheckOutcome::Denied {
                token_id: Some(tok.id),
                decision: AuditDecision::DenyInvalid,
                reason: format!("service '{service_name}' not found"),
            });
        };

        Ok(TokenCheckOutcome::Allowed {
            token_id: tok.id,
            service,
        })
    }

    pub fn record_audit(&self, entry: &NewAuditEntry<'_>) -> Result<()> {
        let conn = self.conn.lock().expect("store lock poisoned");
        conn.execute(
            "INSERT INTO audit_logs (timestamp, token_id, service, method, path, decision, upstream_status, latency_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                Utc::now().to_rfc3339(),
                entry.token_id,
                entry.service,
                entry.method,
                entry.path,
                entry.decision.as_str(),
                entry.upstream_status.map(i64::from),
                entry.latency_ms,
            ],
        )?;
        Ok(())
    }

    pub fn list_audit_logs(
        &self,
        limit: usize,
        service_filter: Option<&str>,
    ) -> Result<Vec<AuditLogRecord>> {
        let conn = self.conn.lock().expect("store lock poisoned");
        let query = if service_filter.is_some() {
            "SELECT id, timestamp, token_id, service, method, path, decision, upstream_status, latency_ms
             FROM audit_logs WHERE service = ?1 ORDER BY id DESC LIMIT ?2"
        } else {
            "SELECT id, timestamp, token_id, service, method, path, decision, upstream_status, latency_ms
             FROM audit_logs ORDER BY id DESC LIMIT ?1"
        };
        let mut stmt = conn.prepare(query)?;
        let mapper = |row: &rusqlite::Row<'_>| -> rusqlite::Result<AuditLogRecord> {
            let ts_str: String = row.get(1)?;
            let status: Option<i64> = row.get(7)?;
            Ok(AuditLogRecord {
                id: row.get(0)?,
                timestamp: DateTime::parse_from_rfc3339(&ts_str)
                    .map(|dt| dt.with_timezone(&Utc))
                    .unwrap_or_else(|_| Utc::now()),
                token_id: row.get(2)?,
                service: row.get(3)?,
                method: row.get(4)?,
                path: row.get(5)?,
                decision: row.get(6)?,
                upstream_status: status.and_then(|s| u16::try_from(s).ok()),
                latency_ms: row.get(8)?,
            })
        };

        let mut out = Vec::new();
        if let Some(svc) = service_filter {
            for r in stmt.query_map(params![svc, limit as i64], mapper)? {
                out.push(r?);
            }
        } else {
            for r in stmt.query_map(params![limit as i64], mapper)? {
                out.push(r?);
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn service_metadata_display_name_tags_description_roundtrip() {
        let store = Store::open_in_memory().unwrap();
        store
            .upsert_service(&ServiceRecord {
                name: "github".to_string(),
                display_name: Some("Work GitHub".to_string()),
                description: Some("Read-only PAT for PR reviews".to_string()),
                tags: vec!["work".to_string(), "prod".to_string()],
                upstream_url: "https://api.github.com".to_string(),
                auth_type: AuthType::Bearer,
                auth_header: "Authorization".to_string(),
                env_token_var: Some("GITHUB_TOKEN".to_string()),
                env_url_var: Some("GITHUB_API_URL".to_string()),
                created_at: Utc::now(),
            })
            .unwrap();

        let loaded = store.get_service("github").unwrap().unwrap();
        assert_eq!(loaded.display_name.as_deref(), Some("Work GitHub"));
        assert_eq!(
            loaded.description.as_deref(),
            Some("Read-only PAT for PR reviews")
        );
        assert_eq!(loaded.tags, vec!["work", "prod"]);
    }
}
