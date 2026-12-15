#!/bin/sh
set -eu

REPO="danish17/ephtokens"
INSTALL_DIR="${EPH_INSTALL_DIR:-$HOME/.local/bin}"

if [ -t 1 ] && [ -z "${NO_COLOR:-}" ]; then
  BOLD="$(printf '\033[1m')"
  DIM="$(printf '\033[2m')"
  GREEN="$(printf '\033[32m')"
  RED="$(printf '\033[31m')"
  YELLOW="$(printf '\033[33m')"
  RESET="$(printf '\033[0m')"
  case "${COLORTERM:-}" in
    truecolor|24bit) BRAND="$(printf '\033[38;2;0;99;243m')" ;;
    *) BRAND="$(printf '\033[94m')" ;;
  esac
else
  BOLD="" DIM="" GREEN="" RED="" YELLOW="" BRAND="" RESET=""
fi

step() {
  printf "  %s●%s  %s%-10s%s %s\n" "$BRAND" "$RESET" "$DIM" "$1" "$RESET" "$2"
}

die() {
  printf "  %s✗%s  %s%s%s\n" "$RED" "$RESET" "$RED" "$1" "$RESET" >&2
  exit 1
}

OS="$(uname -s)"
ARCH="$(uname -m)"

case "$OS" in
  Darwin)
    case "$ARCH" in
      arm64|aarch64) TARGET="aarch64-apple-darwin" ;;
      x86_64|amd64)  TARGET="x86_64-apple-darwin" ;;
      *) die "Unsupported macOS architecture: $ARCH" ;;
    esac
    ;;
  Linux)
    case "$ARCH" in
      x86_64|amd64)  TARGET="x86_64-unknown-linux-gnu" ;;
      arm64|aarch64) TARGET="aarch64-unknown-linux-gnu" ;;
      *) die "Unsupported Linux architecture: $ARCH" ;;
    esac
    ;;
  *)
    die "Unsupported OS '$OS'. Use 'npm i -g ephtokens' or 'cargo install ephtokens'."
    ;;
esac

ARCHIVE="ephtokens-${TARGET}.tar.gz"
if [ -n "${EPH_VERSION:-}" ]; then
  BASE_URL="https://github.com/${REPO}/releases/download/${EPH_VERSION}"
else
  BASE_URL="https://github.com/${REPO}/releases/latest/download"
fi

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

printf "\n  %s▲%s  %sephtokens%s %s— zero-leak API access for AI agents%s\n" \
  "$BRAND" "$RESET" "$BOLD" "$RESET" "$DIM" "$RESET"
printf "  %s│%s\n" "$DIM" "$RESET"

step "Platform" "$TARGET"
step "Download" "$ARCHIVE"

curl -fsSL "${BASE_URL}/${ARCHIVE}" -o "${TMP_DIR}/${ARCHIVE}" \
  || die "Failed to download ${ARCHIVE} from ${BASE_URL}"
curl -fsSL "${BASE_URL}/checksums.txt" -o "${TMP_DIR}/checksums.txt" \
  || die "Failed to download checksums.txt"

EXPECTED_SHA="$(grep " ${ARCHIVE}$" "${TMP_DIR}/checksums.txt" | awk '{print $1}')"
if [ -z "$EXPECTED_SHA" ]; then
  die "Checksum not found for ${ARCHIVE}"
fi

if command -v sha256sum >/dev/null 2>&1; then
  ACTUAL_SHA="$(sha256sum "${TMP_DIR}/${ARCHIVE}" | awk '{print $1}')"
elif command -v shasum >/dev/null 2>&1; then
  ACTUAL_SHA="$(shasum -a 256 "${TMP_DIR}/${ARCHIVE}" | awk '{print $1}')"
else
  die "Neither sha256sum nor shasum found"
fi

if [ "$EXPECTED_SHA" != "$ACTUAL_SHA" ]; then
  die "Checksum mismatch (expected $EXPECTED_SHA, got $ACTUAL_SHA)"
fi

step "Checksum" "${GREEN}sha256 verified${RESET}"

mkdir -p "$INSTALL_DIR"
tar -xzf "${TMP_DIR}/${ARCHIVE}" -C "$TMP_DIR"
install -m 0755 "${TMP_DIR}/eph" "${INSTALL_DIR}/eph"

printf "  %s│%s\n" "$DIM" "$RESET"
printf "  %s✓%s  %sLocation%s   %s\n" "$GREEN" "$RESET" "$DIM" "$RESET" "${INSTALL_DIR}/eph"

case ":${PATH}:" in
  *":${INSTALL_DIR}:"*) ;;
  *)
    printf "  %s!%s  %sPATH%s       %sAdd to your shell profile:%s export PATH=\"%s:\$PATH\"\n" \
      "$YELLOW" "$RESET" "$DIM" "$RESET" "$DIM" "$RESET" "$INSTALL_DIR"
    ;;
esac

printf "  %s└%s  %seph has been installed 🎉%s %s|%s run %s%seph setup%s\n\n" \
  "$DIM" "$RESET" "$BOLD" "$RESET" "$DIM" "$RESET" "$BRAND" "$BOLD" "$RESET"
