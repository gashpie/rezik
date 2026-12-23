import { readFileSync, readdirSync } from "node:fs";
import { render } from "svelte/server";
import { createRawSnippet } from "svelte";
import { expect, test } from "vitest";
import Field from "../components/Field.svelte";
import { splitUnit } from "./theme";

const read = (path: string) => readFileSync(new URL(path, import.meta.url), "utf8");
const theme = read("../theme.css");
const components = ["../App.svelte", ...readdirSync(new URL("../components", import.meta.url)).map((name) => `../components/${name}`)];

test("no component has a colour of its own", () => {
  for (const path of components) {
    // `#` before a word is a block of Svelte or a private name, not a colour.
    expect(read(path).match(/#[0-9a-f]{3,8}\b|\b(rgb|hsl)a?\(|(color|background|border[a-z-]*): *[^;]*\b(white|black|red|grey|gray)\b/gi), path).toBeNull();
  }
});

test("every colour that a component names is in the theme", () => {
  const names = new Set([...theme.matchAll(/^\s*--([a-z-]+):/gm)].map(([, name]) => name));
  for (const path of components) {
    const used = [...read(path).matchAll(/var\(--([a-z-]+)|themeColor\("([a-z-]+)"\)/g)].map((m) => m[1] ?? m[2]);
    // Field sets this one itself.
    for (const name of used.filter((n) => n !== "unit")) expect(names, `${name} in ${path}`).toContain(name);
  }
});

function luminance(hex: string): number {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

test("text can be read on every ground that it stands on", () => {
  const hex = (name: string) => new RegExp(`--${name}: (#[0-9a-f]{6});`).exec(theme)![1];
  const pairs: [string, string[]][] = [
    ["ink", ["panel", "ground", "field", "chosen", "notice", "error", "material"]],
    ["muted", ["panel", "ground", "field", "chosen"]],
    ["accent", ["panel", "field"]],
    ["stop", ["panel", "field"]],
    ["on-accent", ["accent", "go", "stop"]],
    ["bar-ink", ["bar"]],
    ["bar-muted", ["bar", "bar-off"]],
  ];
  for (const [text, grounds] of pairs) {
    for (const ground of grounds) {
      const [light, dark] = [luminance(hex(text)), luminance(hex(ground))].sort((a, b) => b - a);
      expect((light + 0.05) / (dark + 0.05), `${text} on ${ground}`).toBeGreaterThanOrEqual(4.5);
    }
  }
});

test("the unit of a label goes into the field", () => {
  expect(splitUnit("Speed mm/min")).toEqual({ text: "Speed", unit: "mm/min" });
  expect(splitUnit("Passes")).toEqual({ text: "Passes", unit: "" });
  const children = createRawSnippet(() => ({ render: () => "<input>" }));
  expect(render(Field, { props: { label: "Hĺbka mm", children } }).body).toMatch(/Hĺbka<\/span>.*<input>.*mm<\/span>/s);
});
