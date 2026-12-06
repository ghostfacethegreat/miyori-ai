# Miyori HTTP API

The browser application talks to this JSON API. It is served by `miyori serve`
at `http://127.0.0.1:8787/api` by default. The CLI uses the same services
directly, so a change in behavior should be made once in Rust and tested through
both entry points.

## Authentication

- Loopback binds need no token.
- A non-loopback bind requires `MIYORI_SERVER_TOKEN`, and every request must send
  `Authorization: Bearer <token>` or `X-Miyori-Token: <token>`.
- The two transports that cannot send headers — `GET /api/events` (SSE) and
  avatar files under `/avatars/` — also accept `?token=<token>`. JSON API
  routes never accept a query token. The browser app prompts for the token
  on its first 401 and stores it in tab session storage only.
- CORS is off unless `MIYORI_DEV` is set.

Errors are JSON: `{ "error": "human readable message" }` with a 4xx/5xx status.
Secrets are never returned by any endpoint.

## Status

| Method | Path | Purpose |
|---|---|---|
| GET | `/api/health` | Name, version, status, uptime |
| GET | `/api/config` | Paths, counts and interface list (no secrets) |
| GET | `/api/export` | Portable JSON snapshot of user data (no secrets) |
| GET | `/api/events` | Server-sent events for live chat |
| GET | `/api/settings` | All non-secret settings |
| GET | `/api/settings/{key}` | One setting |
| PUT | `/api/settings/{key}` | Save `{ "value": "..." }`; secret-like keys are rejected |
| GET | `/api/runtime/local` | Ollama availability and models |
| POST | `/api/runtime/local/start` | Start Ollama and wait for it |
| GET | `/api/agent/status` | Remote agent status (not migrated in this build) |
| GET | `/api/agent/settings` | Agent settings |
| POST | `/api/agent/settings` | Save remote settings (returns 501 until migrated) |
| POST | `/api/agent/test` | Test the remote agent (501 until migrated) |

## Sessions and chat

| Method | Path | Purpose |
|---|---|---|
| GET | `/api/sessions` | List conversations |
| POST | `/api/sessions` | Create `{ workspace?, title? }` |
| DELETE | `/api/sessions/{id}` | Delete a conversation and its transcript |
| GET | `/api/sessions/{id}/messages` | Read a transcript |
| POST | `/api/sessions/{id}/chat` | Send `{ prompt, agentId?, model?, images? }` — `images` is up to 4 base64 data URLs (JPEG/PNG/WebP/GIF, ~5 MB each) for vision-capable models; text-only models ignore them |
| POST | `/api/sessions/{id}/cancel` | Cancel the running turn |

A workspace selects the backend: `local://companion` for Ollama,
`provider://<connection-id>` for an OpenAI-compatible provider, or an absolute
path for the legacy Goose runtime (not available in the browser server yet).

Chat emits these SSE events while the request runs:

- `miyori:stream` `{ sessionId, text }`
- `miyori:finished` `{ sessionId }`
- `miyori:cancelled` `{ sessionId }`
- `miyori:error` `{ sessionId, message }`
- `miyori:session-updated` `{ session }`

## Companions

| Method | Path | Purpose |
|---|---|---|
| GET | `/api/companions` | List profiles |
| POST | `/api/companions` | Create a profile |
| GET | `/api/companions/active` | Active profile |
| PUT | `/api/companions/active` | Set `{ profileId }` (or null) |
| PUT | `/api/companions/{id}` | Update a profile |
| DELETE | `/api/companions/{id}` | Delete a profile |
| POST | `/api/companions/{id}/avatar` | Upload a multipart `.vrm`/`.glb` |
| PUT | `/api/companions/{id}/avatar` | Assign `{ avatarPath }` |
| POST | `/api/avatars` | Upload an avatar without assigning it |

Avatar files are limited to 25 MB, must be binary glTF 2, and are served from
`/avatars/<file>` out of Miyori's data directory.

## Providers

| Method | Path | Purpose |
|---|---|---|
| GET | `/api/providers/catalog` | Live OpenRouter catalog |
| GET | `/api/providers/connections` | Connections with `hasKey` |
| POST | `/api/providers/connections` | Save a connection and optional key |
| DELETE | `/api/providers/connections/{id}` | Delete a connection and its key |
| POST | `/api/providers/openrouter/test` | Verify the OpenRouter key |
| POST | `/api/providers/connections/{id}/test` | Verify a connection |

## Agents, skills and memory

| Method | Path | Purpose |
|---|---|---|
| GET/POST | `/api/agents` | List or create agents |
| GET/PUT/DELETE | `/api/agents/{id}` | Read, update or delete |
| GET | `/api/skills` | Installed built-in skills |
| POST | `/api/skills/{id}/install` | Install a built-in skill |
| PUT | `/api/skills/{id}/enabled` | `{ enabled: true/false }` |
| DELETE | `/api/skills/{id}` | Remove the skill record |
| GET | `/api/memory?scope=` | List memory |
| POST | `/api/memory` | Create `{ scope, content }` |
| PUT/DELETE | `/api/memory/{id}` | Update or delete |

Skills are compiled-in prompt contracts; this API cannot execute downloaded
code as a skill.

## Voice and VRM settings

| Method | Path | Purpose |
|---|---|---|
| GET/POST | `/api/voice/settings` | Voice preferences and `hasKey`/`hasApiKey` |
| POST | `/api/voice/speak` | Neural speech proxy: `{ text }` → `audio/mpeg` using the stored ElevenLabs key, voice and model (503 if no key is configured; the browser's built-in voice needs no key) |
| GET/POST | `/api/vrm/settings` | VRM provider key presence/save (`provider`, `hasKey`, `hasApiKey`, `apiTokens`, `imageCostTokens`, `lastJobId`) |

Keys go to Miyori's private secret store, never to SQLite.
