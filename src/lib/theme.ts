/** App color theme, persisted in localStorage like the stage background. */

export type MiyoriTheme = "dark" | "light";

export const THEME_STORAGE_KEY = "miyori.theme";

export function normalizeTheme(value: unknown): MiyoriTheme {
  return value === "light" ? "light" : "dark";
}

export function nextTheme(theme: MiyoriTheme): MiyoriTheme {
  return theme === "light" ? "dark" : "light";
}

export function readStoredTheme(): MiyoriTheme {
  try {
    return normalizeTheme(
      typeof window !== "undefined"
        ? window.localStorage.getItem(THEME_STORAGE_KEY)
        : null,
    );
  } catch {
    return "dark";
  }
}

export function storeTheme(theme: MiyoriTheme): void {
  try {
    if (typeof window !== "undefined") {
      window.localStorage.setItem(THEME_STORAGE_KEY, theme);
    }
  } catch {
    // Storage can be unavailable; the theme just won't persist.
  }
}

/** Applies the theme to <html data-theme="…"> for the CSS overrides. */
export function applyTheme(theme: MiyoriTheme): void {
  if (typeof document !== "undefined") {
    document.documentElement.dataset.theme = theme;
  }
}
