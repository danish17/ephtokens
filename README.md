# ephtokens (`eph`)

[![CI](https://github.com/danish17/ephtokens/actions/workflows/ci.yml/badge.svg)](https://github.com/danish17/ephtokens/actions/workflows/ci.yml)
[![Crates.io](https://img.shields.io/crates/v/ephtokens.svg)](https://crates.io/crates/ephtokens)
[![npm](https://img.shields.io/npm/v/ephtokens.svg)](https://www.npmjs.com/package/ephtokens)
[![License](https://img.shields.io/badge/license-Apache--2.0-0063F3.svg)](LICENSE)

![ephtokens — Zero-leak API access for AI agents and MCP servers](site/public/og-image.png)

> Zero-leak API access for AI agents and MCP servers.

AI agents and local MCP servers love reading raw API keys (`ghp_...`, `sk_live_...`, `sk-ant-...`) straight out of `.env` or `mcp.json`. If a prompt injection or rogue tool reads your environment, that key is gone until you rotate it.

`ephtokens` fixes this locally without changing your upstream APIs:

1. Your real secrets live in the **OS Keychain** (macOS Keychain, Linux Secret Service, or Windows Credential Manager), never in plaintext files.
2. `eph` mints short-lived, scoped **`eph_...` tokens** with a TTL, optional request quota, and allowed HTTP method/path rules.
3. A local **loopback proxy** on `127.0.0.1` checks each request, swaps `eph_...` for the real secret in memory, and forwards it over HTTPS.
4. `eph run` wraps any agent, MCP server, or script and **revokes the token the moment the process exits**.

---

## Install

**Shell installer (macOS / Linux):**

```bash
curl -fsSL https://ephtokens.dev/install.sh | sh
```

**npm / npx (macOS / Linux / Windows):**

```bash
npm install -g ephtokens
# or run directly:
npx ephtokens setup
```

**Cargo (Rust):**

```bash
cargo install ephtokens
```

## Quickstart

Run the interactive setup wizard to pick a proxy mode and save your first API key:

```bash
eph setup
```

Then wrap any command with a scoped token:

```bash
eph run --grant github:GET:/repos/* --ttl 15m --max-requests 50 -- \
  sh -c 'curl -s -H "Authorization: Bearer $GITHUB_TOKEN" "$GITHUB_API_URL/repos/octocat/Hello-World"'
```

`eph run` spins up an in-process proxy on `127.0.0.1`, injects `GITHUB_TOKEN=eph_...` and `GITHUB_API_URL=http://127.0.0.1:<port>/p/github` into the child process, and revokes the token as soon as the command exits.

Check what happened in the audit log:

```bash
eph logs --limit 20
```

---

## Operating Modes

Pick your default mode in `eph setup` (saved to `~/.config/ephtokens/config.toml`), or override per command with `--mode`:

- **`loopback` (default):** Zero CA setup. Injects `*_BASE_URL` / `*_API_URL` env vars (works out of the box with Anthropic/Claude, OpenAI, Stripe, and MCP servers).
- **`https-proxy`:** Generates a local Root CA in `~/.config/ephtokens/ca/` and injects `HTTPS_PROXY`, `SSL_CERT_FILE`, `NODE_EXTRA_CA_CERTS`, and `REQUESTS_CA_BUNDLE` so tools with hardcoded URLs (`gh`, `git`, `curl`, Python, Go) work without changing base URLs.

---

## Common Commands

```bash
# Service & Keychain management
eph service add github --preset github
eph service add custom --url https://api.example.com --auth header --header X-API-Key
eph service list
eph service remove custom

# Standalone proxy (background daemon or foreground) + manual token minting
eph proxy start --port 8787
eph proxy status
eph proxy stop
eph proxy --port 8787  # foreground
eph mint github --ttl 15m --max-requests 50 --allow "GET:/repos/*,GET:/user"
eph tokens
eph revoke tok_8f3a1c2b
eph revoke --all

# Machine-readable JSON, self-update, uninstall & shell completions
eph tokens --json
eph update
eph uninstall
eph completions zsh > ~/.zfunc/_eph
```

Built-in presets: `github`, `stripe`, `openai`, `anthropic`, `linear`, `slack`.

---

## Security Model & Limits

- **Secrets at rest:** Upstream keys are stored only in the OS Keychain (`service="ephtokens"`, `account="svc:<name>"`) and zeroized in memory after use.
- **Tokens at rest:** SQLite (`~/.config/ephtokens/state.db`) stores only SHA-256 hashes of active `eph_...` tokens.
- **Path traversal protection:** Incoming paths are normalized (`.`, `..`, and `%2e%2e` segments resolved) before scope checks and before forwarding upstream.
- **Scope:** `ephtokens` keeps real credentials out of child environments and enforces method, path, TTL, and quota rules on loopback. Any process running as your local user that already holds an active `eph_...` token can still hit `127.0.0.1:<port>` until that token expires or is revoked.

---

## Documentation

- [Architecture](docs/architecture.md)
- [Development Guide](docs/development.md)
- [Deployment & Release](docs/deployment.md)
- [Contributing](CONTRIBUTING.md)

## Authors & License

Created by **Danish Shakeel** and **[Alesia](https://getalesia.com)** (`ephtokens.dev`).

Licensed under the Apache License, Version 2.0. See [LICENSE](LICENSE) and [NOTICE](NOTICE).
