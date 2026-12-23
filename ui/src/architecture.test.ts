import { readdirSync, readFileSync } from "node:fs";
import { join, relative } from "node:path";
import { describe, expect, it } from "vitest";
import sk from "./locales/sk.json";

/** Source files of the UI, without the tests. */
function sources(dir = import.meta.dirname): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) return sources(path);
    return /\.(ts|svelte)$/.test(entry.name) && !entry.name.endsWith(".test.ts") ? [path] : [];
  });
}

describe("architecture rules", () => {
  it("only the core-call layer touches Tauri", () => {
    const offenders = sources()
      .filter((file) => readFileSync(file, "utf8").includes("@tauri-apps"))
      .map((file) => relative(import.meta.dirname, file));

    expect(offenders).toEqual(["lib/core.ts"]);
  });

  it("only the client of the protocol opens a WebSocket", () => {
    const offenders = sources()
      .filter((file) => /new\s+WebSocket\(/.test(readFileSync(file, "utf8")))
      .map((file) => relative(import.meta.dirname, file));

    expect(offenders).toEqual(["lib/server.ts"]);
  });

  it("every text that goes through t() has a Slovak translation", () => {
    const used = new Set<string>();
    for (const file of sources()) {
      const text = readFileSync(file, "utf8");
      for (const match of text.matchAll(/(?<![\w$])\$?t\(\s*"([^"\n]+)"\s*\)/g)) used.add(match[1]);
    }

    expect(used.size).toBeGreaterThan(0);
    const missing = [...used].filter((text) => !(text in sk));
    expect(missing).toEqual([]);
  });

  it("a text that is chosen in the logic or given to a field has a Slovak translation too", () => {
    const logic = ["alarms", "controls", "faults", "next", "startup"].map((name) => join(import.meta.dirname, "lib", `${name}.ts`));
    const texts = [
      // A sentence in the logic is a text for the user.
      ...logic.flatMap((file) => [...readFileSync(file, "utf8").matchAll(/"([A-Z][^"\n]* [^"\n]*)"/g)]),
      ...sources().flatMap((file) => [...readFileSync(file, "utf8").matchAll(/@render (?:text|number|choice)\("[^"]+", "([^"]+)"/g)]),
    ].map((match) => match[1]);

    expect(texts.length).toBeGreaterThan(40);
    expect(texts.filter((text) => !(text in sk))).toEqual([]);
  });
});
