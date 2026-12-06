/**
 * Stage backgrounds for the VRM companion.
 *
 * Each background is a CSS gradient painted behind a transparent WebGL canvas,
 * plus a lighting preset for the Three.js scene. CSS keeps the cost near zero
 * (important on 8 GB Apple Silicon machines) and lets the same choice tint the
 * surrounding app, so the avatar and the "website" stay visually consistent.
 */

export const STAGE_BACKGROUND_IDS = [
  "aurora",
  "night",
  "sunset",
  "sakura",
  "city",
  "studio",
] as const;

export type StageBackgroundId = (typeof STAGE_BACKGROUND_IDS)[number];

export type StageLightTheme = {
  skyColor: number;
  groundColor: number;
  hemisphereIntensity: number;
  keyColor: number;
  keyIntensity: number;
  rimColor: number;
  rimIntensity: number;
};

export type StageBackground = {
  id: StageBackgroundId;
  label: string;
  hint: string;
  /** CSS background painted behind the transparent avatar canvas. */
  css: string;
  /** Compact gradient used for the picker swatch. */
  swatch: string;
  theme: StageLightTheme;
};

export const DEFAULT_STAGE_BACKGROUND: StageBackgroundId = "aurora";

export const STAGE_BACKGROUNDS: readonly StageBackground[] = [
  {
    id: "aurora",
    label: "Aurora",
    hint: "Miyori's original violet glow.",
    css:
      "radial-gradient(circle at 50% 28%, rgba(150,112,224,.38), transparent 62%), " +
      "linear-gradient(168deg, #241b3a, #120d1e 72%, #0b0812)",
    swatch: "linear-gradient(150deg, #b99bff, #241b3a)",
    theme: {
      skyColor: 0xf6efff,
      groundColor: 0x392f4d,
      hemisphereIntensity: 1.25,
      keyColor: 0xffffff,
      keyIntensity: 1.75,
      rimColor: 0xb99bff,
      rimIntensity: 0.85,
    },
  },
  {
    id: "night",
    label: "Night",
    hint: "A quiet sky full of stars.",
    css:
      "radial-gradient(circle at 50% 20%, rgba(120,160,255,.24), transparent 58%), " +
      "radial-gradient(1.5px 1.5px at 18% 16%, #ffffff, transparent), " +
      "radial-gradient(1.2px 1.2px at 72% 11%, #dbe6ff, transparent), " +
      "radial-gradient(1.6px 1.6px at 41% 32%, #ffffff, transparent), " +
      "radial-gradient(1.1px 1.1px at 85% 27%, #c7d5ff, transparent), " +
      "radial-gradient(1.3px 1.3px at 28% 58%, #e6edff, transparent), " +
      "radial-gradient(1px 1px at 66% 66%, #ffffff, transparent), " +
      "linear-gradient(180deg, #0a1024, #060812)",
    swatch: "linear-gradient(160deg, #22376e, #060812)",
    theme: {
      skyColor: 0xdfe8ff,
      groundColor: 0x101828,
      hemisphereIntensity: 0.95,
      keyColor: 0xeef3ff,
      keyIntensity: 1.35,
      rimColor: 0x7aa2ff,
      rimIntensity: 0.85,
    },
  },
  {
    id: "sunset",
    label: "Sunset",
    hint: "Warm light for golden-hour talks.",
    css:
      "radial-gradient(circle at 50% 82%, rgba(255,170,96,.42), transparent 58%), " +
      "radial-gradient(circle at 50% 18%, rgba(255,120,150,.26), transparent 60%), " +
      "linear-gradient(180deg, #3a1630, #7a2c3e 55%, #d4784f)",
    swatch: "linear-gradient(180deg, #7a2c3e, #d4784f)",
    theme: {
      skyColor: 0xffe9d8,
      groundColor: 0x3a2030,
      hemisphereIntensity: 1.15,
      keyColor: 0xfff1e6,
      keyIntensity: 1.65,
      rimColor: 0xff9a7a,
      rimIntensity: 0.75,
    },
  },
  {
    id: "sakura",
    label: "Sakura",
    hint: "Soft blossom light.",
    css:
      "radial-gradient(circle at 50% 26%, rgba(255,190,220,.42), transparent 60%), " +
      "linear-gradient(170deg, #3a2136, #7a4a5e 55%, #d99ab0)",
    swatch: "linear-gradient(160deg, #ffc0dc, #7a4a5e)",
    theme: {
      skyColor: 0xfff0f7,
      groundColor: 0x3a2836,
      hemisphereIntensity: 1.2,
      keyColor: 0xfff7fb,
      keyIntensity: 1.55,
      rimColor: 0xffa8cf,
      rimIntensity: 0.65,
    },
  },
  {
    id: "city",
    label: "City",
    hint: "Green night streets, matched to the mascot.",
    css:
      "radial-gradient(circle at 50% 24%, rgba(120,220,160,.26), transparent 60%), " +
      "repeating-linear-gradient(90deg, rgba(140,224,170,.06) 0 2px, transparent 2px 26px), " +
      "repeating-linear-gradient(0deg, rgba(140,224,170,.04) 0 2px, transparent 2px 30px), " +
      "linear-gradient(180deg, #0d1a18, #14342c 55%, #0a1412)",
    swatch: "linear-gradient(160deg, #1d5a46, #0a1412)",
    theme: {
      skyColor: 0xe6fff0,
      groundColor: 0x0c2018,
      hemisphereIntensity: 1.0,
      keyColor: 0xf2fff8,
      keyIntensity: 1.4,
      rimColor: 0x8fe0b0,
      rimIntensity: 0.7,
    },
  },
  {
    id: "studio",
    label: "Studio",
    hint: "Neutral light for a clean portrait.",
    css:
      "radial-gradient(circle at 50% 30%, rgba(210,210,220,.18), transparent 62%), " +
      "linear-gradient(180deg, #23222a, #121116)",
    swatch: "linear-gradient(160deg, #d8d8e6, #23222a)",
    theme: {
      skyColor: 0xf2f2f7,
      groundColor: 0x2a2a33,
      hemisphereIntensity: 1.3,
      keyColor: 0xffffff,
      keyIntensity: 1.9,
      rimColor: 0xc8c8d8,
      rimIntensity: 0.7,
    },
  },
];

export const STAGE_BACKGROUND_STORAGE_KEY = "miyori.stage-background";

export function isStageBackgroundId(value: string): value is StageBackgroundId {
  return (STAGE_BACKGROUND_IDS as readonly string[]).includes(value);
}

/** Unknown, empty or stale values fall back to the default background. */
export function resolveStageBackground(id?: string | null): StageBackground {
  const match = id
    ? STAGE_BACKGROUNDS.find((background) => background.id === id)
    : undefined;
  return (
    match ??
    STAGE_BACKGROUNDS.find(
      (background) => background.id === DEFAULT_STAGE_BACKGROUND,
    ) ??
    STAGE_BACKGROUNDS[0]
  );
}

export function readStageBackground(): StageBackgroundId {
  try {
    const stored = globalThis.localStorage?.getItem(STAGE_BACKGROUND_STORAGE_KEY);
    if (stored && isStageBackgroundId(stored)) return stored;
  } catch {
    // Private mode or a blocked storage API: use the default.
  }
  return DEFAULT_STAGE_BACKGROUND;
}

export function writeStageBackground(id: StageBackgroundId): void {
  try {
    globalThis.localStorage?.setItem(STAGE_BACKGROUND_STORAGE_KEY, id);
  } catch {
    // A failed preference write is not worth interrupting the user.
  }
}
