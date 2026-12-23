// The colours of theme.css for the canvas, which cannot use the names of CSS itself.
const known = new Map<string, string>();

/** The colour of a name in theme.css, such as `grid` for `--grid`. */
export function themeColor(name: string): string {
  let color = known.get(name);
  if (color === undefined) {
    color = getComputedStyle(document.documentElement).getPropertyValue(`--${name}`).trim();
    known.set(name, color);
  }
  return color;
}

/** The unit at the end of a label ("Depth mm"), to be shown in the field and not in the label. */
export function splitUnit(label: string): { text: string; unit: string } {
  const found = /^(.+) (mm\/min|mm\/s|mm|ms|s|%|°)$/.exec(label);
  return found === null ? { text: label, unit: "" } : { text: found[1], unit: found[2] };
}
