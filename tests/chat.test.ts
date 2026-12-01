import { describe, expect, it } from "vitest";
import { appendAssistantText, appendStreamChunk, makeMessage } from "../src/lib/chat";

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

describe("appendStreamChunk", () => {
  const transcripts = {
    alpha: existing,
    beta: [
      { id: "assistant-beta", role: "assistant" as const, content: "Beta", createdAt: 3 },
    ],
  };

  it("appends only to the transcript and message named by the event", () => {
    const next = appendStreamChunk(transcripts, "beta", "assistant-beta", " reply");

    expect(next.alpha).toBe(transcripts.alpha);
    expect(next.beta[0]?.content).toBe("Beta reply");
    expect(transcripts.beta[0]?.content).toBe("Beta");
  });

  it("ignores chunks for sessions whose transcript is not loaded", () => {
    expect(appendStreamChunk(transcripts, "missing", "assistant-1", " ignored")).toBe(transcripts);
  });

  it("ignores chunks for a message that no longer exists", () => {
    expect(appendStreamChunk(transcripts, "alpha", "stale", " ignored")).toBe(transcripts);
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
