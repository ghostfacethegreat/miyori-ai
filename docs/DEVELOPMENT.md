# Development

Miyori targets an Apple Silicon Mac with 8 GB unified memory as its first verification machine, and its browser server and CLI are plain cross-platform Rust. The core chat path does not require a local model, a voice model or an avatar renderer.

## Prerequisites

- Rust stable (`rustup` recommended).
- Node.js 22+ and pnpm 10+ for the browser app.
- Optional: [Ollama](https://ollama.com) for free local chat.
- Optional: Xcode Command Line Tools only if you build the legacy desktop shell.

```bash
rustc --version
cargo --version
node --version
pnpm --version
ollama --version   # optional
```

## Quick start

```bash
pnpm install
pnpm build                       # type check + production browser bundle
cargo run --manifest-path src-tauri/Cargo.toml --bin miyori -- serve
```

Open <http://127.0.0.1:8787>.

For a terminal-only session:

```bash
cargo run --manifest-path src-tauri/Cargo.toml --bin miyori -- chat
```

With Ollama running and a model installed:

```bash
ollama pull llama3.2:3b
```

## Live frontend development

Run the Rust server and Vite together. Vite proxies nothing by default, so the
browser build talks to the same origin; for split development, start the server
with `MIYORI_DEV=1` to allow the local Vite origin through CORS.

```bash
# terminal 1
MIYORI_DEV=1 cargo run --manifest-path src-tauri/Cargo.toml --bin miyori -- serve

# terminal 2
pnpm dev
```

The Vite dev server runs at <http://127.0.0.1:1420>. API requests are relative,
so use the built app served by Rust unless you add a proxy to `vite.config.ts`.

## Checks

```bash
pnpm test
pnpm build
cargo test --manifest-path src-tauri/Cargo.toml
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
```

Report the commands you ran and their actual output. Do not claim a test passed
without running it.

## Configuration

| Variable | Purpose |
|---|---|
| `MIYORI_DATA_DIR` | Database and secrets directory |
| `MIYORI_HOST`, `MIYORI_PORT` | Browser server bind address |
| `MIYORI_SERVER_TOKEN` | Required for a non-loopback bind |
| `MIYORI_OLLAMA_URL` | Local Ollama address |
| `MIYORI_MODEL` | Default local model |
| `MIYORI_WEB_DIST` | Location of the built browser app |
| `MIYORI_OPENROUTER_API_KEY` | Provider key without the secrets file |

Data defaults to `~/Library/Application Support/com.ghostfacethegreat.miyori`
on macOS, `$XDG_DATA_HOME/com.ghostfacethegreat.miyori` on Linux, and
`%APPDATA%\com.ghostfacethegreat.miyori` on Windows.

Never commit a real `.env`, a secrets file, a database, a chat log or an avatar
you do not have the right to redistribute.

## Provider setup

In the browser: **Settings → Model providers**, paste an OpenRouter key, save,
refresh the free catalog, choose a model, then **Chat with …**.

Or in the terminal:

```bash
miyori auth set openrouter
miyori config show
```

Keys are stored in the private secrets file (or the environment override) and
are never returned to the frontend.

## VRM development

`@pixiv/three-vrm` is the rendering foundation. Import a `.vrm` or `.glb` file
from the companion library or VRM Studio. Uploads are validated as binary glTF
2 and stored under the data directory's `avatars/` folder. Image-to-VRM
generation is a paid external provider and remains desktop-only.

## Legacy desktop shell

The Tauri shell is no longer part of the default build:

```bash
cargo check --manifest-path src-tauri/Cargo.toml --features desktop
pnpm desktop
```

It exists only until the remote Goose/ACP runtime is migrated. Do not add new
features to it.

## Troubleshooting

- **`ollama offline`** — start Ollama with `ollama serve` and pull a model.
- **Port already in use** — another Miyori server is running, or set `MIYORI_PORT`.
- **Blank browser page** — run `pnpm build`; the server serves `dist/`.
- **`miyori doctor`** prints the data directory, database, model, browser build,
  port, provider and git status without ever printing a secret.
