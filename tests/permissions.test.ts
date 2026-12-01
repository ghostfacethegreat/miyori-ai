import { describe, expect, it } from "vitest";
import {
  displayPermissionLabel,
  normalizePermissionOptions,
  permissionOptionTone,
  summarizePermissionRequest,
} from "../src/lib/chat";

describe("permission options", () => {
  it("labels every ACP option, including reject and allow-always choices", () => {
    const view = summarizePermissionRequest({
      tool: "write_file",
      description: "Update README.md",
      options: [
        { option_id: "allow_once", label: "Allow this time" },
        { optionId: "allow_always", kind: "allow_always" },
        { optionId: "reject_once", kind: "reject" },
      ],
    });

    expect(view.title).toBe("write_file");
    expect(view.detail).toBe("Update README.md");
    expect(view.options.map(displayPermissionLabel)).toEqual([
      "Allow this time",
      "Allow always",
      "Reject",
    ]);
    expect(permissionOptionTone(view.options[2]!)).toBe("danger");
  });

  it("does not infer an approval when options are absent or malformed", () => {
    expect(summarizePermissionRequest({}).options).toEqual([]);
    expect(normalizePermissionOptions([{}, null, { optionId: "allow" }, { option_id: "allow" }])).toEqual([
      { optionId: "allow", label: "Allow once", kind: null },
    ]);
  });

  it("falls back to a readable summary when no description is supplied", () => {
    const view = summarizePermissionRequest({ title: "Shell command", command: "git status" });
    expect(view.title).toBe("Shell command");
    expect(view.detail).toBe("command: git status");
  });
});
