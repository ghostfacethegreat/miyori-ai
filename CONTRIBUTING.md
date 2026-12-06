# Contributing to Miyori

Thanks for helping build Miyori. The project is in pre-alpha, so focused contributions and reproducible bug reports are more valuable than broad rewrites.

## Before starting

1. Read README.md, AGENTS.md, docs/ARCHITECTURE.md, docs/DEVELOPMENT.md, and docs/ROADMAP.md.
2. Check open issues and pull requests before starting duplicate work.
3. For a significant feature, describe the user problem, proposed vertical slice, acceptance criteria, and test plan before implementation.
4. Do not submit copied Goose code, Character.AI assets, avatar models, voices, fonts, or artwork without verifying licensing and attribution.

## Current technical baseline

- Browser application served by a Rust HTTP server (Axum).
- `miyori` CLI sharing the same service layer and SQLite database.
- React + TypeScript + Vite frontend through `src/lib/bridge.ts`.
- Local Ollama chat and OpenAI-compatible provider chat.
- Companions, agents, built-in skills, scoped memory and VRM rendering.
- The Tauri desktop shell is an optional legacy Cargo feature, not the product.

## Good first contributions

- End-to-end browser tests for the main chat journey.
- Provider integration tests behind an explicit API key.
- ACP agent-runtime migration from the legacy desktop shell to the server.
- Accessible profile editor and chat navigation.
- Session export/import and a documented data-deletion flow.
- VRM renderer improvements and asset-license documentation.
- Diagnostics and onboarding polish across macOS and Linux.

## Pull requests

- Keep one PR focused on one user-visible outcome.
- Include tests for protocol, persistence, and state changes.
- Explain the commands you ran and the platform used.
- Include genuine screenshots or a short recording for UI changes when practical.
- Update the README, roadmap, and architecture docs when project behavior changes.
- Do not commit secrets, user data, model weights, or private character assets.
- Do not silently broaden the workspace or tool permissions.

## Branch names

Use feat/, fix/, docs/, or test/ followed by a short description.

## Reporting

A pull request should state the problem, the behavior changed, the verification performed, and remaining limitations. Do not claim that a native integration test passed unless it was actually run.
