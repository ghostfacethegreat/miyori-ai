<p align="center">
  <img src="docs/assets/miyori-banner.svg" alt="Miyori AI — Your companion. Your agents. Your world." width="100%">
</p>

<p align="center">
  <img src="docs/assets/miyori-mascot.webp" alt="Miyori's official anime mascot artwork" width="240">
</p>

<p align="center"><sub>Miyori's mascot and visual reference for the companion experience.</sub></p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-8f72ce.svg" alt="MIT license"></a>
  <img src="https://img.shields.io/badge/stage-pre--alpha-6c6282.svg" alt="Pre-alpha">
  <img src="https://img.shields.io/badge/target-macOS-77718b.svg" alt="macOS target">
  <img src="https://img.shields.io/badge/agent%20runtime-Goose-9c83d7.svg" alt="Goose agent runtime">
</p>

<p align="center">
  <strong>An open-source desktop home for a companion that can grow with you.</strong><br>
  Personalize the identity. Keep your sessions close. Let Goose handle the agent work.
</p>

---

## What is Miyori?

Miyori is a macOS-first AI companion desktop application built around the **Goose** agent runtime. It brings the companion experience, session workspace, and future character customization into one focused application, while Goose remains responsible for model execution, tools, and agent capabilities.

The goal is not to build another model provider or fork an agent framework. The goal is to make the experience around an agent feel personal, understandable, and yours.

**Miyori is in active pre-alpha development.** The current source includes a Goose ACP connection, persistent local sessions, streamed chat, activity events, and permission handling. A clean native build and real-provider smoke test on the target Apple Silicon Mac remain release gates. There are no stable release installers yet.

## The experience

The product is being built around three connected surfaces:

| Surface | What it should do |
|---|---|
| **Companion library** | Search, create, edit, delete, and export local companion profiles with identity, personality notes, tags, and optional avatar/voice references. |
| **Companion profile** | See the companion's identity, personality, avatar, voice, and configuration in one place. |
| **Conversation** | Use persistent sessions, readable agent activity, and explicit control over tool permissions. |

The local companion library and metadata editor are now implemented in the development branch. Profiles persist in Miyori's SQLite database and support JSON import/export. Applying personality notes to Goose, binding profiles to sessions, and rendering avatars or voice are separate integration steps.

## What is implemented in the current source

| Capability | Current state |
|---|---|
| Tauri 2 desktop shell | Implemented |
| React + TypeScript interface | Implemented |
| Rust backend and Goose executable discovery | Implemented |
| Stable ACP v1 connection through the official Rust SDK | Implemented |
| Reusable ACP connection and managed session state | Implemented in source |
| SQLite-backed local session and transcript storage | Implemented in source |
| Session creation, selection, listing, and closing | Implemented in source |
| Streamed assistant text and agent activity events | Implemented in source |
| Stop/cancel request path | Implemented in source |
| Permission decisions using options supplied by the agent | Implemented in source |
| Local companion library and metadata editor | Implemented in this development branch; CI verification pending |
| Companion profile JSON import/export and validation | Implemented in this development branch; CI verification pending |
| Apple Silicon clean-install and real-provider verification | Still required |
| Applying companion identity/personality to Goose sessions | Planned; supported ACP/session configuration mapping is not connected yet |
| VRM / Live2D renderer | Planned; licensing and runtime evaluation required |
| Voice, user-managed memory, and agent customization | Planned |

“Implemented in source” does not mean every platform and provider combination has been verified. See the [roadmap](docs/ROADMAP.md) for the exact remaining checks.

## Product principles

- **Companion-first, agent-capable.** Personality and presentation belong to Miyori; agent execution belongs to Goose.
- **Local-first where practical.** The current prototype does not require a Miyori-hosted account or cloud service. A selected cloud model provider still receives requests under that provider's own terms.
- **Customization should be inspectable.** Companion profiles and Miyori-owned memory should be editable, exportable, and deletable.
- **Permissions stay explicit.** Miyori must never auto-approve a tool request to make a demo feel smoother.
- **Assets keep their licenses.** Import only models, voices, fonts, and artwork you have the right to use.
- **Small vertical slices beat giant rewrites.** Stabilize one complete user journey before adding another subsystem.

## How it works

~~~mermaid
flowchart LR
  USER["You"] --> UI["Miyori desktop UI"]
  UI --> IPC["Tauri commands and events"]
  IPC --> RUST["Rust application backend"]
  RUST --> ACP["Stable ACP v1"]
  ACP --> GOOSE["Goose agent runtime"]
  GOOSE --> MODEL["Configured model provider"]
  GOOSE --> TOOLS["Tools and MCP extensions"]
  RUST <--> DB[("Local SQLite data")]
  GOOSE --> EVENTS["Assistant text, activity, permissions"]
  EVENTS --> UI
  UI --> PROFILE["Local companion profile library"]
  PROFILE -. future .-> AVATAR["VRM / Live2D renderer"]
~~~

**Ownership boundary**

- **Goose:** model/provider execution, agent loop, tool execution, MCP extensions, and Goose session semantics.
- **Miyori:** desktop lifecycle, interface, companion identity, profiles, user-facing settings, avatar presentation, and Miyori-owned memory.
- **ACP:** the supported protocol boundary between the two. Miyori should not depend on undocumented Goose internals or write directly into Goose's private data stores.

## Run Miyori on macOS

### Requirements

- macOS and Xcode Command Line Tools.
- Apple Silicon is the first verification target.
- Node.js 22 or later.
- pnpm 10 or later.
- Rust stable toolchain.
- Goose CLI installed and configured with a model provider.

Check the tools already installed:

~~~bash
xcode-select -p
node --version
pnpm --version
rustc --version
cargo --version
goose --version
~~~

### Start the desktop app

From the repository root:

~~~bash
./scripts/dev-mac.sh
~~~

The helper checks prerequisites, installs the project-local JavaScript dependencies, creates the Rust lockfile if it is missing, detects Goose, and starts the Tauri development app. It does **not** install Goose or replace your Goose provider configuration.

If Goose is installed outside your normal PATH, provide the absolute executable path:

~~~bash
GOOSE_BINARY="/absolute/path/to/goose" ./scripts/dev-mac.sh
~~~

You can also run the build steps manually:

~~~bash
pnpm install
cargo generate-lockfile --manifest-path src-tauri/Cargo.toml
pnpm tauri dev
~~~

The first native build compiles Rust dependencies and can take longer than later launches. If Goose is not installed, Miyori can still open, but agent chat will remain disconnected.

### First conversation

1. Confirm that the Goose status is available in the sidebar.
2. Create a session and choose a workspace folder.
3. Send a small prompt that does not need file or shell access.
4. Watch the assistant response stream into the conversation.
5. When Goose requests a tool permission, inspect the requested action and choose one of the options shown by the agent.
6. Use the stop control to exercise cancellation.

The selected workspace is a working directory, **not an operating-system sandbox**. Goose tools still run with the permissions of the Goose process.

## Development

Frontend checks:

~~~bash
pnpm test
pnpm build
~~~

Rust checks:

~~~bash
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --all-features -- -D warnings
~~~

Before opening a pull request, run the checks relevant to the files you changed and report the actual results. Do not claim a native smoke test unless the desktop app was built and exercised with a real Goose provider.

## Repository map

~~~text
miyori-ai/
├── .github/                 GitHub workflows and contribution templates
├── docs/
│   ├── assets/              Project documentation artwork
│   ├── ARCHITECTURE.md      Runtime and ownership boundaries
│   ├── DEVELOPMENT.md       macOS setup and debugging
│   └── ROADMAP.md           Milestones and verification gates
├── scripts/
│   └── dev-mac.sh           macOS development bootstrap
├── src/
│   ├── components/          Companion library and profile editor
│   ├── App.tsx              Main chat and session experience
│   ├── styles.css           Visual system and layout
│   └── lib/
│       ├── chat.ts          Session, transcript, activity, and permission helpers
│       └── types.ts         Frontend contracts
└── src-tauri/
    ├── migrations/          SQLite schema migrations
    └── src/
        ├── acp.rs           Goose discovery, ACP lifecycle, sessions, permissions, profile storage
        ├── db.rs            Local SQLite persistence
        └── lib.rs           Tauri commands and application setup
~~~

## Safety and privacy

- Never commit API keys, OAuth tokens, Goose configuration, local chat logs, or private memory.
- Do not silently choose the home directory as a workspace.
- Do not treat a selected workspace as a sandbox.
- Permission prompts are a user-control boundary, not a replacement for OS-level isolation.
- Permission requests time out and are cancelled rather than being approved by default.
- Do not bundle third-party character models, voice samples, or artwork without checking their license and redistribution terms.

## Roadmap

The next milestone is not a marketplace or a sprawling multi-agent system. It is a dependable, verified companion foundation, followed by one customizable companion profile and its avatar.

See [the development roadmap](docs/ROADMAP.md) for scope, exit criteria, and remaining verification work.

## Contributing

Start with [CONTRIBUTING.md](CONTRIBUTING.md), [AGENTS.md](AGENTS.md), and the [architecture guide](docs/ARCHITECTURE.md). Keep pull requests small, test behavior changes, and include genuine screenshots or recordings for UI changes when available.

## Credits

Miyori builds on the work of:

- [Goose](https://github.com/aaif-goose/goose) — agent runtime.
- [Agent Client Protocol Rust SDK](https://github.com/agentclientprotocol/rust-sdk) — ACP client.
- [Tauri](https://v2.tauri.app/) — desktop application framework.

Each upstream dependency and imported asset keeps its own license. Miyori's MIT license does not override third-party terms.
