# Miyori coding-agent instructions

You are contributing to **Miyori**, an open-source AI companion and agent platform.

## Interfaces

Miyori has exactly two product interfaces:

1. **Browser application** served by the Rust HTTP server (`src-tauri/src/web.rs`).
2. **`miyori` CLI** (`src-tauri/src/cli.rs`).

Both share the Rust service layer and one SQLite database. The legacy Tauri
desktop shell (`desktop.rs`, `acp.rs`) is behind the `desktop` Cargo feature, is
not built by default, and must not receive new features. Its remaining ACP
functionality is being migrated to the shared server.

## Current implementation

- Axum server with JSON API, SSE events, static browser app and optional bearer-token auth.
- Local Ollama chat and OpenAI-compatible provider chat, streamed and persisted.
- Companion profiles, active companion, agents, built-in skills and scoped memory.
- Provider catalog and private secret storage.
- VRM upload, validation, assignment and Three.js rendering.
- CLI commands: start/serve, chat, ask, companion, agents, skills, memory, config, auth, sessions, history, models, status, doctor, update, version.
- Legacy desktop: remote Goose ACP, OS keyring, native speech, paid VRM generation.

## Workflow

1. Inspect the branch, recent commits, tests and relevant source before editing.
2. Read `README.md`, `docs/ARCHITECTURE.md`, `docs/DEVELOPMENT.md`, `ROADMAP.md` and this file. Code and real test output beat stale docs.
3. Write down one narrow vertical slice and its acceptance checks.
4. Trace the whole path: browser/CLI → API or service → SQLite/provider → visible result.
5. Reuse existing modules. Do not split files or add crates to make the tree look bigger.
6. Add tests for state transitions, validation, migrations, permissions and failure paths.
7. Run `pnpm test`, `pnpm build`, `cargo test`, `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` before handoff.
8. Update the docs and roadmap in the same change when behavior changes.

## Safety and privacy

- Never commit API keys, tokens, databases, chat logs, memory or private avatars.
- Never auto-approve a tool permission request.
- Secrets go in the private `0600` secrets file or a documented environment variable, never SQLite or the browser.
- Do not serve arbitrary filesystem paths from the HTTP server.
- Do not execute downloaded skill or avatar code.
- A workspace is a working directory, not an OS sandbox.
- Do not bind the server beyond loopback without `MIYORI_SERVER_TOKEN`.
- Respect every dependency, model, voice, font and asset license.

## Definition of done

- The user-visible path works end to end.
- Tests cover the changed behavior.
- Build, test, format and lint commands have actually been run.
- Documentation matches the code.
- Limitations are stated without exaggeration.

## Handoff

Report the user-visible outcome, files changed, commands run with real results,
known limitations, and the next smallest high-value task. Never claim completion
or test success without evidence.
