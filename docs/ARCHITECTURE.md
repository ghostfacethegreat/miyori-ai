# Miyori architecture

## Product boundary

Miyori is the desktop companion experience. Goose is the agent runtime. ACP is the supported protocol boundary. The product defaults to a remote Goose runtime over authenticated HTTP/WebSocket ACP; the local Goose subprocess is an explicit opt-in development/fallback mode.

**Goose owns:** model/provider execution, the agent loop, tool execution, MCP extension behavior, and Goose session semantics.

**Miyori owns:** application lifecycle, visual design, companion identity and profiles, chat interface, user-facing settings, avatar presentation, and Miyori-owned memory.

**Shared boundary:** stable ACP messages and explicitly documented Goose integrations. Do not write directly into undocumented Goose configuration internals or its private session database.

## Current runtime

~~~mermaid
flowchart TD
  UI["React / TypeScript UI"] --> IPC["Tauri commands and events"]
  IPC --> APP["Rust application state"]
  APP --> ACP["ACP v1 client"]
  ACP --> REMOTE["Remote Goose over HTTPS / WSS"]
  ACP -. local opt-in .-> GOOSE["Local goose acp subprocess"]
  REMOTE --> PROVIDERS["Configured model providers"]
  GOOSE --> LOCALPROVIDERS["Local Goose provider configuration"]
  GOOSE --> TOOLS["Tools and MCP extensions"]
  APP <--> DB[("SQLite app data")]
  ACP --> EVENTS["Text, activity, session, permission events"]
  EVENTS --> UI
  UI --> PROFILES["Local companion profile library + active companion"]
  UI --> TTS["Free built-in system speech"]
  UI -. optional paid .-> ELEVEN["ElevenLabs neural TTS"]
  TTS --> AUDIO["Local audio playback"]
  UI --> STUDIO["VRM Studio"]
  STUDIO --> IMPORT["Local VRM import (free)"]
  STUDIO -. optional paid .-> RIGGLE["Riggle image-to-VRM API"]
  RIGGLE --> VRM["Saved VRM + expression preview"]
  PROFILES --> CONTEXT["Selected profile context in outgoing prompts"]
  PROFILES -. future avatar binding .-> AVATAR["Interactive VRM renderer"]
~~~

The backend keeps connection and managed-session state in application state. Settings expose an explicit ACP handshake test that verifies a remote or local Goose agent can initialize; model-provider access still requires a real prompt round-trip. Remote ACP is the default transport; its shared secret is read from the OS credential store and sent only as the X-Secret-Key header. Public endpoints must use HTTPS or WSS; plain HTTP/WS is accepted only for localhost development. The remote workspace path refers to a folder on the agent server, not the Mac. Local stdio ACP remains available only after the user switches runtime mode. SQLite persists Miyori's session metadata, UI transcripts, companion profile metadata, and non-secret runtime settings. Profile CRUD is implemented through validated Rust commands. The ElevenLabs and Riggle API keys remain in the OS credential store and are never returned to the frontend. Assistant replies use macOS's native Speech Synthesis Manager by default through /usr/bin/say, without a cloud request or API key. ElevenLabs is an optional, user-triggered paid neural-voice test. Existing VRM files can be imported locally without upload or provider credits. The optional Riggle generator uploads a selected PNG/JPG only after the user confirms the paid conversion; generated VRM and expression-preview video files are saved under the app-data avatars directory. Miyori has no subscription or mandatory in-app credits; remote hosting and model providers may charge independently. Miyori persists one active companion selection in app settings and includes the selected profile's name, tagline, description, personality, and tags as a clearly delimited user-context block with each prompt. This is ordinary ACP prompt content, not a privileged system prompt. It cannot grant tools or change permission decisions. Profile selection is currently global across chat sessions rather than stored per session. Avatar paths and voice IDs remain metadata references and are not automatically bound to sessions. When the connected agent advertises ACP load/resume capabilities, Miyori can use the advertised capability; otherwise it keeps the live session for the lifetime of the app rather than pretending every agent can reload a session.

## Current vertical slice

1. The Tauri frontend invokes a narrow command API for Goose status, session management, prompting, cancellation, and permission resolution.
2. The default runtime connects to the configured remote Goose ACP endpoint with the official Rust HTTP transport and an OS-keyring secret.
3. When local mode is explicitly selected, Rust discovers Goose using GOOSE_BINARY, process PATH, and common macOS install locations, then starts Goose in ACP mode over stdio.
4. Miyori initializes stable ACP v1 and manages the active connection and sessions.
5. ACP text chunks and agent updates are projected into Tauri events and rendered in chat.
6. Session metadata and UI transcript messages are stored in Miyori's SQLite database under the application data directory.
7. Permission requests are shown to the user. The frontend may submit only an option ID supplied by the agent; unknown IDs are rejected.
8. Pending permission requests are cancelled on timeout or application shutdown. Prompt cancellation is sent through ACP.
9. Companion profiles are created, listed, edited, deleted, and imported/exported through local SQLite-backed commands.
10. User-triggered ElevenLabs speech uses an OS-keyring key and a selected voice/model; no text is sent automatically.
11. VRM Studio checks the Riggle account balance, requires explicit confirmation before spending API tokens, polls conversion status, and saves the VRM plus optional expression-preview video locally.

## Persistence model

Miyori stores application-owned session metadata, UI transcripts, and companion identity metadata. Goose remains the authority for its own conversation/session execution state. The active companion's name, tagline, description, personality, and tags are attached as ordinary user-context to each outgoing prompt; they never change system instructions, tool availability, model/provider settings, or permission policy.

The stored Goose session ID does not guarantee that every Goose version or agent supports loading or resuming it. Check the advertised ACP capabilities and handle unsupported operations without corrupting the local transcript.

Do not silently duplicate Goose's private conversation database. If a future feature needs richer app-owned history, define the data model and migration first, then make ownership and deletion behavior explicit.

## Frontend responsibilities

The current frontend is responsible for:
- Goose connection status.
- Creating, filtering, selecting, and closing sessions.
- Loading local transcripts.
- Sending prompts and rendering streamed assistant text.
- Showing agent activity and recoverable errors.
- Showing permission requests and forwarding the selected offered option.
- Cancellation and busy/loading states.
- Rendering the selected companion's VRM in a lazy-loaded rail, with expression presets and speaking state.
- Routing each send to Goose or to the on-device companion runtime based on the session marker.

Keep presentation components separate from protocol-specific normalization and state helpers. Add a component or hook only when it creates a real boundary; avoid architecture for architecture's sake.

## Planned modules

Add these boundaries only as the corresponding features are implemented:

- **Remote agent runtime (in development):** HTTPS/WSS ACP transport with an OS-keyring secret, server-side workspace, and explicit local runtime option. A live connection is tied to its configured runtime. Switching providers resets persisted agent session IDs and requires an app restart; local chat transcripts are retained.
- **Companion profiles (partially implemented):** local SQLite records, validation, CRUD, JSON import/export, and a persisted active-companion preference are implemented in the cloud-first branch. The active profile is attached as ordinary user-context to each outgoing ACP prompt. Per-session profile selection and mapping to a documented agent system-instruction API remain open.
- **VRM generation and rendering (implemented in the cloud-first branch):** Riggle image-to-VRM workflow, API balance display, explicit paid confirmation, asynchronous job polling, VRM 1.0 download, and expression-preview video download. A lazy Three.js viewport with idle pose, blinking, expressions, cursor look-at, procedural speaking motion, and per-companion avatar assignment is implemented. Orbit controls, material/color editing, and a standalone editor remain open.
- **On-device companion chat (implemented, explicit fallback):** when no Goose runtime is configured, Miyori can talk to a local Ollama server the user already runs. Sessions use the `local://companion` marker instead of a filesystem workspace, never reach Goose, and keep transcripts in the same SQLite store. The app does not bundle, download, or train models, and probes the server lazily.
- **Model providers (partially implemented):** `providers.rs` fetches the OpenRouter catalog live, stores non-secret connection metadata in SQLite, and keeps API keys in the OS keyring. "Free" is derived from live pricing, never from a model name. Gemini, DeepSeek, Hugging Face and OpenAI-compatible adapters, plus routing chat through the selected model, remain open.
- **Memory:** user-inspectable, editable, exportable, and deletable Miyori-owned memory. Do not silently duplicate Goose transcripts.
- **Voice (implemented in the cloud-first branch):** user-triggered ElevenLabs TTS with keyring storage and voice/model selection. Current playback waits for complete audio; progressive streaming, voice design, and per-companion voice binding remain open.
- **Settings:** supported provider and app settings surfaces. Do not write undocumented Goose configuration internals.

Do not create extra Rust crates or frontend packages until a module has multiple real consumers.

## Permission and workspace safety

- Never auto-approve ACP permission requests.
- Display operation details and exact options returned by the agent.
- Accept only a valid option ID from that request.
- Cancel pending requests when they time out or the app shuts down.
- A selected workspace is a working directory, not an OS-level sandbox.
- Remote Goose tools execute with the permissions and isolation policy of the server process. Miyori does not create a server-side sandbox; only connect to a runtime you trust.
- Local Goose tools execute with the local permissions of the Goose process. Make this clear in the UI and documentation.

## Privacy and licensing

- Never commit API keys, OAuth tokens, Goose credentials/config, chat logs, local memory, or private avatar assets.
- Avatar paths and voice IDs in profiles are references; generated VRM files live in application data and are not committed.
- Send text to ElevenLabs only after an explicit user action. Send reference images to Riggle only after explicit confirmation of the token cost. Never auto-purchase provider credits.\n- Avatar paths and voice IDs in profiles are references, not proof that a renderer or voice provider is connected.
- Do not bundle third-party character models, voices, fonts, or artwork without reviewing their licenses and redistribution terms.
- Do not execute arbitrary downloaded avatar or skill code.
- Miyori's MIT license does not replace the license of any upstream dependency or imported asset.

## Verification gaps

The code path is not a substitute for a real native smoke test. Verify on the target Apple Silicon Mac:
- Clean install and first launch.
- Goose discovery and a real provider prompt round-trip.
- Several turns in one session.
- Session behavior after closing and reopening the app.
- Permission allow/reject options and timeout.
- Cancellation, Goose crash, and app shutdown cleanup.
