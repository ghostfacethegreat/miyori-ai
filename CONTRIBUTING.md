# Contributing to Miyori

Thanks for helping build Miyori. The project is early, so focused contributions and clear technical discussions are more useful than large speculative rewrites.

## Before starting

1. Read `README.md`, `AGENTS.md`, `docs/ARCHITECTURE.md` and `docs/ROADMAP.md`.
2. Check open issues and discussions before starting duplicate work.
3. For significant changes, open an issue first and describe the problem, proposed approach and test plan.
4. Do not submit copied Goose, avatar, voice, font or model assets without confirming their license and attribution requirements.

## Current technical baseline

- Tauri 2 + Rust backend.
- React + TypeScript + Vite frontend.
- Goose over stable ACP v1 using the official Rust SDK.
- pnpm and Cargo for dependency management.

## Pull requests

- Keep one PR focused on one outcome.
- Include tests for protocol and state changes.
- Explain how you tested and on which platform/device.
- Include screenshots or a short recording for UI changes when useful.
- Do not commit secrets, user data, API keys, model weights or private avatar assets.
- Do not silently broaden the workspace or tool permissions.

## Suggested areas

- ACP session persistence and session recovery after M1 is verified.
- Permission approval UI with explicit ACP choice handling.
- Tool activity timeline and accessible chat streaming.
- macOS diagnostics and Goose executable discovery.
- Avatar renderer evaluation and licensing research.
- Companion profile schema and migration tests.
- Accessibility, onboarding and clean-install testing.

## Branch names

Use `feat/`, `fix/`, `docs/` or `test/` prefixes, followed by a short description.
