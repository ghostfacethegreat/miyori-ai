/**
 * Pure helpers for Miyori's VRM viewport.
 *
 * This module intentionally has no Three.js imports so it can be used by the
 * ordinary chat path and unit tests without loading the 3D renderer.
 */

export type VrmExpressionPreset =
  | "neutral"
  | "happy"
  | "sad"
  | "angry"
  | "surprised"
  | "relaxed";

export type VrmExpressionOption = {
  id: VrmExpressionPreset;
  label: string;
  /** Candidate expression names, in priority order. VRM 0.x names are mapped by three-vrm. */
  candidates: string[];
};

export const VRM_EXPRESSION_OPTIONS: VrmExpressionOption[] = [
  { id: "neutral", label: "Neutral", candidates: [] },
  { id: "happy", label: "Happy", candidates: ["happy", "joy", "joyful"] },
  { id: "relaxed", label: "Relaxed", candidates: ["relaxed", "fun"] },
  { id: "sad", label: "Sad", candidates: ["sad", "sorrow"] },
  { id: "angry", label: "Angry", candidates: ["angry"] },
  { id: "surprised", label: "Surprised", candidates: ["surprised", "surprise"] },
];

const EXPRESSION_KEYWORDS: Array<{ id: VrmExpressionPreset; words: string[] }> = [
  { id: "happy", words: ["happy", "glad", "great", "wonderful", "awesome", "lovely", "fantastic", "brilliant", "exciting", "yay"] },
  { id: "surprised", words: ["wow", "whoa", "surprised", "surprising", "surprise", "unbelievable", "incredible"] },
  { id: "relaxed", words: ["calm", "relax", "relaxed", "breathe", "peaceful", "slowly", "rest"] },
  { id: "sad", words: ["sorry", "sad", "miss you", "lonely", "hurt", "tears", "cry"] },
  { id: "angry", words: ["angry", "frustrated", "annoyed", "unfair", "ridiculous", "unacceptable"] },
];

/**
 * Picks an expression from an assistant reply's wording so the avatar reacts
 * to what was actually said. Deterministic keyword scoring; neutral when
 * nothing matches. This reads the reply text — it does not ask the model
 * for emotion metadata the providers do not emit.
 */
export function expressionForText(text: string): VrmExpressionPreset {
  const lowered = text.toLowerCase();
  let best: VrmExpressionPreset = "neutral";
  let bestScore = 0;
  for (const { id, words } of EXPRESSION_KEYWORDS) {
    let score = 0;
    for (const word of words) {
      const pattern = new RegExp(`\\b${word.replace(/\s+/g, "\\s+")}\\b`, "g");
      score += lowered.match(pattern)?.length ?? 0;
    }
    if (score > bestScore) {
      bestScore = score;
      best = id;
    }
  }
  return best;
}

/** Every candidate name used by the emotion presets. */
export const VRM_EMOTION_CANDIDATES: string[] = Array.from(
  new Set(VRM_EXPRESSION_OPTIONS.flatMap((option) => option.candidates)),
);

export const VRM_MOUTH_CANDIDATES = ["aa", "oh", "ee", "ih", "ou"] as const;
export const VRM_BLINK_CANDIDATES = ["blink", "blinkLeft", "blinkRight"] as const;

const VRM_PATH_PATTERN = /\.vrm$/i;

/** Returns true when the value looks like a local VRM file path. */
export function isVrmAssetPath(value: unknown): value is string {
  return typeof value === "string" && VRM_PATH_PATTERN.test(value.trim());
}

/** Normalizes an optional avatar path, returning null for empty or non-VRM values. */
export function normalizeAvatarPath(value: unknown): string | null {
  if (typeof value !== "string") return null;
  const trimmed = value.trim();
  return isVrmAssetPath(trimmed) ? trimmed : null;
}

/**
 * Picks the first expression that the model actually exposes.
 * Models created by different tools use different expression names.
 */
export function pickExpressionName(
  available: Iterable<string>,
  candidates: Iterable<string>,
): string | null {
  const names = available instanceof Set ? available : new Set(available);
  for (const candidate of candidates) {
    if (names.has(candidate)) return candidate;
  }
  return null;
}

/** Caps the renderer pixel ratio. Apple Silicon Macs can report 2x or higher. */
export function clampPixelRatio(value: number, max = 2): number {
  if (!Number.isFinite(value) || value <= 0) return 1;
  return Math.min(Math.max(value, 1), max);
}

/** Random delay between blinks, in seconds. */
export function nextBlinkDelay(random: () => number = Math.random): number {
  const sample = random();
  const bounded = Number.isFinite(sample) ? Math.min(Math.max(sample, 0), 1) : 0.5;
  return 2.4 + bounded * 3.6;
}

/** Triangular blink envelope over a normalized 0..1 progress value. */
export function blinkWeightAt(progress: number): number {
  if (!Number.isFinite(progress) || progress <= 0 || progress >= 1) return 0;
  return progress < 0.5 ? progress * 2 : (1 - progress) * 2;
}

/** The human-readable format label for a three-vrm meta version. */
export function formatVrmVersion(metaVersion: string | undefined): string {
  return metaVersion === "0" ? "VRM 0.x" : "VRM 1.0";
}

/** Radians the upper arms drop from the T-pose to reach a relaxed A-pose. */
export const RELAXED_ARM_ANGLE = 1.05;

export type ArmOffset = { x: number; y: number; z: number };

/**
 * three-vrm's normalized humanoid rig starts at identity, which is a T-pose.
 * These offsets (plus a little breathing motion) give a companion a natural
 * relaxed stance without needing an animation clip.
 */
export function relaxedArmOffsets(
  breathe = 0,
  sway = 0,
): { leftUpperArm: ArmOffset; rightUpperArm: ArmOffset; leftLowerArm: ArmOffset; rightLowerArm: ArmOffset } {
  const forward = 0.07 + breathe * 0.012;
  const drift = sway * 0.02;
  const elbow = 0.12;
  return {
    leftUpperArm: { x: forward, y: drift, z: -RELAXED_ARM_ANGLE },
    rightUpperArm: { x: forward, y: -drift, z: RELAXED_ARM_ANGLE },
    leftLowerArm: { x: elbow, y: 0, z: 0 },
    rightLowerArm: { x: elbow, y: 0, z: 0 },
  };
}
