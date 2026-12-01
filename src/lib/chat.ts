import type { ChatMessage } from "./types";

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

export function makeMessage(
  role: ChatMessage["role"],
  content: string,
  id = crypto.randomUUID(),
): ChatMessage {
  return { id, role, content, createdAt: Date.now() };
}
