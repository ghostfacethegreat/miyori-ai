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
- [x] Installation site, installer script, release and Pages workflows
      (deployment completes with the first `main` merge + `v*` tag).
- [x] Frontend and Rust unit tests.
- [x] Hands-free voice conversation: browser speech recognition
      (push-to-talk + hands-free auto-send/resume), barge-in, browser TTS,
      optional ElevenLabs neural speech via a server-side proxy.
- [x] Image attachments and camera snapshots for vision-capable models.
- [x] Terminal chat on the shared engine (`--agent`, agents/skills/memory
      identical to the browser).
- [x] Browser-usable server-token auth (prompt on 401, guarded avatars).
- [x] Secret-free data export (`miyori export`, `GET /api/export`).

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
- [ ] Add session import and a documented data-deletion flow.
- [ ] Package systemd/launchd service examples for self-hosting.
- [ ] Multi-companion conversations: several companions in one session with
      a turn orchestrator (explicit turn limits, shared context, no loops).
- [ ] First real tools with the permission flow: server-held approvals
      (never auto-approved), starting with memory read/write tools.
- [ ] Wire optional neural speech into spoken replies (today it backs the
      test-voice button; browser TTS remains the free default).

## Later

- [ ] Hosted-account and cross-device sync design, with real infrastructure and
      a security review before any code ships.
- [ ] Multi-user self-hosting with per-user data isolation.
- [ ] A reviewed skill sandbox, if a safe execution boundary can be proven.
- [ ] Linux and Windows release artifacts after real platform testing
      (Linux x86_64 builds in CI; Windows has no artifact yet).
- [ ] WebXR companion viewing and approved game/app integrations — investigated
      and designed, never promised as universal control.
- [ ] Continuous opt-in camera perception beyond user-sent snapshots.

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
