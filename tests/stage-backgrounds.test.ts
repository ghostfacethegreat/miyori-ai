import { describe, expect, it } from "vitest";
import {
  DEFAULT_STAGE_BACKGROUND,
  STAGE_BACKGROUNDS,
  STAGE_BACKGROUND_IDS,
  isStageBackgroundId,
  resolveStageBackground,
} from "../src/lib/stageBackgrounds";

describe("stage backgrounds", () => {
  it("has a unique, complete catalog", () => {
    const ids = STAGE_BACKGROUNDS.map((background) => background.id);
    expect(new Set(ids).size).toBe(ids.length);
    expect(ids).toEqual([...STAGE_BACKGROUND_IDS]);
    expect(ids).toContain(DEFAULT_STAGE_BACKGROUND);

    for (const background of STAGE_BACKGROUNDS) {
      expect(background.label.trim()).not.toBe("");
      expect(background.hint.trim()).not.toBe("");
      expect(background.css).toContain("gradient");
      expect(background.swatch).toContain("gradient");
      for (const value of Object.values(background.theme)) {
        expect(Number.isFinite(value)).toBe(true);
        expect(value).toBeGreaterThanOrEqual(0);
      }
    }
  });

  it("resolves known ids", () => {
    for (const id of STAGE_BACKGROUND_IDS) {
      expect(resolveStageBackground(id).id).toBe(id);
    }
  });

  it("falls back to the default for unknown or empty ids", () => {
    expect(resolveStageBackground(undefined).id).toBe(DEFAULT_STAGE_BACKGROUND);
    expect(resolveStageBackground(null).id).toBe(DEFAULT_STAGE_BACKGROUND);
    expect(resolveStageBackground("").id).toBe(DEFAULT_STAGE_BACKGROUND);
    expect(resolveStageBackground("not-a-background").id).toBe(
      DEFAULT_STAGE_BACKGROUND,
    );
  });

  it("guards id narrowing", () => {
    expect(isStageBackgroundId("night")).toBe(true);
    expect(isStageBackgroundId("Night")).toBe(false);
    expect(isStageBackgroundId("")).toBe(false);
  });

  it("keeps lighting presets within a sane range", () => {
    for (const { theme } of STAGE_BACKGROUNDS) {
      expect(theme.hemisphereIntensity).toBeGreaterThan(0);
      expect(theme.hemisphereIntensity).toBeLessThanOrEqual(3);
      expect(theme.keyIntensity).toBeGreaterThan(0);
      expect(theme.keyIntensity).toBeLessThanOrEqual(4);
      expect(theme.rimIntensity).toBeGreaterThanOrEqual(0);
      expect(theme.rimIntensity).toBeLessThanOrEqual(3);
    }
  });
});
