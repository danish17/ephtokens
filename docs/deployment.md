# Deployment & Release

This repo ships two independent artifacts via GitHub Actions:
1. The **`ephtokens` Rust crate** (published to crates.io)
2. The **`ephtokens.dev` marketing site** (deployed to Cloudflare Pages from `site/`)

## GitHub Actions Setup

Configure these repository secrets and variables in GitHub (`Settings -> Secrets and variables -> Actions`):

- **Secrets** (see `.github/secrets.example`):
  - `CARGO_REGISTRY_TOKEN` — crates.io API token for `cargo publish`
  - `CLOUDFLARE_API_TOKEN` — Cloudflare API token with **Cloudflare Pages: Edit** permission
  - `CLOUDFLARE_ACCOUNT_ID` — Cloudflare account ID
- **Variables** (see `.github/vars.example`):
  - `CLOUDFLARE_PAGES_PROJECT` — defaults to `ephtokens`

## Publishing a New Crate Release

Use the release script to bump `Cargo.toml` and `npm/package.json`, update `CHANGELOG.md`, and open a release PR against `staging`:

```bash
./scripts/release.sh patch   # or minor, major, or explicit e.g. 0.2.0
```

Once the PR is merged into `main`, tag and push the release:

```bash
git tag v0.2.0
git push origin v0.2.0
```

`.github/workflows/publish-crate.yml` runs `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, and `cargo publish`. You can also trigger it manually from the Actions tab (`workflow_dispatch`).

## Deploying `site/` to Cloudflare Pages (`ephtokens.dev`)

Any push to `main` that modifies `site/**` (including `site/wrangler.jsonc`) automatically triggers `.github/workflows/deploy-site.yml`, which runs:

```bash
wrangler pages deploy site --project-name=ephtokens
```

To deploy manually from your machine with Wrangler installed:

```bash
npx wrangler pages deploy site --project-name=ephtokens
```
