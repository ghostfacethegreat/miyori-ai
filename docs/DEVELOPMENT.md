# macOS development setup

The first verification target is an Apple Silicon Mac with 8 GB unified memory. The core chat path should not require local model hosting, a voice model, or an avatar renderer.

## Prerequisites

- macOS and Xcode Command Line Tools.
- Git and GitHub CLI for repository work.
- Node.js 22 or later.
- pnpm 10 or later.
- Rust stable toolchain.
- Goose CLI installed and configured with a model provider.

Check the current environment:

~~~bash
xcode-select -p
git --version
gh --version
node --version
pnpm --version
rustc --version
cargo --version
goose --version
~~~

If Command Line Tools are missing:

~~~bash
xcode-select --install
~~~

Install only missing tools. Do not reinstall Goose or overwrite its existing configuration just for Miyori.

## Start the app

From the repository root:

~~~bash
./scripts/dev-mac.sh
~~~

The helper checks Node, pnpm, Rust, and Command Line Tools; installs project-local JavaScript dependencies; creates the Rust lockfile if it is missing; discovers Goose; and starts Tauri. It does not install Goose globally or modify the user's provider configuration.

To run the steps manually:

~~~bash
pnpm install
cargo generate-lockfile --manifest-path src-tauri/Cargo.toml
pnpm tauri dev
~~~

The first native build compiles Rust dependencies and can take longer than later launches.

If Goose is installed outside the process PATH, provide its absolute path:

~~~bash
GOOSE_BINARY="/absolute/path/to/goose" ./scripts/dev-mac.sh
~~~

The application can open without Goose, but agent chat remains disconnected until Goose is installed and configured.

## Verify the first conversation

1. Confirm the Goose status is available in the sidebar.
2. Create a session and select a narrow workspace folder.
3. Send a small prompt that does not require tool access.
4. Confirm streamed assistant text appears.
5. Start a second turn in the same session and confirm context behaves as expected.
6. When a permission request appears, inspect it and choose one of the offered options.
7. Test rejection and the stop control.
8. Close and reopen the app; check local session and transcript behavior.
9. Repeat with a deliberately unavailable Goose path to verify the error message.

A workspace is a working directory, not a security sandbox. Goose tools run with the local permissions of the Goose process.

## Commands

Frontend:

~~~bash
pnpm test
pnpm build
~~~

Rust:

~~~bash
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --all-features -- -D warnings
~~~

Run checks relevant to every change. Run all frontend and Rust checks before declaring a milestone complete. A real-provider integration test and a native UI smoke test must be reported separately from unit tests.

## Troubleshooting

- **Goose is not detected:** run which goose and set GOOSE_BINARY to the absolute executable path.
- **Goose starts in Terminal but not from the desktop app:** GUI apps can inherit a shorter PATH. Set GOOSE_BINARY explicitly.
- **The provider is not configured:** verify Goose directly in Terminal using its own setup flow. Miyori does not replace Goose credential management.
- **A permission prompt does not receive an answer:** the request may have expired or the session may have closed. Retry the prompt and check the visible error.
- **A session does not resume after restart:** not every ACP agent advertises load/resume capability. Treat this as agent-specific; a stored ID does not guarantee remote history recovery.
- **The selected workspace is inaccessible:** choose a folder the current user can read and write.

## Hardware constraints

Use hosted inference or an already configured Goose provider for early testing. Keep the avatar renderer, speech recognition, and TTS optional until the core app is reliable. Measure startup time, CPU, and memory before enabling heavyweight runtimes by default.

## Security reminders

Never put provider keys in source code, frontend state, logs, screenshots, or Git commits. Never treat a selected workspace or permission dialog as a complete operating-system sandbox.
