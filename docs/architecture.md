# Architecture

`ephtokens` is a single Rust crate providing both the `eph` CLI binary and a reusable library (`ephtokens`) for embedding into tools like [Alesia](https://getalesia.com).

## Request Flow

```text
Child Process (agent / MCP / script)
  │  Authorization: Bearer eph_...
  ▼
127.0.0.1:<port>  (proxy.rs)
  ├── Loopback route:  /p/<service>/*
  └── HTTPS CONNECT:   CONNECT <host>:443 -> TLS terminate (ca.rs) -> proxy_inner
        │
        ├─ 1. Normalize path (resolve ., .., %2e%2e)           [policy.rs]
        ├─ 2. Hash eph_... with SHA-256                        [token.rs]
        ├─ 3. Validate service, TTL, revocation, scope, quota  [store.rs]
        ├─ 4. Increment request_count atomically in SQLite     [store.rs]
        ├─ 5. Fetch real secret from OS Keychain               [vault.rs]
        ├─ 6. Strip eph_ headers, inject real upstream auth    [proxy.rs]
        ├─ 7. Stream request & response (incl. SSE) via rustls [proxy.rs]
        └─ 8. Record ALLOW / DENY_* in audit_logs              [store.rs]
```

## Storage Split

- **OS Keychain (`src/vault.rs`):** Holds real API keys under `service = "ephtokens"` and `account = "svc:<name>"`. Secrets are wrapped in `zeroize::Zeroizing<String>` when read.
- **SQLite (`~/.config/ephtokens/state.db`, `src/store.rs`):** Stores non-secret metadata in three tables:
  - `services`: `name`, `upstream_url`, `auth_type`, `auth_header`, `env_token_var`, `env_url_var`, `created_at`
  - `tokens`: `id`, `token_hash` (SHA-256), `service`, `allowed_methods`, `allowed_paths`, `max_requests`, `request_count`, `expires_at`, `revoked_at`, `label`, `created_at`
  - `audit_logs`: `id`, `timestamp`, `token_id`, `service`, `method`, `path`, `decision`, `upstream_status`, `latency_ms`
- **Config (`~/.config/ephtokens/config.toml`, `src/config.rs`):** Stores `mode` (`loopback` or `https-proxy`) and `proxy_port`.
- **Local CA (`~/.config/ephtokens/ca/`, `src/ca.rs`):** Created on demand when using `https-proxy` mode. Holds `ca-cert.pem` and `ca-key.pem` (`0600`) and signs per-host leaf certificates in memory.

## Using `ephtokens` as a Library

Other Rust applications (such as Alesia) can depend on `ephtokens` directly and wire `Store`, `SecretVault`, `LocalCa`, and `ProxyState` into their own runtime:

- `ephtokens::store::Store`
- `ephtokens::vault::{KeyringVault, MemoryVault, SecretVault}`
- `ephtokens::ca::LocalCa`
- `ephtokens::proxy::{ProxyState, bind_loopback, build_router, serve_proxy_with_connect}`
- `ephtokens::runner::{execute_run, RunConfig, ServiceGrant}`
