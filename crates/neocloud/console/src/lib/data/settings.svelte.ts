import { readStorage, writeStorage } from "./storage";
import { type Settings, ACCENT_VARS, contrastOn, defaultSettings, parse } from "$lib/appearance";

const KEY = "neocloud:settings";
const media = window.matchMedia("(prefers-color-scheme: dark)");

function apply(s: Settings) {
  const root = document.documentElement;
  root.classList.toggle("dark", s.mode === "dark" || (s.mode === "system" && media.matches));
  root.style.setProperty("--radius", `${s.radius}rem`);
  if (s.accent) {
    const fg = contrastOn(s.accent);
    for (const name of ["--primary", "--ring", "--sidebar-primary", "--chart-1"]) root.style.setProperty(name, s.accent);
    for (const name of ["--primary-foreground", "--sidebar-primary-foreground"]) root.style.setProperty(name, fg);
  } else {
    for (const name of ACCENT_VARS) root.style.removeProperty(name);
  }
}

export const settings: Settings = $state(parse(readStorage(KEY)));
apply(settings);
media.addEventListener("change", () => apply(settings));

export function updateSettings(patch: Partial<Settings>) {
  Object.assign(settings, patch);
  writeStorage(KEY, JSON.stringify(settings)); // blocked storage: the settings stay in memory
  apply(settings);
}

export const resetSettings = () => updateSettings(defaultSettings);
