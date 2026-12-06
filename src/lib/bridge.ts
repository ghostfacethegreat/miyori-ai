/**
 * Browser bridge.
 *
 * The React application talks to the Miyori HTTP server through this module.
 * It replaces the Tauri `invoke`/`listen`/dialog APIs so the same interface
 * runs in a normal browser, with no desktop shell required.
 */

type Args = Record<string, unknown>;
type Listener<T> = (event: { payload: T }) => void;

const API = "/api";

export const isBrowser =
  typeof window !== "undefined" && !("__TAURI_INTERNALS__" in window);

let lastChatSessionId: string | null = null;

// ── Server token (only needed when the server runs with a token) ──────────

export const SERVER_TOKEN_STORAGE_KEY = "miyori.serverToken";
export const UNAUTHORIZED_EVENT = "miyori:unauthorized";

export function getServerToken(): string | null {
  try {
    return typeof window !== "undefined"
      ? window.sessionStorage.getItem(SERVER_TOKEN_STORAGE_KEY)
      : null;
  } catch {
    return null;
  }
}

export function setServerToken(token: string): void {
  try {
    if (typeof window === "undefined") return;
    if (token) window.sessionStorage.setItem(SERVER_TOKEN_STORAGE_KEY, token);
    else window.sessionStorage.removeItem(SERVER_TOKEN_STORAGE_KEY);
  } catch {
    // Storage can be unavailable (private mode); the token then only lasts
    // for this page load via the ?token= capture below.
  }
}

/** Accept `?token=…` once (e.g. from `miyori start --open` on a tokened
 * server), keep it for the tab session, and strip it from the URL. */
function captureTokenFromUrl(): void {
  if (typeof window === "undefined") return;
  try {
    const url = new URL(window.location.href);
    const token = url.searchParams.get("token");
    if (!token) return;
    setServerToken(token);
    url.searchParams.delete("token");
    window.history.replaceState(null, "", url.toString());
  } catch {
    // Leave the URL alone if anything about it is unusual.
  }
}

captureTokenFromUrl();

function authHeaders(headers: Headers = new Headers()): Headers {
  const token = getServerToken();
  if (token && !headers.has("authorization")) {
    headers.set("authorization", `Bearer ${token}`);
  }
  return headers;
}

/** For transports that cannot send headers (EventSource, avatar fetches). */
function tokenQuery(): string {
  const token = getServerToken();
  return token ? `?token=${encodeURIComponent(token)}` : "";
}

async function request<T>(path: string, init: RequestInit = {}): Promise<T> {
  const headers = authHeaders(new Headers(init.headers));
  if (init.body !== undefined && !(init.body instanceof FormData) && !headers.has("content-type")) {
    headers.set("content-type", "application/json");
  }
  const response = await fetch(`${API}${path}`, { ...init, headers });
  if (response.status === 401 && typeof window !== "undefined") {
    // The app listens for this and offers a token prompt instead of
    // leaving the user with a wall of failed requests.
    window.dispatchEvent(new Event(UNAUTHORIZED_EVENT));
  }
  const text = await response.text();
  let parsed: unknown = null;
  if (text) {
    try {
      parsed = JSON.parse(text);
    } catch {
      parsed = text;
    }
  }
  if (!response.ok) {
    const message =
      parsed && typeof parsed === "object" && "error" in parsed
        ? String((parsed as { error: unknown }).error)
        : typeof parsed === "string" && parsed
          ? parsed
          : `The Miyori server answered with HTTP ${response.status}.`;
    throw new Error(message);
  }
  return parsed as T;
}

function jsonBody(value: unknown): string {
  return JSON.stringify(value ?? {});
}

function sessionId(args: Args | undefined): string {
  const id = args?.sessionId;
  if (typeof id !== "string" || !id) throw new Error("This action needs a conversation.");
  return id;
}

/** Command-compatible facade over the Miyori HTTP API. */
export async function invoke<T = unknown>(command: string, args?: Args): Promise<T> {
  switch (command) {
    // Runtime and agent status
    case "detect_goose":
      return request<T>("/agent/status");
    case "get_agent_settings":
      return request<T>("/agent/settings");
    case "save_remote_agent_settings":
      return request<T>("/agent/settings", { method: "POST", body: jsonBody(args) });
    case "test_agent_connection":
      return request<T>("/agent/test", { method: "POST" });
    case "use_local_agent_runtime":
      // Never report success for a switch that did not happen. The browser
      // build has no Goose runtime to switch to; on-device chat is selected
      // by starting an on-device conversation.
      throw new Error(
        "The browser build has no local agent runtime to switch to. Start an on-device chat instead.",
      );
    case "detect_local_runtime":
      return request<T>("/runtime/local");
    case "start_local_runtime":
      return request<T>("/runtime/local/start", { method: "POST" });

    // Sessions and chat
    case "list_sessions":
      return request<T>("/sessions");
    case "create_session":
      return request<T>("/sessions", {
        method: "POST",
        body: jsonBody({ workspace: args?.workspace, title: args?.title }),
      });
    case "create_companion_session":
      return request<T>("/sessions", {
        method: "POST",
        body: jsonBody({ workspace: "local://companion", title: "Companion chat" }),
      });
    case "close_session":
      return request<T>(`/sessions/${encodeURIComponent(sessionId(args))}`, {
        method: "DELETE",
      });
    case "get_messages":
      return request<T>(`/sessions/${encodeURIComponent(sessionId(args))}/messages`);
    case "run_prompt":
    case "run_companion_chat": {
      const id = sessionId(args);
      lastChatSessionId = id;
      return request<T>(`/sessions/${encodeURIComponent(id)}/chat`, {
        method: "POST",
        body: jsonBody({
          prompt: args?.prompt,
          agentId: args?.agentId,
          model: args?.model,
          images: Array.isArray(args?.images) ? args.images : [],
        }),
      });
    }
    case "cancel_prompt": {
      if (!lastChatSessionId) return false as T;
      const result = await request<{ cancelled: boolean }>(
        `/sessions/${encodeURIComponent(lastChatSessionId)}/cancel`,
        { method: "POST" },
      );
      return result.cancelled as T;
    }
    case "resolve_permission":
      throw new Error(
        "Permission requests belong to the remote agent runtime, which is not available in the browser build yet.",
      );

    // Companions
    case "list_companion_profiles":
      return request<T>("/companions");
    case "get_active_companion_profile":
      return request<T>("/companions/active");
    case "set_active_companion_profile":
      return request<T>("/companions/active", {
        method: "PUT",
        body: jsonBody({ profileId: args?.profileId ?? null }),
      });
    case "create_companion_profile":
      return request<T>("/companions", {
        method: "POST",
        body: jsonBody(args?.profile),
      });
    case "update_companion_profile":
      return request<T>(`/companions/${encodeURIComponent(String(args?.profileId ?? ""))}`, {
        method: "PUT",
        body: jsonBody(args?.profile),
      });
    case "assign_companion_avatar":
      return request<T>(`/companions/${encodeURIComponent(String(args?.profileId ?? ""))}/avatar`, {
        method: "PUT",
        body: jsonBody({ avatarPath: args?.avatarPath ?? null }),
      });
    case "delete_companion_profile":
      return request<T>(`/companions/${encodeURIComponent(String(args?.profileId ?? ""))}`, {
        method: "DELETE",
      });
    case "import_vrm_avatar":
      throw new Error(
        "Use the Import avatar button in the browser. The desktop file-path import is not part of the browser interface.",
      );

    // Agents, skills and memory
    case "list_agents":
      return request<T>("/agents");
    case "create_agent":
      return request<T>("/agents", { method: "POST", body: jsonBody(args) });
    case "update_agent":
      return request<T>(`/agents/${encodeURIComponent(String(args?.id ?? ""))}`, {
        method: "PUT",
        body: jsonBody(args),
      });
    case "delete_agent":
      return request<T>(`/agents/${encodeURIComponent(String(args?.id ?? ""))}`, {
        method: "DELETE",
      });
    case "list_skills":
      return request<T>("/skills");
    case "set_skill_enabled":
      return request<T>(`/skills/${encodeURIComponent(String(args?.id ?? ""))}/enabled`, {
        method: "PUT",
        body: jsonBody({ enabled: args?.enabled }),
      });
    case "export_data":
      return request<T>("/export");
    case "list_memory":
      return request<T>(
        `/memory${typeof args?.scope === "string" && args.scope ? `?scope=${encodeURIComponent(args.scope)}` : ""}`,
      );
    case "create_memory":
      return request<T>("/memory", { method: "POST", body: jsonBody(args) });
    case "delete_memory":
      return request<T>(`/memory/${encodeURIComponent(String(args?.id ?? ""))}`, {
        method: "DELETE",
      });

    // Providers
    case "discover_openrouter_models":
      return request<T>("/providers/catalog");
    case "list_provider_connections":
      return request<T>("/providers/connections");
    case "save_provider_connection":
      return request<T>("/providers/connections", {
        method: "POST",
        body: jsonBody({
          id: args?.id,
          kind: args?.kind,
          label: args?.label,
          baseUrl: args?.baseUrl,
          modelId: args?.modelId,
          apiKey: args?.apiKey,
        }),
      });
    case "delete_provider_connection":
      return request<T>(`/providers/connections/${encodeURIComponent(String(args?.id ?? ""))}`, {
        method: "DELETE",
      });
    case "test_openrouter_key":
      return request<T>("/providers/openrouter/test", { method: "POST" });

    // Voice
    case "get_voice_settings":
      return request<T>("/voice/settings");
    case "save_voice_settings":
      return request<T>("/voice/settings", {
        method: "POST",
        body: jsonBody({
          provider: args?.provider,
          voiceId: args?.voiceId,
          modelId: args?.modelId,
          apiKey: args?.apiKey,
        }),
      });
    case "speak_system_text": {
      const speechId = String(args?.speechId ?? crypto.randomUUID());
      const text = String(args?.text ?? "");
      if (!text.trim()) return null as T;
      if (!("speechSynthesis" in window)) {
        throw new Error("This browser does not provide speech synthesis.");
      }
      window.speechSynthesis.cancel();
      const utterance = new SpeechSynthesisUtterance(text);
      // A companion's voiceId names a browser voice (or its language).
      // Best effort: getVoices() is empty until the browser loads voices.
      const wanted = typeof args?.voiceId === "string" ? args.voiceId.trim() : "";
      if (wanted) {
        const voices = window.speechSynthesis.getVoices();
        const match =
          voices.find((voice) => voice.name === wanted) ??
          voices.find((voice) => voice.name.toLowerCase().includes(wanted.toLowerCase())) ??
          voices.find((voice) => voice.lang.toLowerCase() === wanted.toLowerCase());
        if (match) utterance.voice = match;
      }
      utterance.onend = () =>
        emitLocal("miyori:system_speech_finished", { speechId });
      utterance.onerror = () =>
        emitLocal("miyori:system_speech_finished", { speechId });
      window.speechSynthesis.speak(utterance);
      return null as T;
    }
    case "stop_system_speech":
      if ("speechSynthesis" in window) window.speechSynthesis.cancel();
      return null as T;
    case "synthesize_voice": {
      const response = await fetch(`${API}/voice/speak`, {
        method: "POST",
        headers: authHeaders(new Headers({ "content-type": "application/json" })),
        body: jsonBody({ text: args?.text }),
      });
      if (!response.ok) {
        const text = await response.text();
        let message = `The Miyori server answered with HTTP ${response.status}.`;
        try {
          const parsed = JSON.parse(text) as { error?: string };
          if (parsed.error) message = parsed.error;
        } catch {
          if (text.trim()) message = text.trim();
        }
        throw new Error(message);
      }
      const buffer = await response.arrayBuffer();
      return Array.from(new Uint8Array(buffer)) as T;
    }

    // VRM
    case "get_vrm_settings":
      return request<T>("/vrm/settings");
    case "save_vrm_settings":
      return request<T>("/vrm/settings", {
        method: "POST",
        body: jsonBody({ apiKey: args?.apiKey }),
      });
    case "start_vrm_generation":
    case "get_vrm_generation_status":
      throw new Error(
        "Image-to-VRM generation uses a paid provider and is not available in the browser build. Import an existing .vrm avatar for free instead.",
      );

    default:
      throw new Error(`The browser build does not support the \`${command}\` command yet.`);
  }
}

// ── Events ─────────────────────────────────────────────────────────────────

const listeners = new Map<string, Set<Listener<unknown>>>();
let source: EventSource | null = null;

function ensureSource(): EventSource {
  if (source) return source;
  source = new EventSource(`${API}/events${tokenQuery()}`);
  for (const eventName of listeners.keys()) {
    attach(eventName);
  }
  return source;
}

function attach(eventName: string): void {
  const current = source;
  if (!current) return;
  current.addEventListener(eventName, (event) => {
    const message = event as MessageEvent<string>;
    let payload: unknown = null;
    try {
      payload = JSON.parse(message.data);
    } catch {
      payload = message.data;
    }
    dispatch(eventName, payload);
  });
}

function dispatch(eventName: string, payload: unknown): void {
  const handlers = listeners.get(eventName);
  if (!handlers) return;
  for (const handler of [...handlers]) {
    try {
      handler({ payload });
    } catch (error) {
      console.error(`A Miyori event handler failed for ${eventName}`, error);
    }
  }
}

function emitLocal(eventName: string, payload: unknown): void {
  dispatch(eventName, payload);
}

/** Subscribes to a server-sent event and returns an unsubscribe function. */
export async function listen<T>(
  eventName: string,
  handler: Listener<T>,
): Promise<() => void> {
  const set = listeners.get(eventName) ?? new Set<Listener<unknown>>();
  const wrapped = handler as Listener<unknown>;
  const isNewEvent = !listeners.has(eventName);
  set.add(wrapped);
  listeners.set(eventName, set);

  const current = ensureSource();
  if (isNewEvent) attach(eventName);

  return () => {
    set.delete(wrapped);
    if (set.size === 0) {
      listeners.delete(eventName);
      current.removeEventListener(eventName, () => undefined);
    }
  };
}

// ── Files ──────────────────────────────────────────────────────────────────

export type OpenOptions = {
  multiple?: boolean;
  directory?: boolean;
  title?: string;
  filters?: Array<{ name: string; extensions: string[] }>;
};

/** Directory selection is a native-shell capability. The browser uses the
 * server's default workspace instead of pretending it can read a local path. */
export async function open(options: OpenOptions): Promise<string | null> {
  if (options.directory) return null;
  return null;
}

/** Opens a real browser file picker. */
export function pickFile(accept: string): Promise<File | null> {
  return new Promise((resolve) => {
    const input = document.createElement("input");
    input.type = "file";
    input.accept = accept;
    input.style.display = "none";
    document.body.appendChild(input);
    input.addEventListener(
      "change",
      () => {
        const file = input.files?.[0] ?? null;
        input.remove();
        resolve(file);
      },
      { once: true },
    );
    // Without this, cancelling the picker leaves the caller's promise
    // pending forever (import flows silently hang).
    input.addEventListener(
      "cancel",
      () => {
        input.remove();
        resolve(null);
      },
      { once: true },
    );
    input.click();
  });
}

export async function uploadAvatarFile(file: File): Promise<string> {
  const form = new FormData();
  form.append("file", file, file.name);
  const result = await request<{ path: string }>("/avatars", {
    method: "POST",
    body: form,
  });
  return result.path;
}

export function pickAvatarFile(): Promise<File | null> {
  return pickFile(".vrm,.glb,model/gltf-binary");
}

/** Maps a server-side avatar path to a URL the browser can load. */
export function convertFileSrc(path: string): string {
  if (!path) return path;
  if (/^(https?:|blob:|data:)/i.test(path)) return path;
  const name = path.split(/[\\/]/).filter(Boolean).pop() ?? path;
  return `/avatars/${encodeURIComponent(name)}${tokenQuery()}`;
}
