# Miyori architecture

## Boundary: Miyori vs Goose

Miyori is the desktop companion and experience layer. Goose remains the agent runtime. The current integration uses the official Rust ACP SDK in stable protocol v1 over stdio.

```mermaid
flowchart TD
  UI[React / TypeScript UI] --> IPC[Tauri commands and events]
  IPC --> RUST[Rust application backend]
  RUST --> ACP[ACP v1 client]
  ACP --> GOOSE[goose acp subprocess]
  GOOSE --> PROVIDERS[Configured model providers]
  GOOSE --> TOOLS[Tools / MCP extensions]
  RUST --> APPDATA[Future Miyori app data]
  UI --> AVATAR[Future avatar renderer adapter]
```

## Ownership map

**Goose owns:** model/provider execution, agent loop, tool execution, MCP extension behavior, conversation/session execution, and Goose-specific provider configuration.

**Miyori owns:** application lifecycle, visual design, chat interface, companion definitions, character-to-session mapping, user-facing customization, avatar selection, app preferences, and the UI for Miyori-owned memory.

**Shared boundary:** stable ACP messages and explicitly documented Goose integrations. Do not write directly into undocumented Goose configuration internals or its private session database.

## Current vertical slice

1. Tauri exposes `detect_goose`, `run_prompt`, and `cancel_prompt` commands.
2. Rust discovers the Goose executable using `GOOSE_BINARY`, the process `PATH`, and common macOS locations.
3. Rust launches Goose with `goose acp` through `AcpAgent` from the official Rust ACP SDK.
4. Miyori negotiates stable ACP v1, creates a session with an absolute workspace directory, and sends a prompt.
5. ACP session updates are projected into Tauri events. Assistant text chunks stream into the chat.
6. The stop button sends `session/cancel`. The active ACP connection is closed when the one-shot task ends.
7. Permission requests are surfaced to the UI and answered with `cancelled` until a user approval workflow is implemented.

**Known current behavior:** a fresh Goose subprocess and ACP session are created for each prompt. Previous UI messages are not yet replayed into Goose, so multi-turn context is not preserved. Conversation persistence and `session/load` are not implemented yet. The selected workspace is a working directory, not a security sandbox.

## Proposed modules

- `desktop-shell`: app lifecycle, windowing and macOS integration.
- `goose-acp`: process discovery, connection initialization, session lifecycle, streamed events, cancellation and permission handling.
- `companion-profiles`: versioned character/persona configuration.
- `avatar-adapter`: renderer-neutral API for load/unload, expressions, speaking state and errors.
- `memory`: explicit, inspectable, editable, exportable and deletable Miyori-owned memory. Do not silently duplicate Goose transcripts.
- `settings`: app preferences and user-facing Goose configuration surfaces using supported interfaces.

Do not create separate crates or frontend packages until a module has multiple real consumers. Start as one maintainable app.

## Engineering decisions

1. **Stable ACP v1 first.** Use `agent-client-protocol` with the `process` feature and `AcpAgent`. Do not implement JSON-RPC framing by hand.
2. **Rust owns the Goose process.** The frontend cannot spawn arbitrary processes. Tauri commands form the narrow application boundary.
3. **No automatic permission grants.** The first prototype cancels permission requests. A later approval UI must show operation details and the available ACP choices before responding.
4. **One prompt per process for M1.** The one-shot flow is easier to test and has a bounded lifecycle. M2 will add long-lived sessions and `session/load` after the baseline is verified.
5. **Avatar tech stays deferred.** The placeholder in the UI is not a renderer integration. Evaluate official Live2D SDK licensing and VRM renderer options in a separate spike.
6. **Avoid premature app storage.** No database is added until Miyori owns real profile/settings data and migration needs are defined.

## Data and privacy rules

- Never commit API keys, OAuth tokens, Goose configuration, local chat logs, or personal memory.
- Goose is launched with the workspace folder selected by the user. Do not silently choose the entire home directory as the workspace.
- Make cloud-provider data flows visible in onboarding and settings.
- Give users control over Miyori-owned memory and profile data before enabling persistence.
- Keep avatar packages data-only initially. Do not execute arbitrary downloaded scripts or plugins.

## Licensing and attribution

Goose and the ACP Rust SDK have their own licenses. Miyori's repository license does not override any upstream or asset license. If Miyori redistributes Goose binaries, include required third-party notices and verify platform distribution terms. The current prototype expects an installed Goose executable and does not bundle it.

Every dependency, SDK, model, font, sound and avatar asset needs its own license review before release.
