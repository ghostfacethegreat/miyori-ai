#!/usr/bin/env bash
# Start the Miyori browser application in development.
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

NODE_MAJOR="$(node -p 'Number(process.versions.node.split(".")[0])')"
if (( NODE_MAJOR < 22 )); then
  echo "Miyori requires Node.js 22 or later. Found: $(node --version)" >&2
  exit 1
fi

if [[ ! -d "$ROOT/src-tauri" ]]; then
  echo "Run this script from the extracted Miyori repository." >&2
  exit 1
fi

echo "==> Installing JavaScript dependencies"
pnpm install

echo "==> Building the browser application"
pnpm build

if command -v ollama >/dev/null 2>&1; then
  echo "==> Ollama found; local chat will use the models you already installed."
else
  echo "==> Ollama was not found. Install it from https://ollama.com for free local chat,"
  echo "    or configure a model provider in Miyori's settings."
fi

echo "==> Starting the Miyori browser server"
exec cargo run --manifest-path "$ROOT/src-tauri/Cargo.toml" --bin miyori -- start
