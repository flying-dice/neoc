/** What the console lets a person change about its look, and how a stored value becomes valid settings. */
export type Mode = "light" | "dark" | "system";
export type Settings = { mode: Mode; accent: string | null; radius: number };

export const defaultSettings: Settings = { mode: "system", accent: null, radius: 0.625 };

export const accentPresets = [
  { name: "Fuchsia", value: "#c026d3" },
  { name: "Violet", value: "#7c3aed" },
  { name: "Blue", value: "#2563eb" },
  { name: "Orange", value: "#ea580c" },
  { name: "Green", value: "#16a34a" },
  { name: "Teal", value: "#0d9488" },
];

const HEX = /^#[0-9a-f]{6}$/i;
const MODES: readonly Mode[] = ["light", "dark", "system"];

/** Stored JSON into valid settings: anything malformed falls back to that field's default. */
export function parse(raw: string | null): Settings {
  let value: unknown;
  try { value = raw ? JSON.parse(raw) : {}; } catch { value = {}; }
  const v = (typeof value === "object" && value !== null ? value : {}) as Record<string, unknown>;
  return {
    mode: MODES.includes(v.mode as Mode) ? (v.mode as Mode) : defaultSettings.mode,
    accent: typeof v.accent === "string" && HEX.test(v.accent) ? v.accent : null,
    radius: typeof v.radius === "number" && v.radius >= 0 && v.radius <= 1.5 ? v.radius : defaultSettings.radius,
  };
}

/** Black or white, whichever reads better on `#rrggbb` (WCAG relative luminance). */
export function contrastOn(hex: string): string {
  const [r, g, b] = [1, 3, 5].map((i) => {
    const c = parseInt(hex.slice(i, i + 2), 16) / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  }) as [number, number, number];
  return 0.2126 * r + 0.7152 * g + 0.0722 * b > 0.4 ? "#0a0a0a" : "#fafafa";
}

export const ACCENT_VARS = ["--primary", "--primary-foreground", "--ring", "--sidebar-primary", "--sidebar-primary-foreground", "--chart-1"];
