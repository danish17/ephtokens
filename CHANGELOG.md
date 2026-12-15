# Changelog

## [0.2.1] - 2026-12-15

- Added `eph proxy start`, `eph proxy stop`, and `eph proxy status` for background proxy lifecycle management (with foreground `eph proxy` preserved).
- Added `eph uninstall` with confirmation prompt and optional `--yes --purge` cleanup for `~/.config/ephtokens` and OS Keychain secrets.
- Removed unnecessary interactive prompts from bare `eph` (now prints help), `eph mint`, and `eph revoke`, keeping interactive wizards for `eph setup` and `eph service add`.
- Colorized `site/public/install.sh` with TTY-aware brand accents and geometric step indicators.
- Added CI, Crates.io, npm, and Apache-2.0 badges to `README.md` and updated CLI documentation.

## [0.2.0] - 2026-12-15

- Added `eph update` (`--check`, `--json`) with SHA-256 verification against GitHub Release `checksums.txt`.
- Sealed raw secret access inside `ephtokens`; public `SecretVault::get_secret` now returns masked values only.
- Added `display_name`, `tags`, and `description` metadata to services (`eph service add` / `eph service list`).
- Hardened proxy: blocked `CONNECT` to unregistered hosts (`403 DENY_UNREGISTERED_HOST`), stripped `Connection:`-nominated hop-by-hop headers, added upstream connect timeout, and enforced `0700`/`0600` permissions on Unix state files.
- Rebuilt `site/` with Next.js + Fumadocs (`/docs`, static Orama search), custom `ShaderBackground`, dark/light mode, favicons, `llms.txt`, `sitemap.xml`, `robots.txt`, JSON-LD schema, and security `_headers`.

## [0.1.0] - 2026-12-15

- Initial release of `ephtokens` (`eph`): OS Keychain secret vault (`KeyringVault` / `MemoryVault`), masked `get_secret`, SQLite metadata/audit store, `loopback` and `https-proxy` (`CONNECT` MITM) modes, `eph setup` interactive wizard, `eph run` auto-revocation, `site/` landing page + `install.sh`, `npm/` wrapper, and CI/CD workflows.
