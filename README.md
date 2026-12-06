<p align="center">
  <img src="docs/assets/miyori-banner.svg" alt="Miyori AI — Your companion. Your agents. Your world." width="100%">
</p>

<p align="center">
  <img src="docs/assets/miyori-badge.png" alt="Miyori's official mascot badge" width="180">
</p>

<p align="center"><sub>Miyori's mascot badge. The full artwork is the visual reference for the companion and future VRM.</sub></p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-8f72ce.svg" alt="MIT license"></a>
  <img src="https://img.shields.io/badge/stage-pre--alpha-6c6282.svg" alt="Pre-alpha">
  <img src="https://img.shields.io/badge/target-macOS-77718b.svg" alt="macOS target">
  <img src="https://img.shields.io/badge/agent%20runtime-Goose-9c83d7.svg" alt="Goose agent runtime">
</p>

<p align="center">
  <strong>An open-source desktop home for a companion connected to powerful remote agents.</strong><br>
  Personalize the identity, connect cloud runtimes, and bring voice and 3D character experiences into one app.
</p>

---

## What is Miyori?

Miyori is an AI companion desktop application built around the **Goose** agent runtime and the Agent Client Protocol (ACP). Remote agent execution is the default: Miyori connects to a hosted or self-managed Goose server over authenticated HTTPS/WebSocket ACP. Local Goose remains an explicit fallback, not the product's default. The desktop app owns the companion experience, sessions, profiles, and presentation while the remote runtime handles model execution and tools.

The goal is not to build another model provider or fork an agent framework. The goal is to make the experience around an agent feel personal, understandable, and yours.

**Miyori is in active pre-alpha development.** The current source includes a remote-first Goose ACP connection, persistent local sessions, streamed chat, activity events, permission handling, a testable ACP handshake, and companion profiles that personalize chat prompts. A clean native build and real-provider smoke test on the target Apple Silicon Mac remain release gates. There are no stable release installers yet.

## The experience

The product is being built around three connected surfaces:

| Surface | What it should do |
|---|---|
| **Companion library** | Search, create, edit, delete, and export local companion profiles with identity, personality notes, tags, and optional avatar/voice references. |
| **Companion profile** | See the companion's identity, personality, avatar, voice, and configuration in one place. |
| **Conversation** | Use persistent sessions, readable agent activity, and explicit control over tool permissions. |

The companion library and metadata editor persist profiles in local SQLite and support JSON import/export. The companion rail offers six stage backgrounds that re-light the Three.js scene and tint the app shell. The cloud-first branch adds remote Goose ACP connections, free built-in system speech for replies, optional ElevenLabs neural voice, and VRM Studio with both free local avatar import and optional paid image-to-VRM generation. The selected companion is persisted as a Miyori app preference and its identity/personality notes are included in each outgoing prompt. Per-session profile binding, voice selection, and live avatar rendering remain in development.

**Free and open source:** Miyori has no subscription, mandatory credits, or paid feature gate. Built-in system speech and importing an existing VRM work without provider accounts. Local Goose can be used without paying Miyori; remote hosting and model providers may set their own prices. ElevenLabs and Riggle are optional third-party services that can charge their users directly. Miyori never buys credits or makes purchases.

## What is implemented in the current source

| Capability | Current state |
|---|---|
| Tauri 2 desktop shell | Implemented |
| React + TypeScript interface | Implemented |
| Rust backend and local Goose executable discovery | Implemented |
| ACP v1 connection through the official Rust SDK | Implemented for local stdio |
| Reusable ACP connection and managed session state | Implemented in source |
| SQLite-backed local session and transcript storage | Implemented in source |
| Session creation, selection, listing, and closing | Implemented in source |
| Streamed assistant text and agent activity events | Implemented in source |
| Stop/cancel request path | Implemented in source |
| Permission decisions using options supplied by the agent | Implemented in source |
| Local companion library, metadata editor, and JSON import/export | Implemented; current PR head passes frontend and Rust CI |
| Active companion selection and prompt personalization | Implemented and unit-tested; the selected profile is included as ordinary user-context in every prompt |
| Remote ACP connection settings, HTTP/WebSocket transport, and in-app handshake test | Implemented; current PR head passes Rust CI. Real-server model round-trip remains unverified |
| Built-in macOS system speech for assistant replies | Implemented as the free default; no API key or cloud request |
| Optional ElevenLabs neural speech settings and test action | Implemented in this development branch; uses the user's own paid provider account |
| Local import of an existing VRM avatar | Implemented in this development branch; no account, upload, or provider credits |
| Optional Riggle image-to-VRM studio, token balance, paid confirmation, VRM file and expression-preview download | Implemented in this development branch; provider test pending |
| Live interactive 3D VRM viewport in chat: lazy Three.js load, idle/breathing pose, blinking, expression presets, cursor look-at, procedural speaking motion | Implemented in this development branch; orbit controls and material/color customization remain open |
| VRM stage backgrounds: six CSS-and-lighting presets (Aurora, Night, Sunset, Sakura, City, Studio) that also tint the surrounding app | Implemented in this development branch; the choice is saved locally and applied to the chat rail, VRM Studio preview, and app shell |
| Direct avatar assignment to companion profiles | Implemented; validated on import (extension, size, file existence, GLB v2 header) and restored after restart |
| On-device companion chat fallback through a local Ollama server | Implemented in this development branch; uses models the user already installed. No bundled model download, account, or API key |
| Free-first model providers | OpenRouter catalog discovery with live free-model detection, keyring-stored keys, and a provider panel. Gemini, DeepSeek, Hugging Face and custom endpoints are modelled but not yet connected |
| Apple Silicon clean-install and real-provider verification | Still required |
| Applying the active companion profile to chat prompts | Implemented in this development branch as explicit user-context attached to each ACP prompt; it does not change system instructions, tools, or permissions |
| Free reply speech | Built-in system speech is the default; optional ElevenLabs neural speech is separately configured and provider-billed |
| VRM import and generation | Existing VRM files can be imported locally for free and rendered in the chat companion rail; optional image generation uses the paid Riggle API. Orbit controls, material/color editing, and a standalone VRM editor remain open |
| Miyori-operated hosted agent fleet, account system, and cross-device sync | Not deployed; requires infrastructure and security work |

“Implemented in source” does not mean every platform and provider combination has been verified. See the [roadmap](docs/ROADMAP.md) for the exact remaining checks.

## Product principles

- **Companion-first, agent-capable.** Personality and presentation belong to Miyori; agent execution belongs to Goose.
- **Cloud-connected by default.** Agent execution is intended to run on a hosted Goose server. Local execution remains optional. The current app still keeps chat transcripts and companion profiles in local SQLite; it does not yet offer Miyori cloud accounts or cross-device sync.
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
  ACP --> REMOTE["Remote Goose over HTTPS / WSS"]
  ACP -. optional .-> LOCAL["Local Goose over stdio"]
  REMOTE --> MODEL["Configured model provider"]
  REMOTE --> TOOLS["Tools and MCP extensions"]
  LOCAL --> LOCALMODEL["Local Goose provider configuration"]
  LOCAL --> TOOLS
  RUST <--> DB[("Local SQLite data")]
  REMOTE --> EVENTS["Assistant text, activity, permissions"]
  LOCAL --> EVENTS
  EVENTS --> UI
  UI --> PROFILE["Local companion profile library"]
  UI --> TTS["User-triggered neural TTS"]
  TTS --> AUDIO["Desktop audio playback"]
  UI --> STUDIO["VRM Studio"]
  STUDIO --> RIGGLE["Image-to-VRM API"]
  RIGGLE --> VRM["Saved VRM + expression preview"]
  PROFILE -. future profile binding .-> AVATAR["Interactive VRM renderer"]
~~~

**Ownership boundary**

- **Goose:** model/provider execution, agent loop, tool execution, MCP extensions, and Goose session semantics, hosted remotely by default or run locally when explicitly selected.
- **Miyori:** desktop lifecycle, interface, companion identity, profiles, user-facing settings, avatar presentation, and Miyori-owned memory.
- **ACP:** the supported protocol boundary between the two. Miyori should not depend on undocumented Goose internals or write directly into Goose's private data stores.

## Run Miyori on macOS

### Requirements

- macOS and Xcode Command Line Tools.
- Apple Silicon is the first native verification target.
- Node.js 22 or later.
- pnpm 10 or later.
- Rust stable toolchain.
- For cloud mode: a reachable Goose ACP server URL, its shared secret, and a workspace path on that server.
- Goose CLI is required only when explicitly selecting local runtime mode.

Check the tools already installed:

~~~bash
xcode-select -p
node --version
pnpm --version
rustc --version
cargo --version
# Only needed for local runtime mode:
goose --version
~~~

### Start the desktop app

From the repository root:

~~~bash
./scripts/dev-mac.sh
~~~

The helper checks prerequisites, installs project-local JavaScript dependencies, creates the Rust lockfile if needed, and starts the Tauri development app. It does **not** install Goose or replace provider configuration. Configure a remote endpoint in Settings for the default cloud-connected runtime; local Goose is optional.

For local mode only, if Goose is installed outside your normal PATH, provide its absolute executable path:

~~~bash
GOOSE_BINARY="/absolute/path/to/goose" ./scripts/dev-mac.sh
~~~

You can also run the build steps manually:

~~~bash
pnpm install
cargo generate-lockfile --manifest-path src-tauri/Cargo.toml
pnpm tauri dev
~~~

The first native build compiles Rust dependencies and can take longer than later launches. In the default remote mode, no local Goose binary is needed. Miyori still does not provide its own hosted server: connect a Goose server you control or a hosted runtime.

### First conversation

1. Open Settings and configure a remote ACP endpoint, server secret, and absolute server workspace path.
2. Confirm the remote runtime status is ready.
3. Create a session. The workspace is on the agent server, not on this Mac.
4. Send a small prompt that does not need file or shell access.
5. Watch the assistant response stream into the conversation.
6. When the agent requests a tool permission, inspect the requested action and choose one of the options shown by the agent.
7. Use the stop control to exercise cancellation.

The selected remote workspace is a working directory on the agent server, **not an operating-system sandbox**. Remote tools execute under the server process's permissions and isolation policy. Only connect to a server you trust.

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
│   ├── components/          Companion library and agent settings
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

The next milestone is to pass CI and native provider smoke tests, then connect companion profiles to sessions and add a live interactive VRM viewport. The remote agent, user-triggered neural voice, and paid image-to-VRM generation paths are now represented in code. A Miyori-operated cloud service remains a separate infrastructure milestone.

See [the development roadmap](docs/ROADMAP.md) for scope, exit criteria, and remaining verification work.

## Contributing

Start with [CONTRIBUTING.md](CONTRIBUTING.md), [AGENTS.md](AGENTS.md), and the [architecture guide](docs/ARCHITECTURE.md). Keep pull requests small, test behavior changes, and include genuine screenshots or recordings for UI changes when available.

## Credits

Miyori builds on the work of:

- [Goose](https://github.com/aaif-goose/goose) — agent runtime and optional remote ACP server.
- [Agent Client Protocol Rust SDK](https://github.com/agentclientprotocol/rust-sdk) — ACP client.
- [Tauri](https://v2.tauri.app/) — desktop application framework.

Each upstream dependency and imported asset keeps its own license. Miyori's MIT license does not override third-party terms.
