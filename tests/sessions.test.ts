import { describe, expect, it } from "vitest";
import { filterSessions, normalizeSessions, sortSessions, upsertSession } from "../src/lib/chat";

const rawSessions = [
  {
    id: "session-1",
    title: "Alpha build",
    workspace: "/Users/j/work/alpha",
    goose_session_id: "goose-alpha",
    createdAt: 10,
    updatedAt: 20,
  },
  {
    id: "session-2",
    label: "Design review",
    working_directory: "/Users/j/work/design",
    gooseSessionId: "goose-design",
    created_at: 5,
    updated_at: 10,
  },
  {
    id: "session-3",
    name: "Release notes",
    cwd: "/Users/j/work/release",
    agentSessionId: "goose-release",
    createdAt: 25,
    updatedAt: 30,
  },
];

describe("session normalization", () => {
  it("accepts common session field names", () => {
    const sessions = normalizeSessions(rawSessions);
    expect(sessions.map((session) => session.sessionId)).toEqual([
      "session-1",
      "session-2",
      "session-3",
    ]);
    expect(sessions[0]?.label).toBe("Alpha build");
    expect(sessions[1]?.workspace).toBe("/Users/j/work/design");
    expect(sessions[2]?.gooseSessionId).toBe("goose-release");
  });

  it("ignores malformed session records", () => {
    expect(normalizeSessions([null, {}, { id: "valid" }])).toHaveLength(1);
    expect(normalizeSessions({ id: "not-an-array" })).toEqual([]);
  });
});

describe("session sorting and filtering", () => {
  const sessions = sortSessions(normalizeSessions(rawSessions));

  it("sorts by most recently updated session first", () => {
    expect(sessions.map((session) => session.sessionId)).toEqual([
      "session-3",
      "session-1",
      "session-2",
    ]);
  });

  it("filters by label, workspace and Goose session ID", () => {
    expect(filterSessions(sessions, "design").map((session) => session.sessionId)).toEqual([
      "session-2",
    ]);
    expect(filterSessions(sessions, "/work/release").map((session) => session.sessionId)).toEqual([
      "session-3",
    ]);
    expect(filterSessions(sessions, "GOOSE-ALPHA").map((session) => session.sessionId)).toEqual([
      "session-1",
    ]);
  });

  it("returns the original order for an empty query", () => {
    expect(filterSessions(sessions, "  ")).toBe(sessions);
  });
});

describe("upsertSession", () => {
  it("replaces an existing session without duplicating it", () => {
    const sessions = normalizeSessions(rawSessions);
    const updated = { ...sessions[0]!, error: "Goose exited", state: "error" as const };
    const next = upsertSession(sessions, updated);

    expect(next).toHaveLength(3);
    expect(next.filter((session) => session.sessionId === "session-1")).toHaveLength(1);
    expect(next.find((session) => session.sessionId === "session-1")?.error).toBe("Goose exited");
  });
});
