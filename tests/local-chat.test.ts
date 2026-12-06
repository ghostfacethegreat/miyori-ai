import { describe, expect, it } from "vitest";
import {
  isLocalCompanionSession,
  LOCAL_COMPANION_WORKSPACE,
} from "../src/lib/types";

describe("local companion sessions", () => {
  it("recognizes the on-device marker", () => {
    expect(isLocalCompanionSession({ workspace: LOCAL_COMPANION_WORKSPACE })).toBe(true);
  });

  it("does not treat agent workspaces as local companion chats", () => {
    expect(isLocalCompanionSession({ workspace: "/Users/hana/projects" })).toBe(false);
    expect(isLocalCompanionSession({ workspace: "" })).toBe(false);
    expect(isLocalCompanionSession({ workspace: "local://other" })).toBe(false);
  });
});
