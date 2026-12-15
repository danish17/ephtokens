#!/usr/bin/env bash
set -euo pipefail

# Usage:
#   ./scripts/release.sh <version|patch|minor|major>
# Example:
#   ./scripts/release.sh 0.2.0
#   ./scripts/release.sh patch

if [[ $# -ne 1 ]]; then
  echo "Usage: $0 <version|patch|minor|major>" >&2
  exit 1
fi

ARG="$1"

if ! command -v gh >/dev/null 2>&1; then
  echo "error: GitHub CLI (gh) is required" >&2
  exit 1
fi

if [[ -n "$(git status --porcelain)" ]]; then
  echo "error: working tree is not clean; commit or stash changes first" >&2
  exit 1
fi

CURRENT_VERSION="$(grep '^version = ' Cargo.toml | head -n1 | sed -E 's/version = "(.*)"/\1/')"
IFS='.' read -r MAJOR MINOR PATCH <<< "$CURRENT_VERSION"

case "$ARG" in
  patch) NEW_VERSION="${MAJOR}.${MINOR}.$((PATCH + 1))" ;;
  minor) NEW_VERSION="${MAJOR}.$((MINOR + 1)).0" ;;
  major) NEW_VERSION="$((MAJOR + 1)).0.0" ;;
  *)
    if [[ ! "$ARG" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]]; then
      echo "error: invalid version '$ARG' (expected semver like 0.2.0 or patch|minor|major)" >&2
      exit 1
    fi
    NEW_VERSION="$ARG"
    ;;
esac

TAG="v${NEW_VERSION}"
BRANCH="release/${TAG}"
DATE="$(date +%Y-%m-%d)"

git fetch origin --tags

# Ensure staging branch exists on origin (seeded from main if missing).
if ! git show-ref --verify --quiet refs/remotes/origin/staging; then
  echo "Creating 'staging' branch from 'main'..."
  git push origin origin/main:refs/heads/staging
fi

git checkout -B "$BRANCH" origin/main

# Update Cargo.toml and npm/package.json versions.
perl -0777 -i -pe "s/^version = \"\Q${CURRENT_VERSION}\E\"/version = \"${NEW_VERSION}\"/m" Cargo.toml
node -e "const fs=require('fs');const p='npm/package.json';const j=JSON.parse(fs.readFileSync(p,'utf8'));j.version='${NEW_VERSION}';fs.writeFileSync(p,JSON.stringify(j,null,2)+'\n');"

# Refresh Cargo.lock
cargo check --quiet

# Build changelog entry from commits since last tag.
LAST_TAG="$(git describe --tags --abbrev=0 2>/dev/null || true)"
if [[ -n "$LAST_TAG" ]]; then
  NOTES="$(git log "${LAST_TAG}..HEAD" --pretty=format:"- %s (%h)" --no-merges)"
else
  NOTES="$(git log --pretty=format:"- %s (%h)" --no-merges)"
fi

if [[ -z "$NOTES" ]]; then
  NOTES="- Maintenance release"
fi

TMP_CHANGELOG="$(mktemp)"
{
  echo "## [${NEW_VERSION}] - ${DATE}"
  echo ""
  echo "$NOTES"
  echo ""
  if [[ -f CHANGELOG.md ]]; then
    tail -n +3 CHANGELOG.md
  fi
} > "$TMP_CHANGELOG"

{
  echo "# Changelog"
  echo ""
  cat "$TMP_CHANGELOG"
} > CHANGELOG.md
rm -f "$TMP_CHANGELOG"

git add Cargo.toml Cargo.lock npm/package.json CHANGELOG.md
git commit -m "chore(release): prepare ${TAG}"
git push -u origin "$BRANCH"

PR_BODY="$(cat <<EOF
## Release ${TAG}

${NOTES}

### Checklist
- [ ] CI checks pass on \`staging\`
- [ ] Merge \`staging\` -> \`main\` and push tag \`${TAG}\` to publish crates.io, GitHub Releases, and npm
EOF
)"

gh pr create \
  --base staging \
  --head "$BRANCH" \
  --title "chore(release): ${TAG}" \
  --body "$PR_BODY"
