// The look of the window, light or dark, and the colours of theme.css for the canvas, which cannot use
// the names of CSS itself.
import { derived, writable } from "svelte/store";

export type Look = "system" | "light" | "dark";

const STORED = "rezik.look";
const stored = globalThis.localStorage?.getItem(STORED);
/** What was chosen; without a choice it goes by the system. */
export const look = writable<Look>(stored === "light" || stored === "dark" ? stored : "system");

const system = globalThis.matchMedia?.("(prefers-color-scheme: dark)");
const systemDark = writable(system?.matches ?? false);
system?.addEventListener("change", (event) => systemDark.set(event.matches));

export const dark = derived([look, systemDark], ([$look, $systemDark]) => ($look === "system" ? $systemDark : $look === "dark"));

export function chooseLook(next: Look): void {
  globalThis.localStorage?.setItem(STORED, next);
  look.set(next);
}

const known = new Map<string, string>();

// The first to be told of a change, before anything is drawn in the new colours.
dark.subscribe(($dark) => {
  known.clear();
  if (globalThis.document !== undefined) document.documentElement.dataset.theme = $dark ? "dark" : "light";
});

/** The colour of a name in theme.css, such as `grid` for `--grid`. */
export function themeColor(name: string): string {
  let color = known.get(name);
  if (color === undefined) {
    color = getComputedStyle(document.documentElement).getPropertyValue(`--${name}`).trim();
    known.set(name, color);
  }
  return color;
}

const channels = (hex: string) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));

function luminance(hex: string): number {
  const [r, g, b] = channels(hex).map((c) => c / 255).map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** The contrast of two colours (`#rrggbb`), from 1 to 21. */
export function contrast(a: string, b: string): number {
  const [light, dim] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (light + 0.05) / (dim + 0.05);
}

/** The ground of the canvas in the dark look, as in theme.css. */
const DARK_GROUND = "#121b20";

/** The colour of a layer on the dark canvas: with as much white as it needs to be seen, if black was chosen for it. */
export function onDark(color: string): string {
  let shown = color;
  for (let white = 0.1; contrast(shown, DARK_GROUND) < 3.5; white += 0.1) {
    shown = "#" + channels(color).map((c) => Math.round(c + (255 - c) * white).toString(16).padStart(2, "0")).join("");
  }
  return shown;
}

/** The unit at the end of a label ("Depth mm"), to be shown in the field and not in the label. */
export function splitUnit(label: string): { text: string; unit: string } {
  const found = /^(.+) (mm\/min|mm\/s|mm|ms|s|%|°)$/.exec(label);
  return found === null ? { text: label, unit: "" } : { text: found[1], unit: found[2] };
}
