export type GooseStatus = {
  available: boolean;
  executablePath: string | null;
  version: string | null;
  message: string;
};

export type ChatMessage = {
  id: string;
  role: "user" | "assistant";
  content: string;
  createdAt: number;
};

export type StreamPayload = { text: string };
export type ErrorPayload = { message: string };
export type AgentUpdatePayload = { update: unknown };
