# macOS development setup

The first verification target is an Apple Silicon Mac with 8 GB unified memory. The core chat path should not require local model hosting, a voice model, or an avatar renderer.

## Prerequisites

- macOS and Xcode Command Line Tools.
- Git and GitHub CLI for repository work.
- Node.js 22 or later.
- pnpm 10 or later.
- Rust stable toolchain.
- A reachable Goose ACP server for the default remote mode. Local Goose is only required when explicitly switching to local runtime mode.

Check the current environment:

~~~bash
xcode-select -p
git --version
gh --version
node --version
pnpm --version
rustc --version
cargo --version
# Only required for the optional local runtime:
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

The helper checks Node, pnpm, Rust, and Command Line Tools; installs project-local JavaScript dependencies; creates the Rust lockfile if it is missing; and starts Tauri. It does not install Goose globally or modify the user's provider configuration. Configure the remote ACP endpoint in Miyori Settings; the app does not host the agent server.

To run the steps manually:

~~~bash
pnpm install
cargo generate-lockfile --manifest-path src-tauri/Cargo.toml
pnpm tauri dev
~~~

The first native build compiles Rust dependencies and can take longer than later launches.

For local runtime mode only, if Goose is installed outside the process PATH, provide its absolute path:

~~~bash
GOOSE_BINARY="/absolute/path/to/goose" ./scripts/dev-mac.sh
~~~

In cloud-connected mode, agent chat works through the configured remote ACP server and does not need a local Goose binary. Local mode requires Goose to be installed and configured.


## Remote Goose server

Miyori's default runtime connects to a Goose server using the supported ACP HTTP/WebSocket transport. Follow the official [Goose ACP server guide](https://github.com/aaif-goose/goose/blob/main/documentation/docs/gdk/acp/index.md) to run the server and enable its shared-secret authentication.

- Expose the endpoint only through HTTPS/WSS with a valid TLS certificate.
- Configure a strong server secret out of band; never paste it into a URL or commit it to this repository.
- Enter the base URL, secret, and an absolute workspace path in Miyori Settings. The secret is kept in the OS credential store and is not returned to the UI.
- The workspace path is on the server. Make sure the remote Goose process can read and write it.
- Changing the endpoint or switching between remote and local mode resets saved remote session identifiers. The transcript stays in Miyori's local database. Restart Miyori after changing the runtime.

Miyori currently connects to a Goose server you control or a hosted provider. It does not provision or operate a first-party Miyori cloud runtime. Miyori itself is free; a hosted Goose server or selected model provider may charge separately. Use a local Goose runtime or a self-managed server to avoid a hosted-runtime bill, while checking any model provider's own pricing.

## Free built-in speech

Assistant replies use macOS's built-in Speech Synthesis Manager through the native /usr/bin/say service. No API key, provider account, cloud request, or Miyori credit is required. Speech runs locally and can be stopped from the reply control.

## Optional neural voice

ElevenLabs is an optional add-on, not a requirement for speaking replies.

1. Create an ElevenLabs API key in your own account only if you choose the neural voice test.
2. Open Miyori Settings and enter the API key, a voice ID from your account, and a supported speech model.
3. Save the settings. The API key is stored in the OS credential store; only the voice ID/model are kept in ordinary app settings.
4. Use Test voice to send the sample text to ElevenLabs. Miyori asks for confirmation first, and the request consumes credits from your provider account.

Miyori does not purchase credits or clone voices. The free system voice remains available without ElevenLabs. Neural speech is subject to the provider's data-retention policy and currently plays after the completed audio response has downloaded rather than progressively streaming chunks.

## Import an existing VRM (free)

1. Open VRM Studio.
2. Choose Import a VRM file and select a .vrm file already on your Mac.
3. Miyori validates the GLB container and copies the file into its local app-data avatars folder.

This path does not need an API key, upload the avatar, or use any provider credits.

## Assign a VRM to your companion

1. Import the VRM as above (or generate one).
2. Open **VRM Studio** or **Companions**, preview the file, and choose **Use as companion avatar**.
3. The path is validated (`.vrm`, exists, size cap, GLB v2 header) and saved to the profile's `avatarPath`.

The chat rail then renders the avatar with idle breathing, blinking, expression presets, and cursor look-at. Speaking motion is procedural: it is not synchronized to the audio waveform or duration.

## Chat without Goose (optional on-device fallback)

Remote Goose remains the default. If no Goose runtime is configured, Miyori can talk to a local [Ollama](https://ollama.com) server that you already installed:

1. Install Ollama and pull a small model yourself, for example `ollama pull llama3.2:3b`. Miyori never downloads or bundles models.
2. Start the server (`ollama serve`) or use **Start local model** in the app.
3. Send a message. Miyori creates a `local://companion` session, streams the reply, and stores it in the same SQLite transcript store.

This path sends text only to `http://127.0.0.1:11434` on your Mac. It cannot run tools, browse the web, or perform real-world actions.

## Connect a free-first model provider

1. Open **Settings → Model providers**.
2. Paste an OpenRouter API key. It is stored in the OS keyring, never in SQLite, logs, or profile exports.
3. Choose **Refresh free models**. Miyori reads the live catalog and lists models whose reported input and output prices are both zero.
4. Select a model with **Use** or **Test key**.

Free models depend on the provider's current limits and can disappear. Miyori never switches to a paid model on its own. Gemini, DeepSeek, Hugging Face and custom OpenAI-compatible endpoints are modelled in the connection table but not connected yet.

## Choose a VRM stage background

With a companion avatar visible in the chat rail, use the **Scene** swatches under the avatar. Six presets are available:

| Id | Mood |
|---|---|
| `aurora` | Original violet glow (default) |
| `night` | Deep blue sky with stars |
| `sunset` | Warm golden-hour gradient |
| `sakura` | Soft blossom light |
| `city` | Green night streets, matched to the mascot |
| `studio` | Neutral portrait lighting |

The choice is saved in local storage and applied to the chat rail, the VRM Studio preview, and the app shell wash. Backgrounds are plain CSS painted behind a transparent canvas, so they add no texture downloads and no extra render passes. Lighting is per-background and stays neutral enough that skin tones do not turn green.

## Optional in-app image-to-VRM generation

1. Create a Riggle API key in the provider's developer account and purchase API tokens there if you choose to use the service.
2. Open **VRM Studio**, save the Riggle key, and check the displayed account balance.
3. Select one PNG/JPG reference image of a single full-body humanoid character, standing and facing forward, with arms visible. Maximum image size is 20 MB.
4. Confirm the explicit generation dialog. The current provider charge is 25 API tokens per image. Riggle has no free API-token tier; Miyori never purchases token packs.
5. Keep VRM Studio open while it polls the conversion. On success, the VRM 1.0 file and expression-preview video (when available) are saved under Miyori's app-data avatars folder.

This generator is optional. You can skip it and import an existing VRM for free as described above. The generator accepts an image, not a text prompt. Only the selected image is uploaded, and only after you confirm the paid conversion. Failed conversions are reported with the provider's refund status. The conversion workflow, expression-video preview, interactive 3D viewport, and direct companion-profile assignment are implemented. Orbit controls and material/color editing remain open.

## Verify the first conversation

1. Open Settings and enter a remote ACP base URL, the Goose server secret, and an absolute workspace path that exists on the server.
2. Use HTTPS or WSS for any non-local endpoint. The client appends the standard /acp path when needed.
3. Confirm that the remote runtime status is ready.
4. Create a session and confirm that the displayed workspace path is on the remote server, not the Mac.
5. Send a prompt that does not require tool access and verify streamed text.
6. Test a second turn, agent permission prompts, rejection, and cancellation.
7. Restart Miyori and verify the app reconnects while local UI transcripts remain available.
8. Switch to local Goose only when deliberately testing the local mode.
9. Test an invalid endpoint and invalid secret; errors must not reveal the saved secret.

A remote workspace is a server-side working directory, not a sandbox created by Miyori. Remote Goose tools execute with the permissions and isolation policy of the agent server. Only connect to a server you control or trust.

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

# Live checks that need a running Ollama server with an installed model,
# plus the public OpenRouter catalog:
cargo test --manifest-path src-tauri/Cargo.toml -- --ignored
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --all-features -- -D warnings
~~~

Run checks relevant to every change. Run all frontend and Rust checks before declaring a milestone complete. A real-provider integration test and a native UI smoke test must be reported separately from unit tests.

## Troubleshooting

- **Remote agent is not configured:** open Settings and enter the server's public HTTPS/WSS ACP URL, shared secret, and remote workspace path.
- **Remote connection is rejected:** verify the server secret, TLS certificate, server reachability, and ACP endpoint path. Do not put secrets in URL query strings.
- **Remote workspace is missing:** the path must exist on the agent server and be accessible to the Goose process.
- **Local Goose is not detected:** run which goose and set GOOSE_BINARY to the absolute executable path.
- **Goose starts in Terminal but not from the desktop app:** GUI apps can inherit a shorter PATH. Set GOOSE_BINARY explicitly.
- **The provider is not configured:** verify the selected Goose server's provider setup using its own administrative flow. Miyori does not replace server credential management.
- **A permission prompt does not receive an answer:** the request may have expired or the session may have closed. Retry the prompt and check the visible error.
- **A session does not resume after restart:** not every ACP agent advertises load/resume capability. Treat this as agent-specific; a stored ID does not guarantee remote history recovery.
- **The selected workspace is inaccessible:** choose a folder the current user can read and write.

## Hardware constraints

Use a remote Goose server for the default test path; no local model hosting is needed. An optional on-device fallback talks to a local Ollama server only when the user starts it, and it never downloads models on its own. Keep voice synthesis, VRM generation, and the 3D rail independently switchable. The image-to-VRM conversion runs in the cloud. The 3D renderer loads lazily and pauses when hidden. Measure startup time, CPU, and memory before enabling heavyweight avatar runtimes by default.

## Security reminders

Never put provider keys in source code, frontend state, logs, screenshots, or Git commits. Never treat a selected workspace or permission dialog as a complete operating-system sandbox.
