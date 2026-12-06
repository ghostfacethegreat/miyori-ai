# Miyori architecture

## Product boundary

Miyori has exactly two product interfaces:

1. **Browser application** — the React app served by Miyori's Rust HTTP server.
2. **`miyori` CLI** — the terminal interface for chat, configuration, diagnostics and administration.

Both use the same Rust service layer and the same SQLite database. A conversation started in one appears in the other.

The legacy Tauri desktop shell is an optional Cargo feature (`desktop`). It is not part of the default build and is only retained while its remote Goose/ACP functionality is migrated to the shared server. New work must not depend on it.

```mermaid
flowchart TD
  BROWSER["React browser app"] --> HTTP["Rust HTTP API + SSE"]
  CLI["miyori CLI"] --> CORE
  HTTP --> CORE["Shared Rust services"]
  CORE --> DB[("SQLite")]
  CORE --> COMPANIONS["Companions"]
  CORE --> AGENTS["Agents"]
  CORE --> SKILLS["Skills (prompt-only)"]
  CORE --> MEMORY["Scoped memory"]
  CORE --> CHAT["Conversation engine"]
  CHAT --> OLLAMA["Local Ollama"]
  CHAT --> PROVIDER["OpenAI-compatible provider"]
  CORE --> SECRETS["Private secrets file (0600)"]
  HTTP --> DIST["Built React app"]
  LEGACY["Legacy desktop shell (feature-gated)"] -.-> ACP["Goose ACP runtime"]
```

## Shared services

| Module | Responsibility |
|---|---|
| `db.rs` | SQLite connection, migrations, sessions, transcripts, settings |
| `chat.rs` | Prompt composition and streaming for Ollama and OpenAI-compatible backends |
| `companions.rs` | Companion CRUD and active-companion selection |
| `agents.rs` | Reusable agent instructions, model preference and skill list |
| `skills.rs` | Built-in skill registry and prompt fragments |
| `memory.rs` | Scoped, inspectable memory entries |
| `providers.rs` | OpenRouter catalog parsing, provider connections and metadata |
| `secrets.rs` | Provider credentials in a private `0600` file, environment overrides |
| `config.rs` | Data directory, server address, web build location |
| `web.rs` | Axum server, JSON API, SSE events, static app, token auth |
| `cli.rs` | The `miyori` terminal interface |

## Browser server

- Binds to `127.0.0.1:8787` by default (`MIYORI_HOST`, `MIYORI_PORT`).
- A non-loopback bind refuses to start without `MIYORI_SERVER_TOKEN`.
- When a token is configured, every `/api` route requires `Authorization: Bearer <token>` or `X-Miyori-Token`. The two transports that cannot send headers — the SSE event stream and avatar fetches — also accept `?token=`; ordinary JSON routes never do. Avatar files outside `/api` get the same guard when a token is set. The browser UI prompts for the token on its first 401 and keeps it in tab session storage only.
- CORS is disabled unless `MIYORI_DEV` is set for a local Vite development server.
- Static files come from `dist/`; uploaded avatars are served from the data directory's `avatars/` folder. No arbitrary filesystem path is served.
- The event stream is server-sent events. Chat tokens, completion, cancellation, errors and session updates are broadcast to connected clients.

## Conversation backends

A session's workspace selects the backend:

| Workspace | Backend |
|---|---|
| `local://companion` | Local Ollama server |
| `provider://<connection-id>` | OpenAI-compatible provider using the stored key and model |
| Absolute path | Legacy Goose/ACP runtime; the browser server reports that it is not migrated yet |

The engine never invents a model response. If a backend is unreachable, the turn fails with a readable error and the session records it.

Prompt composition includes, in order: the base Miyori instructions, the active companion's identity, the selected agent's instructions, enabled skill contracts, and scoped memory. Memory is capped so it cannot crowd out the conversation.

## Advanced companion capabilities

Miyori's long-term shape is an interactive companion — talk, listen, express,
remember, act — in the spirit of VTuber companions such as JustRayen's Riko
experiments, built on Miyori's own architecture. Status is stated plainly;
nothing here is marked done until the end-to-end path works and is verified.

| Capability | Status |
|---|---|
| Streaming chat with persistence | Implemented (browser + CLI, Ollama and OpenAI-compatible providers) |
| Animated VRM avatar (idle, blink, gaze, procedural mouth while speaking) | Implemented (`@pixiv/three-vrm`) |
| Expressions follow the conversation | Implemented — the reply's wording selects the expression; manual presets also available |
| Hands-free voice conversation | Implemented via browser speech recognition (push-to-talk and hands-free auto-send/resume) plus browser TTS; neural ElevenLabs speech is an optional server-side proxy with the user's own key. Microphone input needs a real browser + mic to verify |
| Image attachments / camera snapshots | Implemented — file attach and camera capture feed vision-capable models; text-only models simply ignore them |
| Customizable environments | Implemented — stage background presets (look + lighting); avatar scale/position controls are future work |
| Multiple companions | Profiles, switching and per-companion memory implemented. Several companions conversing in one session (turn orchestrator with loop limits) is designed but not implemented — see ROADMAP |
| Tool calling with permissions | Designed, not implemented. Skills remain prompt contracts (no code execution). The permission plumbing (server-held approvals, never auto-approved) lands with the first real tools — see ROADMAP |
| Camera perception beyond snapshots | Snapshots only. Continuous scene description is future work and stays opt-in |
| WebXR / VR and game integrations | Future work via browser WebXR and approved, permissioned integrations. No desktop overlay is promised under the browser+CLI boundary |

## Data and secrets

SQLite stores sessions, transcripts, companion metadata, agents, skills, memory and non-secret settings. It never stores API keys.

Provider keys live in `secrets.json` in Miyori's data directory with `0600` permissions, or in an explicitly documented environment variable (`MIYORI_OPENROUTER_API_KEY`, etc.). The file is written atomically. Keys are never returned to the browser, logged, or committed.

Settings API writes reject keys that look like secrets so a key cannot accidentally land in SQLite.

## Legacy desktop shell

`desktop.rs` and `acp.rs` compile only with `--features desktop`. They still contain the remote Goose ACP integration, OS-keyring access, native speech and paid VRM generation. The migration plan is to move the ACP agent runtime into the shared server with an explicit permission flow, then delete the shell. Until then, documentation must state clearly which capabilities are desktop-only.

## Security boundaries

- Tool permissions are never auto-approved. The frontend may only return an option ID the agent offered.
- A workspace is a working directory, not an OS sandbox.
- Skills are prompt contracts. Miyori does not download or execute arbitrary skill code.
- Avatar uploads are limited to 25 MB and validated as binary glTF 2.
- The server is single-user by default. Multi-user hosting requires per-user data isolation that does not exist yet.
- No security certification or regulatory compliance is claimed.

## Verification

Automated:

```bash
pnpm test
pnpm build
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
```

Manual, on a real machine: start the server, load the browser app, send a prompt through a configured model, confirm the transcript persists after restart, and run the same session from the CLI. External provider paths require the user's own credentials and are not claimed as verified when those are unavailable.
