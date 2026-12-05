# Contributing to Miyori

Thanks for helping build Miyori. The project is in pre-alpha, so focused contributions and reproducible bug reports are more valuable than broad rewrites.

## Before starting

1. Read README.md, AGENTS.md, docs/ARCHITECTURE.md, docs/DEVELOPMENT.md, and docs/ROADMAP.md.
2. Check open issues and pull requests before starting duplicate work.
3. For a significant feature, describe the user problem, proposed vertical slice, acceptance criteria, and test plan before implementation.
4. Do not submit copied Goose code, Character.AI assets, avatar models, voices, fonts, or artwork without verifying licensing and attribution.

## Current technical baseline

- Tauri 2 desktop application.
- React + TypeScript + Vite frontend.
- Rust backend.
- Goose through stable ACP v1 and the official Rust SDK.
- SQLite for Miyori-owned session and transcript persistence.
- pnpm and Cargo for dependency management.

## Good first contributions

- Native Apple Silicon clean-install and real-provider verification.
- ACP process cleanup and deterministic integration tests.
- Multi-turn and restart edge-case coverage.
- Companion profile schema and local profile library.
- Accessible profile editor and chat navigation.
- VRM renderer evaluation and asset-license documentation.
- User-inspectable memory and export/delete controls.
- macOS diagnostics and onboarding.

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
