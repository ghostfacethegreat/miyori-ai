<p align="center">
  <img src="docs/assets/miyori-banner.svg" alt="Miyori AI — Your companion. Your agents. Your world." width="100%">
</p>

<p align="center">
  <img src="docs/assets/miyori-badge.png" alt="Miyori's official mascot badge" width="170">
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-8f72ce.svg" alt="MIT license"></a>
  <img src="https://img.shields.io/badge/stage-alpha-6c6282.svg" alt="Alpha">
  <img src="https://img.shields.io/badge/interfaces-browser%20%2B%20CLI-9c83d7.svg" alt="Browser and CLI">
  <img src="https://img.shields.io/badge/local%20models-Ollama-77718b.svg" alt="Ollama">
</p>

<p align="center">
  <strong>An open-source AI companion and agent platform with a browser app and a real terminal interface.</strong><br>
  Free to use. Bring your own model or run one locally.
</p>

---

<p align="center">
  <img src="docs/assets/screenshot-chat.png" alt="The Miyori browser app: a companion conversation with the local model picker, session list and companion stage." width="88%">
</p>

<p align="center"><sub>The browser application, captured from the running build. The mobile layout is in <a href="docs/assets/screenshot-mobile.png">docs/assets/screenshot-mobile.png</a>.</sub></p>

## What is Miyori?

Miyori is a companion-first AI workspace. You can shape a companion's identity and personality, give it skills and memory, import a VRM avatar, and talk to it from a browser or your terminal. One SQLite database backs both interfaces, so a conversation started in the terminal appears in the browser and vice versa.

There are exactly two product interfaces:

1. **The browser application** served by Miyori's own Rust server.
2. **The `miyori` CLI** for chat, configuration, diagnostics and administration.

The old Tauri desktop shell is retained only behind an optional Cargo feature while its remote ACP/Goose functionality is migrated. It is **not** part of the default build and is not the product direction.

## Features that work today

| Capability | State |
|---|---|
| Browser UI served by the Rust backend | Working |
| `miyori` CLI with chat, agents, skills, memory, config, auth, doctor, update | Working |
| Local chat through Ollama, streamed and persisted | Working |
| OpenAI-compatible provider chat (OpenRouter and custom endpoints) | Working when a provider key and model are configured |
| Companion profiles with identity, personality and active selection | Working |
| Agents with reusable instructions, model preference and skills | Working |
| Inspectable memory scoped to global, companion or agent | Working |
| Built-in skills with an explicit prompt-only security model | Working |
| Provider catalog discovery and connection management | Working |
| VRM avatar import, assignment and Three.js rendering | Working in the browser for `.vrm` files (`.glb` uploads are stored but not rendered yet) |
| Voice conversation | Browser speech recognition (push-to-talk and hands-free) plus built-in speech synthesis; optional ElevenLabs neural speech with your own key |
| Image attachments and camera snapshots | Working for vision-capable models; text-only models ignore images |
| Server authentication beyond loopback | Bearer token required; the browser app prompts for it on first 401 |
| Hosted Miyori cloud service and cross-device accounts | Not built; self-host or run locally |
| Remote Goose/ACP agent runtime in the browser | Not migrated yet; the legacy desktop shell still holds it |

Miyori does not fake responses. If no model is reachable, the UI says so instead of inventing a reply.

## Install

### From source (works today)

Requirements: Rust stable, Node.js 22+, pnpm 10+.

```bash
git clone https://github.com/ghostfacethegreat/miyori-ai.git
cd miyori-ai
pnpm install
pnpm build
cargo run --manifest-path src-tauri/Cargo.toml --bin miyori -- serve
```

Open <http://127.0.0.1:8787>. For the terminal:

```bash
cargo run --manifest-path src-tauri/Cargo.toml --bin miyori -- chat
```

Install the CLI on your PATH:

```bash
cargo install --path src-tauri --bin miyori
miyori start
```

`cargo install` places only the binary on your PATH, so run it from the
repository root (where the built `dist/` folder lives) or set
`MIYORI_WEB_DIST` to that folder. The release installer below bundles the
browser app next to the binary, so no such step is needed there.

### One-command installer

The repository ships [`install.sh`](install.sh). It installs a published GitHub release when one exists, verifies its checksum, and otherwise tells you to build from source rather than downloading something that does not exist.

```bash
curl -fsSL https://raw.githubusercontent.com/ghostfacethegreat/miyori-ai/main/install.sh | sh
```

Prebuilt releases are published by the release workflow in [`.github/workflows/release.yml`](.github/workflows/release.yml).
Prebuilt tarballs cover macOS Apple Silicon and Linux x86_64; other
platforms build from source. Pin a version with
`MIYORI_VERSION=0.2.0 curl -fsSL … | sh` if you need a specific release.

### Uninstall

```bash
rm -f ~/.local/bin/miyori
rm -rf ~/.local/share/miyori
```

Your conversations live in Miyori's data directory (`~/Library/Application Support/com.ghostfacethegreat.miyori` on macOS). Back that folder up before deleting it.

## Use the browser app

```bash
miyori start     # starts the server and opens the browser
miyori serve     # starts the server without opening a browser
```

The server binds to `127.0.0.1:8787` by default. Set `MIYORI_HOST` and `MIYORI_PORT` to change that. A non-loopback bind refuses to start unless `MIYORI_SERVER_TOKEN` is set, and then every API call must present it.

Inside the app you can chat with your companion, switch the active companion, import a VRM avatar, configure providers, and manage agents, skills and memory.

## Use the CLI

```text
miyori                      interactive chat
miyori start | serve        browser interface
miyori ask "..."            one-shot turn
miyori companion list       companions
miyori companion use Hana   switch the active companion
miyori agents ...           create, inspect and delete agents
miyori skills ...           list, enable and disable skills
miyori memory ...           inspect and edit memory
miyori config show          settings
miyori auth status          which provider credentials exist
miyori export [file]        back up your data as JSON (secrets excluded)
miyori sessions             saved conversations
miyori models               local models
miyori doctor               installation diagnostics
miyori update               check for a newer release
```

Inside chat: `/help`, `/new`, `/session`, `/history`, `/companions`, `/companion`, `/model`, `/status`, `/exit`.

## Choose a model

Miyori never assumes a paid plan.

**Local (free):** install [Ollama](https://ollama.com), then:

```bash
ollama pull llama3.2:3b
miyori models
miyori chat
```

**Provider (bring your own key):**

```bash
miyori auth set openrouter
miyori config show
```

In the browser, open Settings → Model providers, save a key, choose a free model, then use **Chat with …**. Keys are stored in a private `0600` secrets file on the server (or the OS keyring in the legacy desktop build). They never enter SQLite, browser bundles, logs or the repository.

## Companion, agents, skills and memory

- **Companion:** name, tagline, description and personality. The active companion's context is included in each prompt and its avatar is rendered in the chat rail.
- **Agent:** a reusable instruction set plus optional model and skill list. Select one in Agents to shape the current conversation.
- **Skill:** a built-in prompt contract. Miyori does not download or execute arbitrary skill code; the database only records which built-ins are enabled.
- **Memory:** durable notes with a scope. Global memory applies everywhere; `companion:<id>` and `agent:<id>` apply only in that context. Everything is listable, editable and deletable.

## VRM and the companion

Miyori uses [`@pixiv/three-vrm`](https://github.com/pixiv/three-vrm) for VRM rendering. In the browser you can import a `.vrm` or `.glb` file (up to 25 MB, validated as binary glTF 2), assign it to a companion, and see it in the chat stage and VRM Studio. Image-to-VRM generation is a paid external provider and remains a desktop-only path; the browser says so instead of showing a fake generator.

## Architecture

```mermaid
flowchart LR
  CLI["miyori CLI"] --> CORE["Shared Rust services"]
  WEB["Browser UI"] --> API["Rust HTTP API + SSE"]
  API --> CORE
  CORE --> DB[("SQLite")]
  CORE --> OLLAMA["Local Ollama"]
  CORE --> PROVIDER["OpenAI-compatible providers"]
  CORE --> SECRETS["Private secrets file"]
  API --> DIST["Built React app"]
```

- `src-tauri/src/web.rs` — HTTP server, JSON API, SSE events, static app.
- `src-tauri/src/chat.rs` — one conversation engine for Ollama and provider backends.
- `src-tauri/src/cli.rs` — the terminal interface.
- `src-tauri/src/agents.rs`, `memory.rs`, `skills.rs`, `companions.rs` — product services.
- `src/lib/bridge.ts` — the browser's typed client for the API.
- `src/` — the React application.
- `src-tauri/src/desktop.rs` and `acp.rs` — legacy desktop shell, compiled only with `--features desktop`.

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for the full boundaries and
[docs/DEPLOYMENT.md](docs/DEPLOYMENT.md) for self-hosting, backups and release steps.

## Development

```bash
pnpm install
pnpm test          # frontend unit tests
pnpm build         # type check + production bundle
cargo test --manifest-path src-tauri/Cargo.toml
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
```

Optional legacy shell (not part of the product build):

```bash
cargo check --manifest-path src-tauri/Cargo.toml --features desktop
pnpm desktop
```

## Repository layout

```text
miyori-ai/
├── .github/                 CI, issue templates, dependabot
├── docs/                    Architecture, development, roadmap, brand assets
├── scripts/                 Development and publishing helpers
├── site/                    Installation and documentation website
├── src/                     React browser application
│   ├── components/          Chat, companions, VRM studio, workspace panel
│   └── lib/bridge.ts        HTTP/SSE client
├── src-tauri/
│   ├── migrations/          SQLite schema
│   └── src/
│       ├── cli.rs           miyori CLI
│       ├── web.rs           browser server
│       ├── chat.rs          conversation engine
│       └── desktop.rs       legacy Tauri shell (feature-gated)
├── tests/                   Frontend tests
└── install.sh               Release installer
```

## Roadmap

See [docs/ROADMAP.md](docs/ROADMAP.md) and [ROADMAP.md](ROADMAP.md). The near-term work is migrating the remote ACP agent runtime out of the desktop shell, adding a hosted-account story, and expanding automated end-to-end tests.

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md), [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) and [AGENTS.md](AGENTS.md). Small pull requests with real test output are welcome.

## Security

Report vulnerabilities privately as described in [SECURITY.md](SECURITY.md). Do not paste API keys or private conversations into an issue.

## License

MIT. See [LICENSE](LICENSE). Third-party models, voices, fonts and artwork keep their own licenses.
