import type {
  ActivityItem,
  ActivityLevel,
  ActivitySummary,
  ChatMessage,
  ChatRole,
  PermissionOption,
  PermissionRequestView,
  SessionState,
  SessionSummary,
  UnknownRecord,
} from "./types";

type TranscriptMap = Record<string, ChatMessage[]>;
type ActivityMap = Record<string, ActivityItem[]>;
export type PermissionOptionTone = "primary" | "danger" | "secondary";

function asRecord(value: unknown): UnknownRecord | null {
  if (typeof value !== "object" || value === null || Array.isArray(value)) return null;
  return value as UnknownRecord;
}

function readPrimitive(record: UnknownRecord, keys: string[]): string | number | null {
  for (const key of keys) {
    const value = record[key];
    if (typeof value === "string" && value.trim()) return value.trim();
    if (typeof value === "number" && Number.isFinite(value)) return value;
  }
  return null;
}

function pickString(record: UnknownRecord | null, keys: string[]): string | null {
  if (!record) return null;
  const value = readPrimitive(record, keys);
  if (value === null) return null;
  return typeof value === "number" ? String(value) : value;
}

function pickTime(record: UnknownRecord | null, keys: string[]): number | null {
  if (!record) return null;
  const value = readPrimitive(record, keys);
  if (typeof value === "number") return value;
  if (typeof value !== "string") return null;

  const numeric = Number(value);
  if (Number.isFinite(numeric)) return numeric;

  const parsed = Date.parse(value);
  return Number.isNaN(parsed) ? null : parsed;
}

function humanize(value: string): string {
  const cleaned = value.replace(/[-_]+/g, " ").trim();
  if (!cleaned) return "";
  return cleaned.charAt(0).toUpperCase() + cleaned.slice(1);
}

export function extractText(value: unknown): string {
  if (typeof value === "string") return value.trim();
  if (Array.isArray(value)) {
    return value
      .map((item) => extractText(item))
      .filter(Boolean)
      .join("\n")
      .trim();
  }

  const record = asRecord(value);
  if (!record) return "";
  for (const key of ["text", "content", "value", "message"]) {
    const text = extractText(record[key]);
    if (text) return text;
  }
  return "";
}

export function errorMessage(error: unknown): string {
  if (error instanceof Error) return error.message || error.name;
  if (typeof error === "string" && error.trim()) return error.trim();

  const record = asRecord(error);
  const message = pickString(record, ["message", "error"]);
  if (message) return message;

  try {
    const serialized = JSON.stringify(error);
    if (serialized && serialized !== "{}") return serialized;
  } catch {
    // Fall through to the generic representation.
  }

  return String(error);
}

export function isAbsoluteWorkspace(value: string): boolean {
  return value.trim().startsWith("/");
}

export function truncateMiddle(value: string, max = 18): string {
  if (value.length <= max) return value;
  const head = Math.ceil((max - 1) / 2);
  const tail = Math.max(0, max - head - 1);
  return `${value.slice(0, head)}…${tail ? value.slice(-tail) : ""}`;
}

function shortenWorkspace(workspace: string): string | null {
  if (!workspace) return null;
  const parts = workspace.split(/[\\/]/).filter(Boolean);
  if (!parts.length) return workspace;
  return parts.slice(-2).join("/");
}

function normalizeState(record: UnknownRecord | null, error: string | null): SessionState {
  if (error) return "error";
  const raw = pickString(record, ["state", "status"])?.toLowerCase() ?? "";
  if (["running", "active", "streaming", "busy"].includes(raw)) return "running";
  if (["error", "failed", "unavailable"].includes(raw)) return "error";
  if (["idle", "ready", "closed", "saved"].includes(raw)) return "idle";
  return "unknown";
}

export function normalizeSession(value: unknown, index = 0): SessionSummary | null {
  const record = asRecord(value);
  const sessionId = pickString(record, ["sessionId", "id", "session_id"]);
  if (!sessionId) return null;

  const workspace = pickString(record, [
    "workspace",
    "workingDirectory",
    "working_directory",
    "cwd",
  ]) ?? "";
  const gooseSessionId = pickString(record, [
    "gooseSessionId",
    "goose_session_id",
    "agentSessionId",
    "agent_session_id",
  ]);
  const error = pickString(record, ["error", "errorMessage", "lastError", "last_error"]);
  const createdAt = pickTime(record, ["createdAt", "created_at", "created"]) ?? index;
  const updatedAt = pickTime(record, ["updatedAt", "updated_at", "updated"]) ?? createdAt;

  return {
    sessionId,
    label:
      pickString(record, ["label", "title", "name"]) ??
      shortenWorkspace(workspace) ??
      `Session ${truncateMiddle(sessionId, 12)}`,
    workspace,
    gooseSessionId,
    state: normalizeState(record, error),
    error,
    createdAt,
    updatedAt,
  };
}

export function normalizeSessions(value: unknown): SessionSummary[] {
  if (!Array.isArray(value)) return [];
  return value
    .map((item, index) => normalizeSession(item, index))
    .filter((session): session is SessionSummary => session !== null);
}

export function upsertSession(
  sessions: SessionSummary[],
  session: SessionSummary,
): SessionSummary[] {
  return [...sessions.filter((item) => item.sessionId !== session.sessionId), session];
}

export function sortSessions(sessions: SessionSummary[]): SessionSummary[] {
  return [...sessions].sort((a, b) => {
    if (b.updatedAt !== a.updatedAt) return b.updatedAt - a.updatedAt;
    if (b.createdAt !== a.createdAt) return b.createdAt - a.createdAt;
    return a.sessionId.localeCompare(b.sessionId);
  });
}

export function filterSessions(sessions: SessionSummary[], query: string): SessionSummary[] {
  const term = query.trim().toLowerCase();
  if (!term) return sessions;

  return sessions.filter((session) =>
    [session.label, session.workspace, session.gooseSessionId, session.error, session.sessionId]
      .filter((value): value is string => Boolean(value))
      .some((value) => value.toLowerCase().includes(term)),
  );
}

export function normalizeUiMessage(value: unknown): ChatMessage | null {
  const record = asRecord(value);
  if (!record) return null;

  const id = pickString(record, ["id", "messageId", "message_id"]) ?? crypto.randomUUID();
  const rawRole = pickString(record, ["role", "author", "sender"])?.toLowerCase() ?? "";
  const role: ChatRole = ["user", "human"].includes(rawRole) ? "user" : "assistant";
  const content =
    pickString(record, ["content", "text", "message"]) ??
    extractText(record.content) ??
    extractText(record.parts);

  return {
    id,
    role,
    content,
    createdAt: pickTime(record, ["createdAt", "created_at", "timestamp", "at"]) ?? Date.now(),
  };
}

export function normalizeMessages(value: unknown): ChatMessage[] {
  if (!Array.isArray(value)) return [];
  return value
    .map((item) => normalizeUiMessage(item))
    .filter((message): message is ChatMessage => message !== null);
}

export function makeMessage(
  role: ChatRole,
  content: string,
  id: string = crypto.randomUUID(),
  createdAt: number = Date.now(),
): ChatMessage {
  return { id, role, content, createdAt };
}

export function appendAssistantText(
  messages: ChatMessage[],
  assistantId: string,
  chunk: string,
): ChatMessage[] {
  if (!chunk) return messages;

  let found = false;
  const updated = messages.map((message) => {
    if (message.id !== assistantId) return message;
    found = true;
    return { ...message, content: message.content + chunk };
  });

  return found ? updated : messages;
}

export function setSessionMessages(
  transcripts: TranscriptMap,
  sessionId: string,
  messages: ChatMessage[],
): TranscriptMap {
  return { ...transcripts, [sessionId]: messages };
}

export function appendMessages(
  transcripts: TranscriptMap,
  sessionId: string,
  messages: ChatMessage[],
): TranscriptMap {
  if (!messages.length) return transcripts;
  return setSessionMessages(transcripts, sessionId, [...(transcripts[sessionId] ?? []), ...messages]);
}

export function appendStreamChunk(
  transcripts: TranscriptMap,
  sessionId: string,
  assistantId: string,
  chunk: string,
): TranscriptMap {
  if (!chunk || !assistantId) return transcripts;
  const current = transcripts[sessionId];
  if (!current) return transcripts;

  const updated = appendAssistantText(current, assistantId, chunk);
  if (updated === current) return transcripts;
  return { ...transcripts, [sessionId]: updated };
}

export function lastAssistantMessageId(messages: ChatMessage[]): string | null {
  for (let index = messages.length - 1; index >= 0; index -= 1) {
    if (messages[index]?.role === "assistant") return messages[index]?.id ?? null;
  }
  return null;
}

function describePermissionKind(kind: string): string {
  const normalized = kind.trim().toLowerCase().replace(/[-_]+/g, " ");
  if (!normalized) return "Allow";
  if (/(reject|deny|decline|cancel)/.test(normalized)) return "Reject";
  if (/(always|permanent|session)/.test(normalized)) return "Allow always";
  if (/(once|allow|approve|accept)/.test(normalized)) return "Allow once";
  return humanize(normalized);
}

function normalizePermissionOption(value: unknown): PermissionOption | null {
  const record = asRecord(value);
  const optionId = record
    ? pickString(record, ["optionId", "option_id", "id"])
    : typeof value === "string" && value.trim()
      ? value.trim()
      : null;
  if (!optionId) return null;

  const kind = record ? pickString(record, ["kind", "type", "outcome"]) : null;
  const label = record
    ? pickString(record, ["label", "title", "name"]) ?? describePermissionKind(kind ?? optionId)
    : describePermissionKind(optionId);

  return { optionId, label: label || describePermissionKind(kind ?? optionId), kind };
}

export function normalizePermissionOptions(value: unknown): PermissionOption[] {
  const record = asRecord(value);
  const options = Array.isArray(value) ? value : Array.isArray(record?.options) ? record.options : [];
  const seen = new Set<string>();

  return options
    .map((option) => normalizePermissionOption(option))
    .filter((option): option is PermissionOption => option !== null)
    .filter((option) => {
      if (seen.has(option.optionId)) return false;
      seen.add(option.optionId);
      return true;
    });
}

export function displayPermissionLabel(option: PermissionOption): string {
  return option.label.trim() || describePermissionKind(option.kind ?? option.optionId);
}

export function permissionOptionTone(option: PermissionOption): PermissionOptionTone {
  const text = `${displayPermissionLabel(option)} ${option.kind ?? ""} ${option.optionId}`.toLowerCase();
  if (/(reject|deny|decline|cancel)/.test(text)) return "danger";
  if (/(once|approve|accept|allow)/.test(text)) return "primary";
  return "secondary";
}

export function summarizePermissionRequest(request: unknown): PermissionRequestView {
  const record = asRecord(request);
  const detail =
    pickString(record, ["description", "details", "reason", "prompt", "message"]) ??
    extractText(record?.description);

  let safeDetail = detail || "";
  if (!safeDetail) {
    for (const key of ["command", "args", "path", "filePath", "url", "cwd", "workingDirectory"]) {
      const value = record?.[key];
      if (typeof value === "string" && value.trim()) {
        safeDetail = `${key}: ${value.trim()}`;
        break;
      }
    }
  }

  return {
    title:
      pickString(record, ["title", "tool", "toolName", "tool_name", "name", "command"]) ??
      "Goose needs permission",
    detail: safeDetail || "Review the requested operation before responding.",
    options: normalizePermissionOptions(record?.options),
  };
}

function humanizeStatus(status: string): string {
  if (status === "in progress" || status === "running") return "running";
  if (status === "complete" || status === "completed" || status === "success") return "completed";
  if (status === "failed" || status === "failure") return "failed";
  if (status === "pending" || status === "queued") return "queued";
  return status;
}

export function summarizeAgentUpdate(update: unknown): ActivitySummary | null {
  if (typeof update === "string") {
    const text = update.trim();
    return text ? { message: text, level: "info" } : null;
  }

  const record = asRecord(update);
  if (!record) return null;

  const kind =
    pickString(record, ["sessionUpdate", "session_update", "kind", "type", "update"])
      ?.toLowerCase()
      .replace(/[-_]+/g, " ") ?? "";
  const status =
    pickString(record, ["status", "state"])?.toLowerCase().replace(/[-_]+/g, " ") ?? "";
  const title = pickString(record, ["title", "name", "toolName", "tool_name", "tool"]) ?? "";
  const content = extractText(record.content);
  const errorText =
    pickString(record, ["error", "errorMessage", "message"]) || (kind.includes("error") ? content : "");
  const failurePattern = /(error|fail|denied|rejected|cancelled)/;
  const isError =
    failurePattern.test(kind) ||
    failurePattern.test(status) ||
    (kind.includes("tool") && failurePattern.test(`${errorText} ${content}`));

  if (/agent message|user message|thought/.test(kind)) return null;
  if (kind.includes("error") && errorText) return { message: errorText, level: "error" };

  if (kind.includes("tool") || title) {
    let message = title || humanize(kind || "tool call");
    const normalizedStatus = status ? humanizeStatus(status) : "";
    if (normalizedStatus) message = `${message} — ${normalizedStatus}`;
    else if (isError) message = `${message} — failed`;

    const extra = isError ? errorText || content : "";
    if (extra && !message.toLowerCase().includes(extra.toLowerCase())) message = `${message}: ${extra}`;

    const level: ActivityLevel = isError ? "error" : /complete|success/.test(status) ? "success" : "info";
    return { message, level };
  }

  if (isError && (errorText || content)) {
    return { message: errorText || content, level: "error" };
  }
  if (kind) return { message: humanize(kind), level: "info" };
  return null;
}

export function appendActivity(
  items: ActivityItem[],
  summary: ActivitySummary,
  id: string = crypto.randomUUID(),
  createdAt: number = Date.now(),
): ActivityItem[] {
  const last = items[items.length - 1];
  if (last && last.message === summary.message && last.level === summary.level) return items;
  return [...items, { ...summary, id, createdAt }].slice(-5);
}

export function appendActivityForSession(
  activity: ActivityMap,
  sessionId: string,
  summary: ActivitySummary,
  id: string = crypto.randomUUID(),
  createdAt: number = Date.now(),
): ActivityMap {
  return {
    ...activity,
    [sessionId]: appendActivity(activity[sessionId] ?? [], summary, id, createdAt),
  };
}
