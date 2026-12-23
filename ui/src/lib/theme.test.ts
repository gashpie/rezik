import { readFileSync, readdirSync } from "node:fs";
import { render } from "svelte/server";
import { createRawSnippet } from "svelte";
import { expect, test } from "vitest";
import Field from "../components/Field.svelte";
import { contrast, onDark, splitUnit } from "./theme";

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

test.each(["light", "dark"])("text can be read on every ground that it stands on, %s", (look) => {
  // What the dark look does not change it has from the light one.
  const [light, dark] = theme.split(':root[data-theme="dark"]');
  const find = (name: string, css: string) => new RegExp(`--${name}: (#[0-9a-f]{6});`).exec(css)?.[1];
  const hex = (name: string) => (look === "dark" ? find(name, dark) : undefined) ?? find(name, light)!;
  const pairs: [string, string[]][] = [
    ["ink", ["panel", "ground", "field", "chosen", "notice", "error", "material"]],
    ["muted", ["panel", "ground", "field", "chosen"]],
    ["accent", ["panel", "field"]],
    ["bad", ["panel", "field", "ground", "notice"]],
    ["good", ["panel"]],
    ["on-accent", ["accent"]],
    ["on-strong", ["go", "stop"]],
    ["bar-ink", ["bar"]],
    ["bar-muted", ["bar", "bar-off"]],
  ];
  for (const [text, grounds] of pairs) {
    for (const ground of grounds) {
      expect(contrast(hex(text), hex(ground)), `${text} on ${ground}`).toBeGreaterThanOrEqual(4.5);
    }
  }
});

test("a layer can be seen on the dark canvas, and keeps its colour when it can", () => {
  const ground = /--ground: (#[0-9a-f]{6});/.exec(theme.split(':root[data-theme="dark"]')[1])![1];
  expect(contrast(onDark("#000000"), ground)).toBeGreaterThanOrEqual(3.5);
  expect(onDark("#2ca02c")).toBe("#2ca02c");
});

test("the unit of a label goes into the field", () => {
  expect(splitUnit("Speed mm/min")).toEqual({ text: "Speed", unit: "mm/min" });
  expect(splitUnit("Passes")).toEqual({ text: "Passes", unit: "" });
  const children = createRawSnippet(() => ({ render: () => "<input>" }));
  expect(render(Field, { props: { label: "Hĺbka mm", children } }).body).toMatch(/Hĺbka<\/span>.*<input>.*mm<\/span>/s);
});
