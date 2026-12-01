# Instructions for coding agents

You are helping build Miyori, an open-source desktop AI companion that uses Goose as its agent engine through the Agent Client Protocol (ACP).

## Product boundary

- Miyori owns the desktop UI, companion profiles, customization, avatar presentation, and Miyori-specific settings.
- Goose owns agent execution, model-provider execution, tool execution, and its session runtime.
- Use the official stable ACP v1 Rust SDK for the current integration. Do not implement JSON-RPC framing by hand.
- Do not fork Goose or depend on undocumented internal APIs.

## Current milestone: M1, Goose ACP proof

The initial source scaffold exists. Build and verify the smallest real vertical slice:

1. Detect the Goose executable and report an actionable error if missing.
2. Launch Goose in ACP mode as a child process.
3. Initialize stable ACP v1 and start a session with an absolute, user-selected workspace directory.
4. Send a prompt and stream assistant text events into the UI.
5. Surface tool/permission events. Permission requests must fail closed until an explicit approval UI exists.
6. Handle cancellation, process exit, and app shutdown.
7. Confirm the app builds and runs on the target Apple Silicon Mac.

The current prototype intentionally starts a fresh Goose process and ACP session for each prompt. Do not add persistent session storage until M1 is verified.

## Engineering rules

- Read `README.md`, `docs/ARCHITECTURE.md`, and `docs/ROADMAP.md` before changing architecture.
- Inspect the existing repository before creating or replacing files.
- Prefer small, reviewable changes and explain the exact files changed.
- Write tests for protocol framing, session state, cancellation, and error paths.
- Run frontend tests/build and Rust format/test/clippy checks before reporting completion.
- Never claim a test passed unless you ran it and saw the result.
- Never commit provider keys, tokens, chat logs, memory files, personal data, or private character assets.
- Never auto-approve a tool permission request. Permission callbacks are not a sandbox; Goose tools may have the backend process's local access.
- Do not select the entire home directory as a workspace by default. Require the user to choose a folder.
- Do not download or bundle copyrighted avatar models, voices, fonts, or artwork.
- Avoid adding dependencies unless the task needs them; explain each new dependency.
- Do not run broad cleanup, destructive shell commands, or overwrite user configuration without explicit approval.

## Hardware constraints

The first target is an Apple Silicon Mac with 8 GB unified memory. Keep builds and runtime lean. Use hosted inference or an already available provider for initial tests; do not require a large local model.

## Reporting format

At the end of each task, report:

- What changed.
- Files changed.
- Commands/tests run and their actual results.
- Known limitations or blockers.
- The next smallest task.
