# Contributing to ephtokens

Thanks for wanting to contribute. Pull requests, bug reports, and new service presets are all welcome.

## Before You Start

- Read [Development Guide](docs/development.md) to set up your local Rust environment.
- Keep changes focused. If you're planning a larger architectural change, open an issue first so we can align on the approach.

## Workflow

1. Fork the repository and create a branch from `main`.
2. Make your changes and add unit or integration tests in `tests/` where appropriate.
3. Run the full local check suite before opening a PR:

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

4. Open a pull request against `main` with a clear description of what changed and why.

## Code Guidelines

- Never log raw upstream secrets or raw `eph_...` tokens in `tracing` output, errors, or SQLite.
- Use `SecretVault` in tests (`MemoryVault`) so CI and headless environments pass without a desktop keyring daemon.
- Keep `site/`, `docs/`, and `.github/` excluded from the published crate in `Cargo.toml`.

## License

By submitting a contribution, you agree that your work will be licensed under the **Apache License, Version 2.0** (see [LICENSE](LICENSE)).
