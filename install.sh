#!/bin/sh
# Miyori one-command installer.
#
# Downloads an official GitHub release, verifies its SHA-256 checksum, and
# installs it without administrator privileges:
#
#   ~/.local/bin/miyori            -> symlink
#   ~/.local/share/miyori/bin      -> real binary
#   ~/.local/share/miyori/dist     -> browser application
#
# Re-run this script to update. Delete both folders to uninstall.
# Pin a version with MIYORI_VERSION=0.2.0 (leading v optional).
#
# The checksum is published next to the archive by the same release, so it
# proves integrity against corruption/mirroring mistakes, not authenticity
# against a compromised release account.
#
# The script never installs a release that does not exist. If no release is
# published yet it prints build-from-source instructions instead.

set -eu

REPO="ghostfacethegreat/miyori-ai"
INSTALL_BIN="${MIYORI_INSTALL_DIR:-$HOME/.local/bin}"
SHARE_DIR="${MIYORI_SHARE_DIR:-$HOME/.local/share/miyori}"

say() { printf '%s\n' "$*"; }
fail() { printf 'error: %s\n' "$*" >&2; exit 1; }

need() {
  command -v "$1" >/dev/null 2>&1 || fail "This installer needs '$1' on your PATH."
}

need curl
need tar
need uname
need sed
need head

OS="$(uname -s)"
ARCH="$(uname -m)"
case "$OS" in
  Darwin) PLATFORM="apple-darwin" ;;
  Linux) PLATFORM="unknown-linux-gnu" ;;
  *) PLATFORM="" ;;
esac
case "$ARCH" in
  arm64|aarch64) ARCH_NAME="aarch64" ;;
  x86_64|amd64) ARCH_NAME="x86_64" ;;
  *) ARCH_NAME="" ;;
esac

if [ -z "$PLATFORM" ] || [ -z "$ARCH_NAME" ]; then
  say "Miyori does not publish a prebuilt binary for $OS/$ARCH yet."
  say "Build from source instead:"
  say "  git clone https://github.com/$REPO.git"
  say "  cd miyori-ai && pnpm install && pnpm build"
  say "  cargo install --path src-tauri --bin miyori"
  exit 1
fi

if [ -n "${MIYORI_VERSION:-}" ]; then
  TAG="$MIYORI_VERSION"
  case "$TAG" in
    v*) ;;
    *) TAG="v$TAG" ;;
  esac
  say "Installing Miyori $TAG (pinned with MIYORI_VERSION)…"
else
  say "Checking the latest Miyori release…"
  API="https://api.github.com/repos/$REPO/releases/latest"
  RELEASE_JSON="$(curl -fsSL -H 'User-Agent: miyori-installer' "$API" 2>/dev/null || true)"
  TAG="$(printf '%s' "$RELEASE_JSON" | sed -n 's/.*"tag_name": *"\([^"]*\)".*/\1/p' | head -n 1)"
fi
if [ -z "$TAG" ]; then
  say "No Miyori release has been published yet, so there is nothing safe to download."
  say "Build from source instead:"
  say "  git clone https://github.com/$REPO.git"
  say "  cd miyori-ai && pnpm install && pnpm build"
  say "  cargo install --path src-tauri --bin miyori"
  exit 1
fi

NAME="miyori-${TAG}-${ARCH_NAME}-${PLATFORM}"
URL="https://github.com/$REPO/releases/download/$TAG/${NAME}.tar.gz"
CHECKSUM_URL="${URL}.sha256"

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

say "Downloading $TAG for $ARCH_NAME-${PLATFORM}…"
curl -fL --retry 3 -o "$TMP/miyori.tar.gz" "$URL" || fail "That release does not include this platform: $URL"
curl -fL --retry 3 -o "$TMP/miyori.tar.gz.sha256" "$CHECKSUM_URL" || fail "The release checksum is unavailable."

say "Verifying the checksum…"
EXPECTED="$(sed -n '1s/ .*//p' "$TMP/miyori.tar.gz.sha256")"
if command -v shasum >/dev/null 2>&1; then
  ACTUAL="$(shasum -a 256 "$TMP/miyori.tar.gz" | sed -n '1s/ .*//p')"
elif command -v sha256sum >/dev/null 2>&1; then
  ACTUAL="$(sha256sum "$TMP/miyori.tar.gz" | sed -n '1s/ .*//p')"
else
  fail "No SHA-256 tool (shasum or sha256sum) is available."
fi
[ -n "$EXPECTED" ] && [ "$EXPECTED" = "$ACTUAL" ] || fail "Checksum verification failed. Nothing was installed."

tar -xzf "$TMP/miyori.tar.gz" -C "$TMP"
SRC="$TMP/$NAME"
[ -d "$SRC" ] || fail "The release archive had an unexpected layout."
# Verify the archive is complete before touching any existing install.
[ -f "$SRC/bin/miyori" ] || fail "The release archive is missing the miyori binary. Nothing was installed."
[ -f "$SRC/dist/index.html" ] || fail "The release archive is missing the browser app. Nothing was installed."

mkdir -p "$INSTALL_BIN" "$SHARE_DIR"
rm -rf "$SHARE_DIR/bin" "$SHARE_DIR/dist"
cp -R "$SRC/bin" "$SHARE_DIR/bin"
cp -R "$SRC/dist" "$SHARE_DIR/dist"
chmod +x "$SHARE_DIR/bin/miyori"
ln -sfn "$SHARE_DIR/bin/miyori" "$INSTALL_BIN/miyori"

say ""
say "Installed Miyori $TAG"
say "  $INSTALL_BIN/miyori"
case ":$PATH:" in
  *":$INSTALL_BIN:"*) ;;
  *)
    say ""
    say "Add $INSTALL_BIN to your PATH, for example:"
    say "  echo 'export PATH=\"$INSTALL_BIN:\$PATH\"' >> ~/.zshrc"
    ;;
esac
say ""
say "Next:"
say "  miyori doctor"
say "  miyori start"
