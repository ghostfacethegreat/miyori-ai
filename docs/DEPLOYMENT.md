# Deploying Miyori

Miyori is a single-user web server plus a CLI. There is no Miyori-operated
cloud service yet; you run it yourself or use a hosted runtime you control.

## Local

```bash
pnpm build
miyori start        # starts http://127.0.0.1:8787 and opens the browser
miyori serve        # starts the server without opening a browser
```

Data lives in Miyori's platform data directory (see `miyori doctor`).

## Self-hosted server

A non-loopback bind is refused unless a token is set:

```bash
export MIYORI_HOST=0.0.0.0
export MIYORI_PORT=8787
export MIYORI_SERVER_TOKEN="$(openssl rand -hex 32)"
miyori serve
```

Every API request must then send `Authorization: Bearer <token>`. The browser
app does not have a login screen yet, so a token-protected deployment is meant
for the CLI or for a reverse proxy that adds authentication. Do not expose the
server directly to the internet without TLS and access control.

### Reverse proxy

Terminate TLS in front of Miyori. Example Caddyfile:

```caddy
miyori.example.com {
    reverse_proxy 127.0.0.1:8787
}
```

Add authentication at the proxy (or a future Miyori account system) before
serving other people. SSE requires proxy buffering to be disabled; Caddy does
this automatically, and nginx needs `proxy_buffering off;` on the `/api/events`
location.

### systemd (Linux)

```ini
[Unit]
Description=Miyori AI
After=network.target

[Service]
Type=simple
User=miyori
Environment=MIYORI_HOST=127.0.0.1
Environment=MIYORI_PORT=8787
EnvironmentFile=%h/.config/miyori/env
ExecStart=%h/.local/share/miyori/bin/miyori serve
Restart=on-failure

[Install]
WantedBy=default.target
```

### launchd (macOS)

Run `miyori serve` as a user LaunchAgent rather than a system daemon, so it can
read the user's data directory. Keep `MIYORI_SERVER_TOKEN` out of the plist and
in a private `0600` environment file.

## Data, backup and deletion

- Export everything (except API keys) to JSON:
  `miyori export ~/miyori-backup.json` or `GET /api/export`.
- Back up the whole data directory while Miyori is stopped: it contains
  `miyori.sqlite3` and `secrets.json` (mode `0600`).
- Delete one conversation, companion, agent or memory entry from the UI/CLI.
- Delete everything by removing the data directory:
  `rm -rf "$MIYORI_DATA_DIR"` (default path shown by `miyori doctor`).

API keys are in `secrets.json` or an environment variable. They are never in
the database or an export.

## Publishing the website

`site/` is a static site and `.github/workflows/pages.yml` deploys it to GitHub
Pages. A repository administrator must enable Pages once:

1. Repository **Settings → Pages**.
2. **Build and deployment → Source: GitHub Actions**.
3. Push a change under `site/` (or run the workflow).

The expected URL is `https://ghostfacethegreat.github.io/miyori-ai/`. It does
not exist until Pages is enabled.

## Publishing a release

`.github/workflows/release.yml` builds a macOS Apple Silicon archive containing
the `miyori` binary and the browser build, then attaches it and its SHA-256 to a
GitHub Release. To publish:

```bash
git tag v0.2.0
git push origin v0.2.0
```

The installer (`install.sh`) reads the latest release from the GitHub API and
refuses to install anything when no matching asset exists. Only tag a commit
whose tests have passed on the platform being released.

## Updating and uninstalling

Update by re-running the installer, or rebuild from source. `miyori update`
only checks the latest release; it never replaces a running binary.

```bash
rm -f ~/.local/bin/miyori
rm -rf ~/.local/share/miyori
```

The data directory is separate and is only removed when you delete it.
