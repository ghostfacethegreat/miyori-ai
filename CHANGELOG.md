# Changelog

All notable changes to Miyori are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

## [0.2.0] — 2026-12-05

### Added

- A browser application served by Miyori's own Rust HTTP server, sharing the
  SQLite database and service layer with the CLI.
- A browser bridge replacing every Tauri-specific frontend call with HTTP and
  server-sent events.
- `miyori` CLI commands for the server, agents, skills, memory, configuration,
  credentials, diagnostics and update checks.
- Provider-backed chat through OpenAI-compatible endpoints (OpenRouter and
  custom base URLs) alongside local Ollama chat.
- Agents, scoped memory and a prompt-only built-in skill registry.
- Agent editing, skill assignment, and agent-specific model preferences.
- Local model selection in the composer.
- Portable data export from the CLI (`miyori export`) and the browser
  (`GET /api/export`), excluding API keys.
- Optional neural speech through a server-side ElevenLabs proxy using the
  user's own key; the browser's built-in voice remains the free default.
- VRM avatar upload, validation, assignment and browser rendering.
- Responsive browser layouts, an installation website, an installer script,
  and release/deployment workflows.

### Changed

- The product interfaces are now browser and CLI only.
- The Tauri desktop shell is an optional legacy Cargo feature and is no longer
  built by default.
- Secrets outside the desktop shell are stored in a private `0600` file rather
  than SQLite or the browser.

### Security

- The HTTP server binds to loopback by default and refuses a non-loopback bind
  without `MIYORI_SERVER_TOKEN`.
- Avatar uploads are size-limited and validated as binary glTF 2.
- Arbitrary downloaded skill code is never executed.

## [0.1.0] — 2026-11-30

Initial pre-alpha source release: Tauri desktop shell, Goose ACP integration,
persistent sessions, companion profiles and VRM rendering.
