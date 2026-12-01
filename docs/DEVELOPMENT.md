# macOS development setup

The first target is an Apple Silicon Mac with 8 GB unified memory. The first milestone should not require a local model, avatar runtime, database or voice model.

## Prerequisites

- macOS and Xcode Command Line Tools.
- Git and GitHub CLI (`gh`) for publishing.
- Node.js 22 or later.
- pnpm 10 or later.
- Rust stable toolchain (`rustc` and `cargo`).
- Goose CLI installed and configured separately.

Check the environment:

```bash
xcode-select -p
git --version
gh --version
node --version
pnpm --version
rustc --version
cargo --version
goose --version
```

If Command Line Tools are missing:

```bash
xcode-select --install
```

Install a Rust stable toolchain using [rustup](https://rustup.rs/) if missing. Install pnpm using Corepack or the official pnpm installation instructions. Install only missing tools; do not reinstall Goose or overwrite its existing configuration just for Miyori.

## Start the app

From the repository root, run the macOS bootstrap helper:

```bash
./scripts/dev-mac.sh
```

It checks the Node/pnpm/Rust prerequisites, installs frontend dependencies, creates `src-tauri/Cargo.lock` if needed, discovers Goose on `PATH`, and starts Tauri. It does not install software globally or modify your Goose configuration. To run the steps manually: 

```bash
pnpm install
cargo generate-lockfile --manifest-path src-tauri/Cargo.toml
pnpm tauri dev
```

`pnpm install` installs the local Tauri CLI and creates `pnpm-lock.yaml`. Commit it before relying on reproducible CI installs. Generate the Rust lockfile with `cargo generate-lockfile --manifest-path src-tauri/Cargo.toml` before publishing the initial repository. The first Tauri build compiles Rust dependencies and may take a while.

## Configure Goose

Install Goose using its [official repository and installation guide](https://github.com/aaif-goose/goose). Configure a provider with Goose's own setup command. Confirm the CLI works:

```bash
goose --version
```

Miyori checks `GOOSE_BINARY`, the current process `PATH`, `~/.local/bin/goose`, `~/.cargo/bin/goose`, `/opt/homebrew/bin/goose`, and `/usr/local/bin/goose`. macOS GUI apps often inherit a shorter PATH than Terminal. If Goose is installed elsewhere, set `GOOSE_BINARY` to the absolute executable path before launching Miyori.

`goose acp` is a long-running stdio protocol process, not an interactive shell. Miyori launches it itself. Do not type chat prompts into the raw ACP process and assume they are terminal commands.

## Current milestone behavior

1. Confirm Goose is detected in the left sidebar.
2. Select a working folder.
3. Send a short test prompt.
4. Watch streamed assistant text.
5. Stop the request to exercise ACP cancellation.

The current scaffold launches a new Goose process and new ACP session for each prompt. Permission requests are cancelled. The frontend reports this because the explicit approval surface is not implemented yet.

## Commands

Frontend:

```bash
pnpm test
pnpm build
```

Rust:

```bash
cd src-tauri
cargo fmt --check
cargo test
cargo clippy --all-targets --all-features -- -D warnings
```

Native app:

```bash
cd ..
pnpm tauri dev
```

## Debugging

- If Goose is not detected, run `which goose` in Terminal and use that absolute path as `GOOSE_BINARY`.
- If Goose starts in Terminal but not from Miyori, check the GUI app's environment and the configured executable path.
- Keep the selected workspace narrow. Goose tools run under the permissions/configuration of the Goose process; the folder selection is a session working directory, not a complete operating-system sandbox.
- Never put provider keys in source code, frontend state, logs, screenshots, or Git commits.

## Hardware constraints

Use hosted inference or an existing configured provider for early tests. Do not require a local model to validate the ACP/UI integration. Keep Live2D/VRM optional and measure memory before enabling them by default.
