# Miyori AI 🌸

**Your companion. Your agents. Your world.**

Miyori is an open-source desktop AI companion built around the Goose agent runtime. Miyori owns the companion experience, desktop interface, customization and avatar ecosystem. Goose owns agent execution, model providers, tools and agent sessions.

> **Current status:** initial desktop and ACP integration scaffold. The application source is present, but the first native build has not yet been verified on the target Mac. This is not a release-ready application.

## What exists in this starter

- Tauri 2 desktop shell with React and TypeScript.
- Miyori chat-first interface and local Goose connection status.
- Rust-side Goose executable detection, including common macOS install locations and `GOOSE_BINARY` override.
- Stable ACP v1 client using the official Rust SDK.
- Streamed assistant text and agent activity events.
- Workspace folder selection.
- Stop/cancel request path.
- Permission requests fail closed in this milestone. The UI reports them; approvals are not implemented yet.
- Basic frontend and Rust unit tests.

## Product boundary

- **Goose does the agent work.** Miyori launches `goose acp` and communicates through the documented Agent Client Protocol. We do not fork Goose or duplicate its model/tool runtime.
- **Miyori owns the experience.** Chat UI, companion identity, character profiles, avatar presentation and Miyori-specific settings belong here.
- **Local-first where practical.** No Miyori cloud service is required for the prototype. Cloud inference still sends data to the selected provider under that provider's terms.
- **Tools are privileged.** ACP permission requests are cancelled until the approval interface is implemented. Never auto-approve operations to make a demo look seamless.
- **No unlicensed bundled assets.** Users may import models and audio they have rights to use. Third-party licenses remain separate.

## Architecture

| Layer | Implementation | Responsibility |
|---|---|---|
| Desktop | Tauri 2 | Native app lifecycle and desktop APIs |
| Frontend | React + TypeScript + Vite | Chat and companion interface |
| Backend | Rust | Goose process discovery, ACP lifecycle and app commands |
| Agent runtime | Goose via stable ACP v1 | Models, tools, extensions and sessions |
| App events | Tauri events | Streamed text, updates and status |
| Avatar runtime | Not integrated yet | Future Live2D / VRM renderer adapters |
| App database | Not integrated yet | Future Miyori-owned profiles and memory |

See [Architecture](docs/ARCHITECTURE.md), [Development](docs/DEVELOPMENT.md) and [Roadmap](docs/ROADMAP.md).

## Prerequisites

- macOS with Xcode Command Line Tools.
- Node.js 22 or later.
- pnpm 10 or later.
- The project-local Tauri CLI (installed by `pnpm install`).
- Rust stable toolchain (`rustc` and `cargo`).
- Goose CLI installed and configured with a model provider.

Check the environment:

```bash
xcode-select -p
git --version
node --version
pnpm --version
rustc --version
cargo --version
goose --version
```

## Run Miyori locally

On macOS, the bootstrap script installs frontend dependencies, creates the Rust lockfile if needed, detects Goose on `PATH`, and starts the desktop app:

```bash
./scripts/dev-mac.sh
```

Or run the underlying commands manually:

```bash
pnpm install
cargo generate-lockfile --manifest-path src-tauri/Cargo.toml
pnpm tauri dev
```

The first `pnpm install` creates `pnpm-lock.yaml`. Commit that lockfile before publishing or opening CI. Tauri compiles the Rust desktop backend during the first launch, so the initial build can take longer than later builds.

In Miyori:

1. Confirm that the Goose status reads **Ready to connect**.
2. Choose a working folder that Goose should use as its session directory.
3. Send a short test prompt.
4. Observe streamed output in the chat.
5. Use the stop button to send an ACP cancellation notification.

The current prototype creates a fresh Goose process and ACP session for each prompt, so previous turns are not yet included in Goose context. Multi-turn session persistence is the next integration task. Permission requests are cancelled until the approval UI is implemented. The selected folder is a working directory, not an operating-system sandbox.

## Install or locate Goose

Miyori looks for `goose` on `PATH`, in common macOS install locations, and in `GOOSE_BINARY`. The override must be the absolute path to the native Goose executable, not a shell alias.

Install Goose using the [official installation instructions](https://github.com/aaif-goose/goose), then configure a provider using Goose's own setup flow. Miyori does not overwrite or manage your Goose credentials in this milestone.

## Development commands

```bash
pnpm test       # frontend unit tests
pnpm build      # TypeScript check and Vite production build
pnpm tauri dev  # native desktop development mode
```

Rust checks, on a machine with the Rust toolchain installed:

```bash
cd src-tauri
cargo fmt --check
cargo test
cargo clippy --all-targets --all-features -- -D warnings
```

## Repository layout

```text
.github/                 # GitHub templates and workflows
src/                     # React + TypeScript frontend
  components/             # shared UI components (grows as needed)
  lib/                    # frontend helpers and contracts
src-tauri/                # Tauri and Rust backend
  capabilities/           # frontend command/plugin permissions
  src/acp.rs              # Goose ACP integration
  src/lib.rs              # Tauri command registration and app state
tests/                   # frontend unit tests
docs/                    # architecture, development and roadmap
scripts/                 # repository utilities
AGENTS.md                 # coding-agent guardrails
```

## Upstream projects

- [Goose](https://github.com/aaif-goose/goose) — agent runtime. Miyori is an independent integration project, not an official Goose distribution.
- [Agent Client Protocol Rust SDK](https://github.com/agentclientprotocol/rust-sdk) — stable ACP v1 client implementation.
- [Tauri](https://v2.tauri.app/) — native desktop shell.

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md) before opening an issue or pull request. Keep contributions small, tested and tied to a clear milestone.
