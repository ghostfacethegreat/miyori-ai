export type GooseStatus = {
  available: boolean;
  executablePath: string | null;
  version: string | null;
  message: string;
  mode: "remote" | "local" | string;
  endpoint: string | null;
  workspace: string | null;
};

export type ChatRole = "user" | "assistant";

export type ChatMessage = {
  id: string;
  role: ChatRole;
  content: string;
  createdAt: number;
};

/** Messages returned by the backend `get_messages` command. */
export type UiMessage = ChatMessage;

export type SessionState = "idle" | "running" | "error" | "unknown";

export type SessionSummary = {
  sessionId: string;
  label: string;
  workspace: string;
  gooseSessionId: string | null;
  state: SessionState;
  error: string | null;
  createdAt: number;
  updatedAt: number;
};

export type UnknownRecord = Record<string, unknown>;

export type StreamPayload = {
  sessionId: string;
  text: string;
};

export type ErrorPayload = {
  sessionId?: string;
  message: string;
};

export type AgentUpdatePayload = {
  sessionId: string;
  update: unknown;
};

export type SessionPayload = {
  sessionId: string;
};

export type CancelledPayload = SessionPayload;

export type SessionUpdatedPayload = {
  session: unknown;
};

export type PermissionOption = {
  optionId: string;
  label: string;
  kind: string | null;
};

export type PermissionRequestView = {
  title: string;
  detail: string;
  options: PermissionOption[];
};

export type PermissionRequiredPayload = {
  sessionId: string;
  requestId: string;
  request: unknown;
};

export type ActivePermissionRequest = PermissionRequestView & {
  sessionId: string;
  requestId: string;
};

export type CompanionProfile = {
  id: string;
  name: string;
  tagline: string;
  description: string;
  personality: string;
  tags: string;
  avatarPath: string | null;
  voiceId: string | null;
  createdAt: number;
  updatedAt: number;
};

export type ActivityLevel = "info" | "success" | "error";

export type ActivitySummary = {
  message: string;
  level: ActivityLevel;
};

export type ActivityItem = ActivitySummary & {
  id: string;
  createdAt: number;
};


export type AgentMode = "remote" | "local";

export type LocalModel = {
  name: string;
  size: number;
};

export type LocalRuntimeStatus = {
  available: boolean;
  baseUrl: string;
  models: LocalModel[];
  recommendedModel: string | null;
  message: string;
};

/** Marker used by the backend for on-device companion chat sessions. */
export const LOCAL_COMPANION_WORKSPACE = "local://companion";

export function isLocalCompanionSession(session: Pick<SessionSummary, "workspace">): boolean {
  return session.workspace === LOCAL_COMPANION_WORKSPACE;
}

export type AgentRuntimeSettings = {
  mode: AgentMode | string;
  endpoint: string;
  workspace: string;
  hasSecret: boolean;
};

export type ProviderKind = "openrouter" | "gemini" | "deepseek" | "huggingface" | "custom";

export type ProviderConnection = {
  id: string;
  kind: ProviderKind;
  label: string;
  baseUrl: string;
  modelId: string | null;
  hasKey: boolean;
  createdAt: number;
  updatedAt: number;
};

export type ProviderModel = {
  id: string;
  name: string;
  contextLength: number | null;
  promptPrice: number | null;
  completionPrice: number | null;
  free: boolean;
  supportsTools: boolean;
  inputModalities: string[];
  description: string;
};

export type ProviderCatalog = {
  models: ProviderModel[];
  freeCount: number;
  fetchedAt: number;
  recommendedFreeModel: string | null;
};

export type OpenRouterKeyStatus = {
  label: string | null;
  usage: number | null;
  limit: number | null;
  isFreeTier: boolean | null;
  rateLimitRequests: number | null;
  rateLimitInterval: string | null;
};
