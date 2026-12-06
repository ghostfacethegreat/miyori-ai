# Miyori development roadmap

This roadmap is milestone-based. Each phase should finish with a working user journey, tests, and updated documentation before the next area expands.

## M0 — Repository and engineering baseline

- [x] Establish the Miyori / Goose ownership boundary.
- [x] Create the Tauri 2 + React + TypeScript + Rust application.
- [x] Publish the repository and add contribution guidance.
- [x] Add frontend and Rust dependency manifests and lockfiles.
- [x] Add CI and security checks.

**Exit:** a reproducible repository baseline with no committed secrets.

## M1 — Cloud-connected agent runtime

**Implementation:** remote transport, settings, and the in-app handshake test are implemented. **Verification:** current CI passes; real remote-server smoke tests remain open.

- [x] Make remote ACP the default runtime mode.
- [x] Add authenticated HTTP/SSE and WebSocket transport through the official Rust ACP SDK.
- [x] Store the remote shared secret in the OS credential store; never return it to the frontend.
- [x] Require HTTPS/WSS for non-local endpoints; allow plain HTTP/WS only for localhost development.
- [x] Store a remote workspace path separately from a local filesystem picker.
- [x] Keep local Goose stdio as an explicit opt-in runtime.
- [x] Reset agent session references when the runtime endpoint changes while preserving Miyori chat transcripts.
- [ ] Add connection diagnostics and actionable remote-auth/network errors.
- [x] Add an in-app ACP handshake test for remote or optional local runtime.
- [ ] Test against a real hosted Goose ACP endpoint and a deliberately invalid secret.
- [ ] Verify WebSocket and HTTP/SSE connection behavior in the native app.
- [x] Stream assistant text and agent activity into the UI.
- [x] Surface permission requests and reject unknown permission option IDs.
- [x] Provide a cancellation path.
- [ ] Build and run a clean development install on the target Apple Silicon Mac.
- [ ] Complete a real remote prompt round-trip with a configured Goose provider.
- [ ] Verify local stdio fallback and process cleanup after completion, cancellation, app close, and abnormal exit.
- [ ] Add deterministic ACP integration tests for remote and local transports.

**Exit:** a repeatable native build that connects to a remote server by default, completes a real request, streams output, handles permission choices safely, cancels correctly, and shuts down cleanly.

## M2 — Persistent companion chat

**Implementation:** present in the current source. **Verification and edge cases:** remain active work.

- [x] Add local SQLite persistence and migrations for sessions and UI transcripts.
- [x] Keep an ACP connection available for the app lifetime.
- [x] Track Miyori sessions and their Goose session IDs.
- [x] Add create, list, select, and close session flows.
- [x] Load or resume Goose sessions when the agent advertises the corresponding ACP capability.
- [x] Keep a live session when the agent does not advertise reload/resume support.
- [x] Add permission decisions based on options provided by the agent.
- [x] Cancel pending permission requests on timeout or application shutdown.
- [x] Show agent activity and recoverable error messages.
- [ ] Verify restart behavior against Goose versions/providers that support session load or resume.
- [ ] Add deterministic tests for multi-turn behavior, permission timeout, cancellation, and abnormal process exit.
- [x] Add an explicit on-device companion chat fallback through a local Ollama server the user already runs, marked with the `local://companion` workspace and kept separate from Goose sessions.
- [ ] Verify that local transcripts and agent-side history remain consistent after failures.

**Exit:** a multi-turn chat that can be reopened safely, handles agent capabilities honestly, and gives the user clear control over tool requests.

## M3 — Companion identity and profile experience

**First vertical slice:** the development branch now contains a local companion library and profile metadata editor.

- [x] Define the first versioned profile data contract: name, tagline, description, personality notes, tags, optional avatar path, and voice ID.
- [x] Persist profiles in Miyori-owned SQLite storage through Rust commands and a schema migration.
- [x] Add a searchable local companion library with create, edit, and delete flows.
- [x] Add JSON profile import/export and backend validation.
- [x] Keep profile records separate from Goose provider credentials and private agent configuration.
- [x] Persist one active companion preference in Miyori app settings and restore it on launch.
- [x] Include the selected profile's identity and personality as a clearly delimited user-context block in every outgoing ACP prompt.
- [ ] Add per-session profile selection and restore each session's companion independently.
- [ ] Map supported companion instructions through a documented higher-level ACP/session configuration surface if the protocol/agent supports it.
- [ ] Add native Apple Silicon verification for profile CRUD, migration, import/export, and app restart.
- [x] Add avatar asset picking and validation (`.vrm` extension, existence, size cap, GLB v2 header) with persistence to the profile's avatar path.

**Current behavior:** the active companion's name, tagline, description, personality notes, and tags are included with each outgoing prompt as user-context. This is not a system prompt and does not change model/provider configuration, tool availability, or permissions. Selection is currently global across chat sessions. Per-session selection, avatar rendering, and per-profile voice binding remain open. The global voice provider and image-to-VRM generator are separate app-level integrations; per-profile voice selection and live avatar rendering remain open.

**Exit:** a user can create, edit, select, export, and use a companion profile in a chat session without exposing credentials or changing agent permissions.

## M4 — Voice, VRM Avatar Studio, and companion identity

**Code status:** free built-in speech and local VRM import are implemented. Optional paid-provider integrations are also implemented. Current CI passes; real provider verification for the optional paid integrations remains pending.

- [ ] Connect selected companion profiles to sessions and map personality instructions through documented ACP/session configuration APIs.
- [x] Add built-in system speech as the free default for assistant replies; it requires no API key and sends no text to a cloud speech provider.
- [x] Keep ElevenLabs neural voice as an optional add-on using the user's own account, keyring storage, voice ID/model selection, and explicit provider-credit confirmation.
- [ ] Add progressive audio streaming and optional voice design; ElevenLabs playback currently waits for the completed audio response.
- [x] Add local import of existing VRM files into Miyori's avatar directory without a provider account, upload, or credits.
- [x] Add an optional Riggle image-to-VRM workflow with account token balance, input validation, and explicit per-generation cost confirmation.
- [x] Download generated VRM 1.0 files and the provider's expression-preview video into Miyori's app-data avatar directory.
- [x] Add a live interactive 3D VRM viewport in the chat rail with lazy loading, idle breathing, blinking, expression presets, cursor look-at, and direct avatar assignment to companion profiles. Orbit controls and material/color customization remain open.
- [x] Add an avatar adapter for chat speaking state, idle animation, expressions, and companion selection. Speaking motion is procedural and explicitly not audio-synchronized.
- [x] Add selectable VRM stage backgrounds: pure CSS gradients behind a transparent canvas plus matching Three.js lighting presets, shared by the chat rail, the VRM Studio preview, and the app shell. Persisted as a local UI preference.
- [ ] Add inspectable Miyori memory with edit, export, and delete controls.
- [ ] Expose supported agent/provider settings without writing undocumented Goose internals.
- [ ] Add skills with explicit provenance, install review, and permission boundaries.

**Cost boundary:** Miyori has no subscription, mandatory token system, or paid feature gate. Built-in system speech and local VRM import are the free defaults. Riggle image-to-VRM generation is optional, uses 25 API tokens per image at the current provider rate, and has no free API-token tier. ElevenLabs neural speech is optional and billed by the user's own account. Remote Goose hosting and model providers may also set their own prices. Miyori never buys credits or makes purchases.

**Exit:** a companion can be used with free system speech and a locally imported VRM without paid provider credentials. Optional paid voice and image generation must remain clearly separated and opt-in.

## M4.5 — Free-first model providers

**Code status:** OpenRouter discovery and connection management are implemented and tested against the live public catalog. Other provider adapters and routing chat through the selected model remain open.

- [x] Fetch the OpenRouter catalog live and read pricing, context, tool and modality metadata.
- [x] Treat a model as free only when both reported prices are known and zero; never infer free from a name or a suffix.
- [x] Deterministic free-model selection (explicit `:free` variants, then tool support, then context) with no hardcoded model IDs.
- [x] Persist non-secret connection metadata in SQLite and keep API keys in the OS keyring only.
- [x] Provider panel with key storage, connection test, live catalog refresh and free-model selection.
- [x] Unit tests for parsing, free detection, selection and URL validation, plus a live catalog test.
- [ ] Add Gemini, DeepSeek, Hugging Face and OpenAI-compatible adapters.
- [ ] Route chat and agent runs through the selected provider and model.
- [ ] Add fallback chains that never switch to a paid model silently.
- [ ] Re-check provider limits and pricing at release time and record the checked date.

**Evidence:** On 2026-12-05 the public catalog at `https://openrouter.ai/api/v1/models` returned 464 models, 16 priced at zero for both input and output. Free availability and limits change, so the app re-reads them instead of hardcoding a ranking.

## M5 — First-party Miyori cloud service (separate infrastructure milestone)

The current remote connection can use a Goose server the user controls or a hosted provider. Miyori does **not** yet operate its own cloud fleet. A first-party service requires more than a URL field:

- [ ] Design authenticated user accounts and device/session authorization.
- [ ] Provision isolated per-user agent runtimes and workspaces; never share filesystem or credentials between tenants.
- [ ] Add server-side secret management, provider credential handling, and rotation.
- [ ] Add durable cloud session storage and explicit transcript sync/export/delete controls.
- [ ] Add quotas, abuse prevention, spend limits, billing disclosure, and user-visible usage accounting.
- [ ] Deploy, monitor, back up, and incident-test the service.
- [ ] Threat-model remote tool execution and verify sandbox/isolation boundaries independently.

**Exit:** an independently deployed and security-reviewed Miyori Cloud service, not just a desktop client pointing at someone else's Goose server.

## M6 — macOS preview

- [ ] Finish onboarding and diagnostics.
- [ ] Run clean-install validation on the supported macOS target.
- [ ] Complete accessibility and keyboard-navigation review.
- [ ] Complete dependency, model, font, voice, and asset license review.
- [ ] Define code-signing, notarization, and reproducible release workflows.
- [ ] Publish a preview with known limitations and installation instructions.

**Exit:** a documented macOS preview with reproducible builds and a clear support boundary.

## Explicitly out of scope for the first preview

Do not start these until the single-companion experience is stable:

- Public social feed, public character marketplace, or popularity/ranking system.
- Multi-agent orchestration beyond the first reliable agent workflow.
- Arbitrary downloaded executable plugins.
- Bundled local model hosting, model training, or automatic model downloads. (Miyori may *use* a local Ollama server the user already installed as an explicit fallback; it never downloads or ships models.)
- Mobile clients.

Revisit these only when a working user journey demonstrates a real need.
