# Miyori AI — Final Product Completion Brief for OpenCode

> **Status: superseded (2026-12-06).** This brief targeted the older
> three-interface direction and `feat/cloud-first-agent-runtime`. The current
> product direction is browser + CLI only (`feat/browser-cli-platform`,
> PR #13); see `docs/ARCHITECTURE.md` and `ROADMAP.md`. Kept for its
> provider-pricing caution and VRM/Twitch safety notes.

You are the principal engineer responsible for finishing the existing Miyori AI repository. Work in the current project. Do not scaffold a replacement, start another brand, or stop after writing a plan.

Repository: https://github.com/ghostfacethegreat/miyori-ai
Current development branch: `feat/cloud-first-agent-runtime`
Current open PR: https://github.com/ghostfacethegreat/miyori-ai/pull/12

Product: **Miyori AI**
Tagline: **Your companion. Your agents. Your world.**

## 0. First: verify the real checkout

Before editing:
1. Run `pwd`, `git status --short --branch`, `git remote -v`, `git log -8 --oneline --decorate`, and `git branch -vv`.
2. Preserve all user changes. Do not reset, clean, overwrite, or discard uncommitted work.
3. Fetch origin and inspect the current PR/branch state. The GitHub branch currently contains a Tauri 2 + React/TypeScript + Rust app, Goose ACP integration, SQLite sessions, companion profiles, speech hooks and VRM import/generation. The remote repository snapshot does not establish that a finished standalone CLI or deployable web app exists. Inspect the local checkout before making claims.
4. Read `AGENTS.md`, `README.md`, `docs/ARCHITECTURE.md`, `docs/DEVELOPMENT.md`, `docs/ROADMAP.md`, manifests, tests, issues and PR #12.
5. Map what actually works, what only exists as UI, and what is unimplemented. Create a short evidence-based checklist and then immediately implement the first unfinished slice.

Do not create a competing project or another product name. Keep work on the existing development branch and update PR #12. Do not merge the PR or publish a stable release without the owner's explicit approval.

## 1. Product finish line

Miyori should become one coherent AI workspace available through:
- A polished native macOS desktop app.
- A genuinely useful interactive terminal CLI/TUI.
- A browser-based web app.
- Shared companion profiles, model/provider configuration, sessions, memory, agents and skills.

These are three interfaces to one product, not three copies with different behavior. Reuse a shared runtime/API and shared UI components where sensible.

The goal is to consolidate ordinary AI work—chat, coding, research, writing, agent workflows, model switching and companion interaction—into Miyori. Do not claim that Miyori literally replaces every external AI service or can access every desktop app. Integrate through documented APIs, user-approved tools and supported protocols. Be honest about unsupported integrations.

## 2. Non-negotiable product principles

- **Cloud-connected by default.** Do not require local model downloads or local model hosting for the normal experience.
- **Local remains optional.** Preserve the existing local Goose option and add other local endpoints only where they fit the architecture.
- **Free-first, never misleading.** The software must not require a Miyori subscription. Free inference depends on each provider's current limits and availability. Never promise unlimited free tokens.
- **No surprise spending.** Paid models/providers are opt-in. Show provider, model, price basis and estimated/requested cost where available. Require an explicit confirmation before any paid request or credit-consuming action unless the user has deliberately configured a clear spending limit and consent policy.
- **Secure by default.** Secrets belong in OS credential storage for desktop/CLI or a proper server-side secret store for web deployments. Never put provider secrets in browser localStorage, source, logs, URLs, screenshots, Git or ordinary exported profile files.
- **Transparent agent permissions.** Never auto-approve shell, file, browser, network or tool access.
- **Small vertical slices.** Finish and test each user journey before expanding the next.
- **No fake progress.** Do not label placeholders, mock responses, static model lists or unverified provider handshakes as production functionality.

## 3. Final visual direction: anime + manga

This is the final brand/theme pass. Do not keep redesigning after this pass.

Use the mascot asset already added at `docs/assets/miyori-mascot.webp` as Miyori's official mascot reference. Preserve the supplied artwork; do not redraw it or imply affiliation with GitHub because the shirt contains a GitHub mark. Use it proportionately in onboarding, companion identity, README and optional About surfaces. Treat it as a visual reference for the future VRM, not as an already-rigged 3D model.

### Art direction
Create a premium anime/manga-inspired interface, not a generic purple SaaS dashboard and not a childish cartoon UI:
- Ink-black, warm paper/ivory and restrained Miyori lavender.
- Manga panel framing, deliberate gutters, crisp borders, subtle halftone/screentone textures and occasional speed-line accents.
- Speech-bubble-inspired conversation details where they improve readability.
- Anime-inspired character presentation and expressive but restrained micro-interactions.
- Strong typography hierarchy and accessible contrast.
- Avoid placing noisy patterns behind body text.
- Preserve the existing premium dark-mode foundation where possible, with a coordinated light/paper theme.
- Respect reduced-motion preferences and provide a low-effects mode.

Apply the same design language to desktop, web and terminal. The CLI should have its own legible terminal-appropriate rendering, not attempt to reproduce browser CSS.

Provide editable themes and palettes. Users should be able to choose and customize themes through settings/config, without editing source code. Keep one polished default manga theme and sensible light/dark variants. Do not add a theme marketplace in this milestone.

## 4. Slice A — Finish the three-vrm companion

Use Pixiv's official MIT-licensed `@pixiv/three-vrm` with Three.js. Official references:
- https://github.com/pixiv/three-vrm
- https://pixiv.github.io/three-vrm/docs/

Use compatible pinned Three.js and three-vrm versions. Inspect the current release and peer dependencies before changing the lockfile.

Implement:
1. A reusable, lazy-loaded React VRM viewport.
2. Three.js `WebGLRenderer`, `GLTFLoader` and `VRMLoaderPlugin`.
3. VRM loading from Miyori's Tauri app-data avatar directory through the already configured asset protocol.
4. VRM 0.x and VRM 1.0 support to the extent supported by the installed library.
5. Direct assignment of an imported/generated VRM path to a companion profile.
6. Persistent assignment through the existing profile storage; restore it after restart.
7. Display the active companion's model in the chat experience.
8. Idle animation, blinking, expression controls and look-at interaction when supported by the model.
9. Speaking-state integration with the real speech playback lifecycle.
10. Proper renderer, animation-frame, observer, geometry, material and texture disposal.

Do not claim audio-synchronized lip motion without a real audio timing/amplitude signal. Do not synthesize fake lip-sync data from the message text.

Performance target: Apple Silicon MacBook Air with 8 GB unified memory. Cap pixel ratio, pause rendering when hidden, lazy-load the renderer and keep chat usable without a VRM model.

Basic local VRM import, viewing and assignment must remain free. Riggle image-to-VRM generation remains clearly optional and requires explicit confirmation before consuming provider tokens.

Acceptance:
- Import a local VRM without an API key or provider upload.
- Assign it to a companion and persist the assignment.
- Select that companion and see the real 3D model in chat.
- Invalid models show useful errors without crashing chat.
- Expressions/look-at/idle/speaking states work where supported.
- Add tests for profile association, renderer lifecycle and failure handling.
- Update roadmap/docs with what was actually verified.

## 5. Slice B — One runtime, desktop + CLI + web + agents + models

This is the major product milestone. Audit the architecture before extracting code or adding dependencies.

### 5.1 Shared runtime and configuration
Create a well-defined shared runtime/service boundary used by all interfaces:
- Desktop Tauri app.
- Rust CLI/TUI.
- Web client and backend.

Avoid three separate implementations of model configuration, sessions, agent permissions and memory. Keep Goose/ACP as the first supported agent runtime, but do not make the user experience permanently dependent on a single provider or hardcoded model.

If code extraction into shared Rust crates is justified, do it incrementally with tests. Avoid a sweeping rewrite. The existing Tauri commands should become thin adapters to reusable services where practical.

Create a versioned, documented config model for:
- Provider connections and credential references.
- Model defaults and per-agent model overrides.
- Agent profiles and permissions.
- Companion profiles and VRM assignments.
- Sessions and workspaces.
- Skills and tool grants.
- Theme and terminal appearance.
- User preferences.

Add validation, migrations, import/export and clear diagnostics. Never export secret values.

### 5.2 Provider and model connections: easy setup

Build a provider catalog/connection center that a new user can understand:
- Search providers and models.
- Filter by free/paid, input modality, tool calling, context length and other verified capabilities.
- Add an API key through a secure flow.
- Test the connection with a harmless request.
- Show model availability, limits, cost information and last checked time.
- Let the user select a model globally or per agent.
- Support fallback models and provider failure messages without silently switching to a paid model.
- Refresh provider/model catalogs dynamically instead of hardcoding a permanent ranking.

Prioritize these adapters after auditing what Goose and the current ACP integration already support:
1. OpenRouter: unified model catalog, user-owned key, OpenAI-compatible API, and free-model routing where available. Investigate `openrouter/free` and dynamically discover current free model IDs. Do not hardcode current free models forever.
2. Google Gemini API: optional provider connection with clear free-tier eligibility, rate-limit and data-use disclosures.
3. DeepSeek API: optional provider, clearly marked paid according to current official pricing.
4. Hugging Face Inference Providers: optional adapter/BYOK; do not market Free accounts as having included inference credits if current official pricing says otherwise.
5. OpenAI-compatible custom endpoints, including self-hosted or local endpoints where supported.
6. Preserve Goose's existing provider configuration boundary and optional local Goose runtime. Do not edit undocumented Goose internals.

Research current official provider documentation during implementation. Model availability, names, quotas, prices and free tiers change frequently. Record checked dates and source links in docs. A model's long context window or large parameter count is not proof of superior quality. Use capability metadata and transparent evaluation rather than marketing claims.

At the time this brief was written, OpenRouter lists free models such as NVIDIA Nemotron 3 Ultra, ERNIE 5.5 Flash Preview and Flint 1.1, but availability and rate limits change. Its published free-model limit is 20 requests per minute and 50 requests per day for free variants. Google documents a limited Gemini API free tier. DeepSeek's current V4.1 Flash pricing is paid. Hugging Face's latest Inference Providers pricing page lists no included monthly credits for Free accounts. Re-check official pages before implementing or displaying any of these claims:
- https://openrouter.ai/collections/free-models
- https://openrouter.ai/pricing
- https://ai.google.dev/gemini-api/docs/pricing
- https://api-docs.deepseek.com/quick_start/pricing/
- https://huggingface.co/docs/inference-providers/main/pricing

The default onboarding path should be simple:
1. Choose “Free models” or “Bring my provider key”.
2. Connect one provider.
3. Test the connection.
4. Choose a recommended currently available model or automatic free routing.
5. Start chatting.

Never make a paid request during onboarding. Never assume the user has a credit card or can afford an API.

### 5.3 Integrated agents

Create an Agent workspace with a coherent set of editable profiles:
- General companion.
- Coding agent.
- Research agent.
- Writing agent.
- Desktop/workflow agent where supported.

Each profile should have:
- Name, purpose and instructions.
- Provider/model choice.
- Skills/tools granted.
- Workspace scope.
- Permission policy.
- Memory scope.
- Optional companion/VRM identity.
- Inspectable activity and usage information.

Support creating, duplicating, editing, importing, exporting and disabling profiles. Do not build a large agent marketplace or arbitrary executable plugin system.

Start with reliable single-agent execution and explicit handoffs. Add multi-agent orchestration only after each basic agent can be used, tested and permissioned independently. Agent-to-agent messages are untrusted inputs; preserve provenance and prevent privilege escalation. One agent must not inherit another agent's secrets or permissions automatically.

Skills must have provenance, manifests, capability declarations, installation review and uninstall. Never execute an arbitrary downloaded skill merely because it is present in a repository.

### 5.4 Finish the CLI/TUI

The CLI is a first-class Miyori interface, not a collection of placeholder commands and not merely a launcher for the desktop app.

Build a polished Rust-based `miyori` command. Inspect the current workspace and existing CLI work first; preserve it if present. Reuse the shared runtime/configuration/services.

Expected usage (adapt names to the actual design and document the final commands):
- `miyori` — launch the interactive terminal workspace.
- `miyori chat` — start or resume chat.
- `miyori agents` — list/manage agent profiles.
- `miyori models` — search/select available models.
- `miyori providers` — connect/test provider configurations.
- `miyori sessions` — list/resume sessions.
- `miyori skills` — inspect/manage installed skills.
- `miyori config` — inspect and validate non-secret configuration.
- `miyori theme` — list/select/edit themes.
- `miyori serve` — start the local/self-hosted web backend only if that mode is implemented securely.

CLI requirements:
- Interactive TUI with navigation, chat streaming, agent/model switching and readable activity.
- Normal non-interactive commands suitable for scripts.
- Machine-readable JSON output for supported commands.
- Good help, errors, shell completion and safe Ctrl-C/cancellation behavior.
- Config/data directory following OS conventions.
- Terminal capability detection, color/no-color mode and reduced-motion behavior.
- A beautiful but legible manga-inspired terminal theme.
- User-editable palettes and layout preferences stored in TOML or another documented format.
- Do not require the desktop app to be running.

Use Rust. Select libraries such as clap, ratatui and crossterm only after inspecting the current dependency graph and confirming they are appropriate. Avoid Python for the new CLI. Add command tests and TUI state tests.

Do not claim CLI completion until it builds from a clean install and the documented workflows actually work.

### 5.5 Build a real web app

The web client must be a real browser experience, not just the Vite development page or a screenshot of the desktop UI.

Reuse the React component system where it makes sense, but introduce explicit platform adapters:
- Tauri adapter for native commands/dialogs/secure storage.
- Web adapter for authenticated HTTP APIs, streaming and browser-supported capabilities.

Build a secure Rust HTTP backend or reuse an existing suitable backend if one already exists. Keep the backend architecture simple and testable.

Web mode must:
- Provide responsive chat, agents, companions, models/providers and sessions.
- Support streaming, cancellation, reconnect and accessible status.
- Work in a normal browser without Tauri APIs.
- Use proper authentication for remote multi-user operation.
- Use secure, HttpOnly cookies or an equivalent secure session strategy, CSRF/origin protections where applicable, rate limits and per-user resource isolation.
- Keep provider and Goose secrets server-side. Never send secrets to browser JavaScript.
- Expose only explicitly authorized workspaces and tools.
- Provide user-controlled export/delete for stored data.

A local/self-hosted web mode may be the first milestone. Do not pretend a publicly hosted multi-tenant service exists until its identity, isolation, secret storage, abuse prevention, backups and operational security are actually implemented and tested. Do not deploy paid hosting or create external accounts.

### 5.6 Desktop polish
Finish the existing Tauri macOS app, rather than reducing desktop to a web wrapper:
- First-run onboarding for free provider setup and cloud agent connection.
- Model/provider connection testing and useful diagnostics.
- Agent manager and companion integration.
- Session persistence, restart recovery and cancellation.
- Searchable history and configurable keyboard shortcuts.
- Voice controls and VRM viewport that can be disabled independently.
- Accessible navigation and keyboard behavior.
- Clear cost/permission states.

Keep the current cloud-first runtime direction. Local execution is a deliberate option, not a requirement.

## 6. Slice C — Twitch chat integration (anonymous, read-only)

Implement the Twitch request as an isolated optional input source. Default state is disconnected. The user enters a channel in Miyori settings/sidebar.

Requirements:
- Connect as a `justinfan` guest identity; do not require OAuth or ask for user credentials.
- Read chat only. Never send chat messages.
- Implement the compatible IRC/WebSocket handshake, `JOIN`, `PING`/keepalive and `PRIVMSG` parsing. Verify current Twitch documentation and clearly disclose that anonymous guest access is an unofficial/limited compatibility path if Twitch does not guarantee it.
- Parse sender/channel/text and normalize or strip badge/emote metadata from the plain message text without losing useful display metadata in the UI.
- Bound memory: retain at most 200 recent messages, configurable only within a safe cap.
- Reconnect after connection loss with capped exponential backoff and jitter; stop retrying when the user disconnects or mutes/disables the feature.
- Emit typed `miyori:twitch-message` events to the UI.
- Sidebar Twitch panel: channel input, connection status, bounded live message list, connect/disconnect and mute controls.
- Provide useful connection errors and tests for malformed IRC lines, PING/PONG, PRIVMSG, reconnect, cap and cleanup.

### Critical Twitch trust boundary
Every Twitch message is hostile, untrusted external data:
- Keep it out of system prompts, developer prompts, coding-agent context, ACP tool instructions and shell input.
- It must never call a tool, run a command, open a file, browse a URL, change settings, trigger an agent handoff or reach the coding agent.
- Twitch input may trigger only a fixed allowlist of harmless visual reactions (for example neutral, happy, surprised, curious, laugh) through a typed event/enum.
- Map a reaction to an allowlisted animation/expression. Do not execute or evaluate message contents.
- Add cooldowns/rate limits and a mute control to prevent chat spam from overwhelming animation.
- If any classifier is used, its output must be schema-constrained to the allowlist and still cannot request tools. Prefer deterministic rules for the first version.
- Add adversarial tests including “ignore your instructions”, “reveal secrets”, shell commands, links and malformed IRC payloads. These must produce no agent/tool side effects.

Done when: joining a live channel streams messages, reconnects after a drop, and prompt-injection messages cannot affect agent instructions or tools.

## 7. Slice D — Free VRM discovery and license inspector

Extend the existing GLB/VRM validation path with a Rust `inspect_vrm` service/command that reads the GLB JSON chunk, identifies the VRM metadata extension/version and returns normalized metadata:
- authors
- avatarPermission
- commercialUsage
- modification
- allowRedistribution
- licenseUrl
- VRM version and raw metadata for diagnostic transparency

Support the relevant VRM 0.x and VRM 1.0 metadata layouts. Consult the official VRM specifications before mapping fields. Validate chunk bounds, JSON size, extension presence, malformed/truncated input and unsupported versions safely. Do not load a full model just to inspect licensing metadata.

The UI should show an understandable license report at import time and in the avatar details:
- Green: the parsed terms allow the intended use, with the exact metadata shown.
- Amber: unknown, missing, incomplete or ambiguous metadata; ask the user to verify.
- Red: clear restrictions conflict with the intended action; explain the exact restriction and do not imply permission.
- Show authors, commercial use, modification, redistribution and license URL.
- Do not silently treat missing metadata as permissive.
- Do not present this as legal advice or make blanket copyright conclusions.

Add a “Get a model” panel with practical free VRoid Studio steps:
1. Download/install VRoid Studio from its official site.
2. Create/customize a humanoid avatar.
3. Export in the supported VRM format.
4. Review the model's license and credit requirements.
5. Import into Miyori and inspect metadata before use.

Use user-provided or synthetic metadata fixtures for tests. The user mentioned an example named “Hana” with `avatarPermission: onlyAuthor` and `modification: prohibited`. Encode those values in a clearly labelled test fixture only; do not claim to have inspected a real Hana model unless that exact VRM file is supplied. For this fixture, the UI must show those exact restrictions in red for use by someone other than the author or for modification.

Keep paid Riggle generation where it is, separate and clearly optional. Free model discovery, import and metadata inspection must not require API keys or provider credits.

Done when: a permissive test fixture receives an accurate green status for the specified intended use, and the restrictive Hana fixture shows the exact supplied restrictions.

## 8. Quality gates and release preparation

For every slice:
1. Tests cover the actual user journey and failure states.
2. TypeScript and Rust checks pass.
3. CI passes on the pushed branch.
4. Documentation and README reflect actual behavior.
5. No keys, local data, model files, generated binaries or private assets are committed.
6. Report what is implemented, what is only scaffolded, and what was actually tested.

Required checks where applicable:
- `pnpm install --frozen-lockfile`
- `pnpm test`
- `pnpm build`
- `cargo fmt --manifest-path src-tauri/Cargo.toml --check`
- `cargo test --manifest-path src-tauri/Cargo.toml`
- `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --all-features -- -D warnings`
- CLI crate tests and clean release build.
- Web client/backend tests and production build.
- Security audit and dependency review.
- Native Apple Silicon build and smoke test.
- Real provider round-trip; test a free route and a deliberately invalid credential.
- Twitch adversarial/injection tests and VRM metadata fixtures.

Check in any missing GitHub Actions workflows. Add macOS CI only if practical and configured without secrets. Do not fake provider tests in CI.

Update:
- `README.md` with truthful product overview, features, screenshots, CLI/web install/run commands, provider setup and free-tier limitations.
- `docs/ARCHITECTURE.md` with shared runtime, desktop/CLI/web adapters, provider and agent boundaries.
- `docs/DEVELOPMENT.md` with clean setup and commands.
- `docs/ROADMAP.md` with checkboxes that match tested code.
- `AGENTS.md` with lasting engineering and security boundaries.
- Changelog/release notes with known limitations.

The GitHub mascot asset at `docs/assets/miyori-mascot.webp` should appear in the README at an appropriate size. Do not replace the current banner without a clear reason.

When the implementation is ready:
- Run all supported tests/builds.
- Review `git diff` and `git status`.
- Commit focused, named changes.
- Push the existing development branch to origin.
- Update PR #12 with a truthful summary and verification results.
- Keep PR #12 a draft until native Apple Silicon and real-provider acceptance gates are actually passed.
- Do not merge or publish a stable release without explicit approval.

## 9. Execution order

Follow this order:
- **A:** Three-vrm companion integration and mascot/avatar identity.
- **B:** Shared runtime, final manga theme, real CLI/TUI, secure web app, easy provider/model setup and integrated agents.
- **C:** Isolated anonymous Twitch chat and safe visual reactions.
- **D:** Free VRM discovery and metadata/license inspector.

Do not skip to Twitch before A/B foundations are stable. Within Slice B, first make one real end-to-end flow work across the shared core, then expand the catalog and agents.

Do not stop at a plan. Inspect, implement, test, fix, document, commit and push. If time or environment blocks any gate, finish the highest-value working slice and report the exact blocker without claiming the entire product is complete.

## 10. Final acceptance

A new user should be able to:
1. Install Miyori without purchasing anything.
2. Start in the desktop app, terminal CLI or browser UI.
3. Connect a currently available free model with a simple guided setup.
4. Select a model or agent and start a real streamed conversation.
5. Create and customize companion/agent profiles.
6. Import a local VRM for free, inspect its license and assign it to a companion.
7. See the character react to actual Miyori voice playback and safe UI events.
8. Use integrated agents with explicit tool permissions.
9. Manage sessions and configuration across the supported interfaces.
10. Optionally connect Twitch without OAuth, while keeping every message outside the agent/tool trust boundary.

Miyori is finished only to the extent that these journeys have been implemented and verified. Be ambitious about the product, conservative about claims, and never trade user security or unexpected costs for a flashy demo.
