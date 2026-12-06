import { describe, expect, it } from "vitest";
import { nextTheme, normalizeTheme } from "../src/lib/theme";

describe("app theme", () => {
  it("defaults to dark and only accepts an explicit light", () => {
    expect(normalizeTheme("light")).toBe("light");
    expect(normalizeTheme("dark")).toBe("dark");
    expect(normalizeTheme(null)).toBe("dark");
    expect(normalizeTheme("solarized")).toBe("dark");
    expect(normalizeTheme(42)).toBe("dark");
  });

  it("toggles both ways", () => {
    expect(nextTheme("dark")).toBe("light");
    expect(nextTheme("light")).toBe("dark");
  });
});
