import { describe, expect, it } from "vitest";
import { appendActivity, summarizeAgentUpdate } from "../src/lib/chat";

describe("agent update summarization", () => {
  it("describes tool execution status without dumping raw protocol JSON", () => {
    expect(
      summarizeAgentUpdate({
        sessionUpdate: "tool_call",
        title: "Reading file",
        status: "in_progress",
      }),
    ).toEqual({ message: "Reading file — running", level: "info" });

    expect(
      summarizeAgentUpdate({
        sessionUpdate: "tool_call",
        title: "Reading file",
        status: "completed",
      }),
    ).toEqual({ message: "Reading file — completed", level: "success" });
  });

  it("surfaces recoverable tool errors with their explanation", () => {
    expect(
      summarizeAgentUpdate({
        sessionUpdate: "tool_call_update",
        title: "Writing file",
        status: "failed",
        content: [{ type: "text", text: "Permission denied" }],
      }),
    ).toEqual({ message: "Writing file — failed: Permission denied", level: "error" });
  });

  it("summarizes standalone recoverable errors", () => {
    expect(
      summarizeAgentUpdate({
        kind: "recoverable_error",
        message: "Provider rate-limited the request",
      }),
    ).toEqual({ message: "Provider rate-limited the request", level: "error" });
  });

  it("ignores ordinary assistant text chunks", () => {
    expect(
      summarizeAgentUpdate({
        sessionUpdate: "agent_message_chunk",
        content: { type: "text", text: "Working on it" },
      }),
    ).toBeNull();
  });
});

describe("activity feed", () => {
  it("keeps a short, de-duplicated list", () => {
    const first = appendActivity([], { message: "Reading file — running", level: "info" }, "a", 1);
    const duplicate = appendActivity(first, { message: "Reading file — running", level: "info" }, "b", 2);
    const next = appendActivity(duplicate, { message: "Writing file — completed", level: "success" }, "c", 3);

    expect(duplicate).toBe(first);
    expect(next.map((item) => item.message)).toEqual([
      "Reading file — running",
      "Writing file — completed",
    ]);
  });
});
