#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

require_command() {
  local command_name="$1"
  local install_hint="$2"
  if ! command -v "$command_name" >/dev/null 2>&1; then
    echo "Missing required command: $command_name" >&2
    echo "$install_hint" >&2
    exit 1
  fi
}

require_command node "Install Node.js 22 or later: https://nodejs.org/"
require_command pnpm "Enable/install pnpm 10: https://pnpm.io/installation"
require_command cargo "Install the Rust stable toolchain: https://rustup.rs/"
require_command xcode-select "Install Xcode Command Line Tools with: xcode-select --install"
if ! xcode-select -p >/dev/null 2>&1; then
  echo "Xcode Command Line Tools are not configured. Run: xcode-select --install" >&2
  exit 1
fi

NODE_MAJOR="$(node -p 'Number(process.versions.node.split(".")[0])')"
if (( NODE_MAJOR < 22 )); then
  echo "Miyori requires Node.js 22 or later. Found: $(node --version)" >&2
  exit 1
fi

if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "This bootstrap script currently targets macOS." >&2
  exit 1
fi

if [[ ! -d "$ROOT/src-tauri" ]]; then
  echo "Run this script from the extracted Miyori repository." >&2
  exit 1
fi

echo "==> Installing JavaScript dependencies"
pnpm install

if [[ ! -f "$ROOT/src-tauri/Cargo.lock" ]]; then
  echo "==> Resolving Rust dependencies and creating Cargo.lock"
  cargo generate-lockfile --manifest-path "$ROOT/src-tauri/Cargo.toml"
fi

if [[ -z "${GOOSE_BINARY:-}" ]] && command -v goose >/dev/null 2>&1; then
  export GOOSE_BINARY="$(command -v goose)"
fi

if [[ -n "${GOOSE_BINARY:-}" ]]; then
  echo "==> Goose executable: $GOOSE_BINARY"
else
  echo "==> Goose was not found. Miyori will still launch, but chat will remain disconnected until Goose is installed."
fi

echo "==> Starting Miyori desktop development build"
exec pnpm tauri dev
