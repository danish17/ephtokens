# Development Guide

## Prerequisites

- Rust toolchain (1.85+ / Edition 2024) with `rustfmt` and `clippy`
- On Linux: `libdbus-1-dev` and `pkg-config` for building (`sudo apt install libdbus-1-dev pkg-config`), plus a D-Bus Secret Service daemon (`gnome-keyring` or `kwallet`) for manual `KeyringVault` testing (automated tests use `MemoryVault`)

## Local Setup

```bash
git clone https://github.com/danishshakeel/ephtokens
cd ephtokens
cargo build
```

Run the local binary directly with Cargo:

```bash
cargo run -- --help
cargo run -- setup
```

## Environment Overrides for Local Testing

To avoid touching your real `~/.config/ephtokens/` state during development:

```bash
export EPH_CONFIG_DIR=/tmp/eph-dev-config
export EPH_DB_PATH=/tmp/eph-dev-config/state.db
```

## Checks & Tests

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

- **Unit tests** live in `src/policy.rs`.
- **Integration tests** live in `tests/e2e_proxy.rs` and spin up mock HTTP upstreams on `127.0.0.1` alongside `MemoryVault` and in-memory SQLite.

## Previewing the Website Locally

The marketing site in `site/` has no build step:

```bash
python3 -m http.server 8080 --directory site
```
