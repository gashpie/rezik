import { get } from "svelte/store";
import { afterEach, describe, expect, it } from "vitest";
import { detectLocale, locale, t } from "./i18n";

afterEach(() => locale.set("en"));

describe("t", () => {
  it("returns the English source string for English", () => {
    locale.set("en");
    expect(get(t)("Run core command")).toBe("Run core command");
  });

  it("returns the Slovak translation for Slovak", () => {
    locale.set("sk");
    expect(get(t)("Run core command")).toBe("Spustiť príkaz jadra");
  });

  it("falls back to the English string when there is no translation", () => {
    locale.set("sk");
    expect(get(t)("A text nobody translated")).toBe("A text nobody translated");
  });
});

describe("detectLocale", () => {
  it("picks Slovak for sk and sk-SK, English for everything else", () => {
    expect(detectLocale("sk")).toBe("sk");
    expect(detectLocale("sk-SK")).toBe("sk");
    expect(detectLocale("en-US")).toBe("en");
    expect(detectLocale("cs")).toBe("en");
  });
});
