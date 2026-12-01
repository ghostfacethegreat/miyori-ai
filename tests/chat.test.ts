import { describe, expect, it } from "vitest";
import { appendAssistantText, makeMessage } from "../src/lib/chat";

const existing = [
  { id: "assistant-1", role: "assistant" as const, content: "Hello", createdAt: 1 },
  { id: "user-1", role: "user" as const, content: "Hi", createdAt: 2 },
];

describe("appendAssistantText", () => {
  it("appends a streamed chunk to the matching assistant message", () => {
    const next = appendAssistantText(existing, "assistant-1", " there");
    expect(next[0]?.content).toBe("Hello there");
    expect(next[1]).toEqual(existing[1]);
  });

  it("leaves messages unchanged when the target id is missing", () => {
    expect(appendAssistantText(existing, "missing", "ignored")).toBe(existing);
  });

  it("does not allocate a new array for an empty chunk", () => {
    expect(appendAssistantText(existing, "assistant-1", "")).toBe(existing);
  });
});

describe("makeMessage", () => {
  it("creates a message with a caller-supplied stable id", () => {
    const message = makeMessage("user", "hello", "00000000-0000-0000-0000-000000000001");
    expect(message.id).toBe("00000000-0000-0000-0000-000000000001");
    expect(message.role).toBe("user");
    expect(message.content).toBe("hello");
    expect(message.createdAt).toEqual(expect.any(Number));
  });
});
