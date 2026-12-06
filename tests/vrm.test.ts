import { describe, expect, it } from "vitest";
import {
  blinkWeightAt,
  clampPixelRatio,
  formatVrmVersion,
  isVrmAssetPath,
  nextBlinkDelay,
  normalizeAvatarPath,
  pickExpressionName,
  expressionForText,
  relaxedArmOffsets,
  RELAXED_ARM_ANGLE,
  VRM_EMOTION_CANDIDATES,
  VRM_EXPRESSION_OPTIONS,
} from "../src/lib/vrm";

describe("VRM asset paths", () => {
  it("accepts case-insensitive .vrm paths and trims whitespace", () => {
    expect(isVrmAssetPath("/Users/miyori/Avatars/Miyori.VRM")).toBe(true);
    expect(normalizeAvatarPath("  /tmp/companion.vrm  ")).toBe("/tmp/companion.vrm");
  });

  it("rejects non-VRM and empty values", () => {
    expect(isVrmAssetPath("/tmp/avatar.png")).toBe(false);
    expect(isVrmAssetPath("avatar.vrmx")).toBe(false);
    expect(normalizeAvatarPath("   ")).toBeNull();
    expect(normalizeAvatarPath(null)).toBeNull();
  });
});

describe("VRM renderer limits", () => {
  it("caps the pixel ratio at the performance budget", () => {
    expect(clampPixelRatio(1)).toBe(1);
    expect(clampPixelRatio(3.5)).toBe(2);
    expect(clampPixelRatio(Number.NaN)).toBe(1);
    expect(clampPixelRatio(0.5, 1.5)).toBe(1);
  });
});

describe("VRM blink timing", () => {
  it("keeps blink delays inside the intended range", () => {
    expect(nextBlinkDelay(() => 0)).toBe(2.4);
    expect(nextBlinkDelay(() => 1)).toBe(6);
    expect(nextBlinkDelay(() => 0.5)).toBe(4.2);
  });

  it("produces a triangular blink envelope", () => {
    expect(blinkWeightAt(-0.1)).toBe(0);
    expect(blinkWeightAt(0)).toBe(0);
    expect(blinkWeightAt(0.25)).toBe(0.5);
    expect(blinkWeightAt(0.5)).toBe(1);
    expect(blinkWeightAt(0.75)).toBe(0.5);
    expect(blinkWeightAt(1)).toBe(0);
  });
});

describe("VRM expression selection", () => {
  it("falls back through compatible expression names", () => {
    expect(pickExpressionName(new Set(["joy"]), ["happy", "joy"])).toBe("joy");
    expect(pickExpressionName(["happy"], ["happy"])).toBe("happy");
    expect(pickExpressionName(new Set(["blink"]), ["blinkLeft"])).toBeNull();
  });

  it("exposes a neutral option without an emotion target", () => {
    const neutral = VRM_EXPRESSION_OPTIONS.find((option) => option.id === "neutral");
    expect(neutral?.candidates).toEqual([]);
    expect(VRM_EXPRESSION_OPTIONS.map((option) => option.id)).toEqual([
      "neutral",
      "happy",
      "relaxed",
      "sad",
      "angry",
      "surprised",
    ]);
  });

  it("uses unique emotion candidate names", () => {
    expect(new Set(VRM_EMOTION_CANDIDATES).size).toBe(VRM_EMOTION_CANDIDATES.length);
  });

  it("labels supported VRM versions honestly", () => {
    expect(formatVrmVersion("0")).toBe("VRM 0.x");
    expect(formatVrmVersion("1")).toBe("VRM 1.0");
    expect(formatVrmVersion(undefined)).toBe("VRM 1.0");
  });
});

describe("relaxed arm pose", () => {
  it("drops the arms from a T-pose symmetrically", () => {
    const arms = relaxedArmOffsets();
    expect(arms.leftUpperArm.z).toBeCloseTo(-RELAXED_ARM_ANGLE);
    expect(arms.rightUpperArm.z).toBeCloseTo(RELAXED_ARM_ANGLE);
    expect(Math.abs(RELAXED_ARM_ANGLE)).toBeGreaterThan(0.9);
    expect(arms.leftUpperArm.x).toBeCloseTo(arms.rightUpperArm.x);
  });

  it("bends both elbows the same way", () => {
    const arms = relaxedArmOffsets();
    expect(arms.leftLowerArm.x).toBeCloseTo(arms.rightLowerArm.x);
    expect(arms.leftLowerArm.x).toBeGreaterThan(0);
  });

  it("keeps breathing motion small and mirrored", () => {
    const calm = relaxedArmOffsets(0, 0);
    const breathing = relaxedArmOffsets(1, 1);
    expect(breathing.leftUpperArm.x - calm.leftUpperArm.x).toBeLessThan(0.02);
    expect(breathing.leftUpperArm.y).toBeCloseTo(-breathing.rightUpperArm.y);
  });
});

describe("expressionForText", () => {
  it("reacts to happy, sad, angry, surprised and relaxed wording", () => {
    expect(expressionForText("I am so happy and glad you came!")).toBe("happy");
    expect(expressionForText("Wow, that is surprising!")).toBe("surprised");
    expect(expressionForText("I am sorry, I miss you")).toBe("sad");
    expect(expressionForText("That is frustrating and unfair")).toBe("angry");
    expect(expressionForText("Take a calm breath and rest")).toBe("relaxed");
  });

  it("stays neutral for plain replies and respects word boundaries", () => {
    expect(expressionForText("The meeting is at three.")).toBe("neutral");
    expect(expressionForText("")).toBe("neutral");
    expect(expressionForText("The gravely happy-looking statue stands")).toBe("happy");
    expect(expressionForText("greatness awaits")).toBe("neutral");
  });
});
