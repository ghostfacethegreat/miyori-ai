# Roadmap

This file is the short public roadmap. The detailed engineering roadmap lives
in [docs/ROADMAP.md](docs/ROADMAP.md).

## Now

- Browser application and CLI as the only product interfaces.
- Local Ollama chat, provider chat, companions, agents, skills and memory.
- VRM import and rendering, with expressions that follow the conversation.
- Hands-free voice conversation (browser speech recognition + TTS) and
  image/camera attachments for vision-capable models.
- Server-token protection for self-hosted deployments.

## Next

- Migrate the remote Goose/ACP agent runtime from the legacy desktop shell to
  the shared server so browser and CLI users get agent tools with the same
  explicit permission flow.
- Hosted-account and cross-device sync design (requires real infrastructure and
  a security review before any code ships).
- End-to-end browser tests in CI.
- A complete light theme; the current visual system is dark-first.
- Signed release artifacts for macOS, Linux and Windows once each platform is
  actually tested.

## Later

- Multi-companion conversations with a turn orchestrator, and the first
  permissioned tools (memory read/write) on the shared engine.
- WebXR viewing and approved game/app integrations; continuous opt-in camera
  perception.
- Mobile-friendly companion experience refinements.
- A public skill registry with a reviewed sandbox, if a safe execution boundary
  can be demonstrated.
- Multi-user self-hosting with per-user data isolation.

## Explicitly not planned

- A paid-only Miyori.
- A return to a desktop-only product.
- Fake features, invented statistics, or auto-approved tool permissions.
