# Miyori architecture

## Product boundary

Miyori is the desktop companion experience. Goose is the agent runtime. ACP is the supported protocol boundary.

**Goose owns:** model/provider execution, the agent loop, tool execution, MCP extension behavior, and Goose session semantics.

**Miyori owns:** application lifecycle, visual design, companion identity and profiles, chat interface, user-facing settings, avatar presentation, and Miyori-owned memory.

**Shared boundary:** stable ACP messages and explicitly documented Goose integrations. Do not write directly into undocumented Goose configuration internals or its private session database.

## Current runtime

~~~mermaid
flowchart TD
  UI["React / TypeScript UI"] --> IPC["Tauri commands and events"]
  IPC --> APP["Rust application state"]
  APP --> ACP["ACP v1 client"]
  ACP --> GOOSE["goose acp subprocess"]
  GOOSE --> PROVIDERS["Configured model providers"]
  GOOSE --> TOOLS["Tools and MCP extensions"]
  APP <--> DB[("SQLite app data")]
  ACP --> EVENTS["Text, activity, session, permission events"]
  EVENTS --> UI
  UI --> PROFILES["Local companion profile library"]
  PROFILES -. planned .-> AVATAR["Avatar renderer adapter"]
~~~

The backend keeps connection and managed-session state in application state. SQLite persists Miyori's session metadata, UI transcripts, and companion profile metadata. Profile CRUD is implemented through validated Rust commands. Avatar paths and voice IDs are stored as references only; no asset is copied, loaded, or executed. The Goose session ID is stored when available. When the connected agent advertises ACP load/resume capabilities, Miyori can use the advertised capability; otherwise it keeps the live session for the lifetime of the app rather than pretending every agent can reload a session.

## Current vertical slice

1. The Tauri frontend invokes a narrow command API for Goose status, session management, prompting, cancellation, and permission resolution.
2. Rust discovers Goose using GOOSE_BINARY, the process PATH, and common macOS install locations.
3. Rust starts Goose in ACP mode through the official Rust SDK.
4. Miyori initializes stable ACP v1 and manages the active connection and sessions.
5. ACP text chunks and agent updates are projected into Tauri events and rendered in chat.
6. Session metadata and UI transcript messages are stored in Miyori's SQLite database under the application data directory.
7. Permission requests are shown to the user. The frontend may submit only an option ID supplied by the agent; unknown IDs are rejected.
8. Pending permission requests are cancelled on timeout or application shutdown. Prompt cancellation is sent through ACP.\n9. Companion profiles are created, listed, edited, deleted, and imported/exported through local SQLite-backed commands.

## Persistence model

Miyori stores application-owned session metadata, UI transcripts, and companion identity metadata. Goose remains the authority for its own conversation/session execution state. Companion profile data does not currently alter the agent prompt or permission policy.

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

Keep presentation components separate from protocol-specific normalization and state helpers. Add a component or hook only when it creates a real boundary; avoid architecture for architecture's sake.

## Planned modules

Add these boundaries only as the corresponding features are implemented:

- **Companion profiles (partially implemented):** local SQLite records, validation, CRUD, and JSON import/export are in the companion-library development branch. Session binding and mapping to supported Goose session setup remain open.
- **Avatar adapter:** renderer-neutral load/unload, expression, speaking-state, and error contracts.
- **Memory:** user-inspectable, editable, exportable, and deletable Miyori-owned memory. Do not silently duplicate Goose transcripts.
- **Voice:** explicit TTS configuration and status, separated from the core chat path.
- **Settings:** supported provider and app settings surfaces. Do not write undocumented Goose configuration internals.

Do not create extra Rust crates or frontend packages until a module has multiple real consumers.

## Permission and workspace safety

- Never auto-approve ACP permission requests.
- Display operation details and exact options returned by the agent.
- Accept only a valid option ID from that request.
- Cancel pending requests when they time out or the app shuts down.
- A selected workspace is a working directory, not an OS-level sandbox.
- Goose tools execute with the local permissions of the Goose process. Make this clear in the UI and documentation.

## Privacy and licensing

- Never commit API keys, OAuth tokens, Goose credentials/config, chat logs, local memory, or private avatar assets.\n- Avatar paths and voice IDs in profiles are references, not proof that a renderer or voice provider is connected.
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
