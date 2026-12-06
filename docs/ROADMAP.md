# Miyori development roadmap

Miyori's product direction is final: **browser application + `miyori` CLI**.
The Tauri desktop shell is legacy and feature-gated. Milestones below are
ordered by what actually unblocks users.

## Done

- [x] Shared Rust service layer used by both interfaces.
- [x] Axum HTTP server with JSON API, SSE events, static app and optional token auth.
- [x] Browser bridge replacing all Tauri frontend calls.
- [x] `miyori` CLI: start/serve, chat, ask, companion, agents, skills, memory,
      config, auth, sessions, history, models, status, doctor, update, version.
- [x] Local Ollama chat, streamed and persisted.
- [x] OpenAI-compatible provider chat with private key storage.
- [x] Companion profiles and active companion.
- [x] Agents, built-in prompt-only skills and scoped memory.
- [x] OpenRouter catalog discovery and provider connections.
- [x] VRM upload, validation, assignment and browser rendering.
- [x] Responsive browser layout.
- [x] Installation site, installer script, release and Pages workflows.
- [x] Frontend and Rust unit tests.

## Next

- [ ] Migrate the remote Goose/ACP agent runtime from the legacy desktop shell
      into the shared server, preserving the explicit permission flow.
- [ ] Delete the desktop shell after that migration is tested.
- [ ] Add browser end-to-end tests (Playwright) for chat, companion, agent,
      skill, memory and VRM import.
- [ ] Add real-provider integration tests behind an explicit environment key.
- [ ] Verify a clean install from the release artifact on Apple Silicon.
- [ ] Publish the first signed release and confirm the installer and checksum.
- [ ] Deploy the installation site to GitHub Pages and verify every link.
- [ ] Add session export/import and a documented data-deletion flow.
- [ ] Package systemd/launchd service examples for self-hosting.

## Later

- [ ] Hosted-account and cross-device sync design, with real infrastructure and
      a security review before any code ships.
- [ ] Multi-user self-hosting with per-user data isolation.
- [ ] Voice input and progressive neural speech.
- [ ] A reviewed skill sandbox, if a safe execution boundary can be proven.
- [ ] Linux and Windows release artifacts after real platform testing.

## Legacy desktop backlog (frozen)

The following remain only in the feature-gated desktop shell and are not being
extended:

- Remote Goose ACP over HTTPS/WSS and local stdio.
- OS keyring credentials.
- Native macOS speech.
- Paid Riggle image-to-VRM generation.

## Exit criteria for 1.0

- A new user can install, configure a model, chat, create a companion and agent,
  and persist memory using only the browser or only the CLI.
- Every advertised command has a test or a documented external-credential check.
- No fake feature, fabricated statistic, auto-approved permission or committed
  secret.
- The install, update and uninstall paths are verified on the platforms the
  README names.
