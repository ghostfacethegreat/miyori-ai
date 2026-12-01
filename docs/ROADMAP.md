# Development roadmap

## M0 — Repository and engineering baseline

- [x] Define Miyori / Goose ownership boundary.
- [x] Add initial Tauri 2 + React + TypeScript scaffold.
- [x] Add initial GitHub documentation, contribution rules and issue templates.
- [x] Publish `ghostfacethegreat/miyori-ai`.
- [x] Generate and commit `pnpm-lock.yaml` and `Cargo.lock` from the target Mac.
- [x] Add CI after lockfiles exist.

**Exit:** public repository with reproducible dependency resolution and no secrets.

## M1 — Goose ACP proof (in progress)

- [x] Detect Goose executable and report actionable setup errors.
- [x] Launch Goose in ACP mode as a child process using the official Rust ACP SDK.
- [x] Initialize stable ACP v1 and create a session using an absolute workspace path.
- [x] Send a prompt and stream assistant text events into the UI.
- [x] Surface permission requests and fail closed by cancelling them.
- [x] Send an ACP cancellation notification from the stop control.
- [ ] Build and run on the target Apple Silicon Mac.
- [ ] Confirm a real prompt round-trip with the user's configured Goose provider.
- [ ] Verify process cleanup on completion, cancellation, app close and abnormal exit.
- [ ] Add an integration test using a deterministic ACP test agent.

**Exit:** a reproducible native build that completes a real Goose request, streams text, cancels correctly, and never silently approves tool permissions.

## M2 — Persistent companion chat (in progress)

- [ ] Keep a Goose ACP connection alive while Miyori is open.
- [ ] Support multiple turns within one session.
- [ ] Save and resume supported Goose session IDs.
- [ ] Add session list / new session / close session flows.
- [ ] Add a real permission approval dialog with explicit allow-once, allow-always and reject choices supported by the agent.
- [ ] Show tool execution status and recoverable errors.

**Exit:** an interactive multi-turn chat with visible, user-controlled tool permissions.

## M3 — Companion identity and avatar spike

- [ ] Define a versioned companion profile format.
- [ ] Let users edit a companion name and persona.
- [ ] Prototype a renderer adapter with the placeholder first.
- [ ] Compare Live2D and VRM rendering options and their commercial redistribution terms.
- [ ] Import a local user-owned model without bundling copyrighted character assets.

**Exit:** one custom companion profile can be selected and displayed without breaking the chat path.

## M4 — Customization and local data

- [ ] Multiple companion profiles.
- [ ] Agent profile creation and supported Goose configuration mapping.
- [ ] Provider setup and configuration surfaces.
- [ ] User-inspectable memory with edit/export/delete controls.
- [ ] Skill catalog with explicit install and permission boundaries.
- [ ] SQLite schema and migrations only after the data model is approved.

**Exit:** customization is persistent, inspectable and reversible.

## M5 — macOS preview

- [ ] Onboarding and diagnostics.
- [ ] Automated tests and clean-install validation.
- [ ] Accessibility and keyboard navigation.
- [ ] Dependency and license audit.
- [ ] Code-signing/notarization plan and reproducible release workflow.

**Exit:** a documented preview build with known limitations. App Store submission is a separate decision, not a guaranteed result.

## Not in the first preview

No marketplace, mobile app, multi-agent orchestration framework, arbitrary downloaded executable plugins, cloud sync, local model hosting, or custom model training. Revisit these after the single-companion Goose flow is stable.
