# Miyori development roadmap

This roadmap is milestone-based. Each phase should finish with a working user journey, tests, and updated documentation before the next area expands.

## M0 — Repository and engineering baseline

- [x] Establish the Miyori / Goose ownership boundary.
- [x] Create the Tauri 2 + React + TypeScript + Rust application.
- [x] Publish the repository and add contribution guidance.
- [x] Add frontend and Rust dependency manifests and lockfiles.
- [x] Add CI and security checks.

**Exit:** a reproducible repository baseline with no committed secrets.

## M1 — Reliable Goose ACP foundation

**Implementation:** substantially present in source. **Verification:** still open.

- [x] Detect the Goose executable and report actionable setup errors.
- [x] Launch Goose in ACP mode using the official Rust SDK.
- [x] Initialize stable ACP v1 and create sessions with an absolute workspace path.
- [x] Stream assistant text and agent activity into the UI.
- [x] Surface permission requests and reject unknown permission option IDs.
- [x] Provide a cancellation path.
- [ ] Build and run a clean development install on the target Apple Silicon Mac.
- [ ] Complete a real prompt round-trip with the configured Goose provider.
- [ ] Verify process cleanup after completion, cancellation, app close, and abnormal exit.
- [ ] Add a deterministic ACP integration test that exercises the app/backend boundary.

**Exit:** a repeatable native build that completes a real request, streams output, handles permission choices safely, cancels correctly, and shuts down cleanly.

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
- [ ] Verify that local transcripts and agent-side history remain consistent after failures.

**Exit:** a multi-turn chat that can be reopened safely, handles agent capabilities honestly, and gives the user clear control over tool requests.

## M3 — Companion identity and profile experience

**First vertical slice:** the development branch now contains a local companion library and profile metadata editor.

- [x] Define the first versioned profile data contract: name, tagline, description, personality notes, tags, optional avatar path, and voice ID.
- [x] Persist profiles in Miyori-owned SQLite storage through Rust commands and a schema migration.
- [x] Add a searchable local companion library with create, edit, and delete flows.
- [x] Add JSON profile import/export and backend validation.
- [x] Keep profile records separate from Goose provider credentials and private agent configuration.
- [ ] Associate the selected profile with a conversation/session and restore that selection on restart.
- [ ] Map supported profile instructions into Goose through a documented session/configuration surface, with an explicit preview of what will be sent.
- [ ] Add native Apple Silicon verification for profile CRUD, migration, import/export, and app restart.
- [ ] Add avatar asset picking/validation after a renderer format is selected.

**Current limitation:** this slice stores identity metadata only. It does not yet change Goose's system instructions, model/provider configuration, permissions, avatar rendering, or voice playback. The UI states this directly.

**Exit:** a user can create, edit, select, export, and use a companion profile in a chat session without exposing credentials or changing agent permissions.

## M4 — Avatar, voice, and inspectable customization

- [ ] Prototype a renderer adapter with a deliberately small API.
- [ ] Evaluate VRM first as an importable avatar format; compare Live2D only after SDK and redistribution terms are reviewed.
- [ ] Import user-owned avatar files without bundling copyrighted characters.
- [ ] Add explicit voice-provider configuration and clear fallback/error behavior.
- [ ] Add user-inspectable Miyori memory with edit, export, and delete controls.
- [ ] Expose supported Goose agent/provider configuration without writing undocumented Goose internals.
- [ ] Add a skill catalog with explicit install, provenance, and permission boundaries.

**Exit:** one companion can be personalized visually and behaviorally, with data ownership and permissions visible to the user.

## M5 — macOS preview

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
- Cloud account system or cross-device sync.
- Multi-agent orchestration framework.
- Arbitrary downloaded executable plugins.
- Built-in local model hosting or model training.
- Mobile clients.

Revisit these only when a working user journey demonstrates a real need.
