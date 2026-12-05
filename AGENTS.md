# Miyori coding-agent instructions

You are contributing to **Miyori**, an open-source, macOS-first desktop AI companion built around Goose through the stable Agent Client Protocol (ACP).

## Current project state

The repository already contains:
- Tauri 2 desktop shell.
- React + TypeScript + Vite frontend.
- Rust application backend.
- Goose discovery and stable ACP v1 integration.
- Reusable ACP connection and managed session state.
- SQLite-backed local session and transcript persistence.
- Session creation, selection, listing, and closing.
- Streamed assistant text, agent activity, cancellation, and a permission decision flow.

Do not follow older comments or documentation that describe the project as only a one-shot M1 scaffold. Inspect the current implementation first. Native Apple Silicon clean-install and real-provider end-to-end checks remain important verification gates.

## Product boundary

- **Miyori owns:** desktop UX, companion identity, profiles, avatar presentation, user-facing settings, and Miyori-owned memory.
- **Goose owns:** model/provider execution, agent loop, tool execution, MCP extensions, and its own session runtime.
- **ACP is the boundary:** use the official stable v1 Rust SDK. Do not hand-roll JSON-RPC framing, fork Goose, or depend on undocumented Goose internals.

## Product direction

Build a private companion experience with three connected surfaces:

1. **Companion library:** searchable local cards with name, avatar, tagline, tags, and truthful status.
2. **Companion profile:** identity, personality, avatar, voice, and supported configuration in one inspectable view. A selected companion's identity and personality are included as user-context in each chat prompt.
3. **Conversation:** reliable remote-first sessions, clear activity, accessible streaming, and explicit permission decisions.

Use discoverability, identity cards, profile detail, and progressive customization as product inspiration. Do not copy Character.AI branding, assets, private code, or public engagement mechanics. Miyori's first preview is cloud-connected by default: the desktop client connects to a hosted or self-managed Goose ACP runtime. Local Goose is an explicit opt-in alternative, not the default product direction. Do not invent follower counts, chat counts, trending rankings, or a social feed.

Use the engineering lesson from small companion projects: keep agent execution, profile configuration, voice, and avatar rendering behind clear boundaries. Apply that principle to the existing Rust/Tauri/React stack; do not introduce Python or replace the current stack.

## Engineering workflow

1. Inspect the current branch, recent commits, open PRs, issues, tests, manifests, and relevant source files before editing.
2. Read README.md, docs/ARCHITECTURE.md, docs/DEVELOPMENT.md, docs/ROADMAP.md, and this file. Treat code and test results as the source of truth when docs disagree, then fix stale docs.
3. Define one narrow vertical slice with an acceptance checklist before implementation.
4. Trace the whole path: UI state → Tauri command/event → Rust service → ACP/SQLite → user-visible result.
5. Prefer focused modules and small components when they improve readability. Do not split files or add crates only to make the directory tree look larger.
6. Reuse existing dependencies unless a new dependency has a clear, measured benefit.
7. Keep profile, memory, and UI-owned data separate from Goose-owned credentials and internal files.
8. Add tests for state transitions, validation, permission decisions, cancellation, migrations, and failure paths.
9. Run relevant checks, then run the full frontend and Rust checks before handoff whenever the environment supports them.
10. Update the roadmap and documentation in the same change when behavior or project status changes.

## Safety and privacy

- Never commit API keys, OAuth tokens, Goose configuration, chat logs, personal memory, or private avatar/voice assets.
- Never auto-approve a tool permission request.
- Only return permission option IDs that the connected agent actually offered.
- Cancel pending permission requests on timeout, shutdown, and session teardown.
- A selected workspace is a working directory, not a complete OS sandbox.
- Do not silently broaden a workspace to the user's home directory.
- Do not execute arbitrary downloaded skills, plugins, or avatar scripts.
- Respect all third-party dependency, model, voice, font, and asset licenses.

## Performance constraints

The first verification target is an Apple Silicon Mac with 8 GB unified memory. Keep the application responsive and avoid requiring local model hosting, large model downloads, or an always-on avatar renderer for the core chat path. Remote Goose is the default; local Goose is optional. Measure memory and startup cost before adding heavyweight runtimes.

## Definition of done

A task is not complete until:
- The user-visible path works end to end.
- Tests cover the changed behavior.
- Relevant build, test, format, and lint commands have been run.
- Documentation and roadmap match the code.
- Known limitations are stated without exaggeration.

## Handoff format

Report:
- User-visible outcome.
- Files changed.
- Tests and commands run with actual results.
- Known limitations or blockers.
- The next smallest high-value task.

Never claim completion or test success without evidence.
