import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { FAULT_TEXTS, faultText } from "./faults";
import sk from "../locales/sk.json";

describe("the kinds of failure", () => {
  // The kinds as the protocol declares them, so that a new kind without a text fails here.
  const declared = /export type Fault = ([^;]+);/.exec(readFileSync(new URL("./protocol.ts", import.meta.url), "utf8"))![1];
  const kinds = [...declared.matchAll(/"(\w+)"/g)].map((m) => m[1]);

  it("each have a text of their own, except the one that only its message describes", () => {
    expect(kinds).toContain("Other");
    expect(kinds.length).toBeGreaterThan(3);
    const texts = kinds.filter((kind) => kind !== "Other").map((kind) => faultText(kind as never));
    expect(texts.every((text) => typeof text === "string" && text.length > 20)).toBe(true);
    expect(new Set(texts).size).toBe(texts.length);
    expect(faultText("Other")).toBeNull();
    expect(faultText(undefined)).toBeNull();
  });

  it("are all translated to Slovak", () => {
    const dictionary = sk as Record<string, string>;
    for (const text of FAULT_TEXTS) {
      expect(dictionary[text], text).toBeTruthy();
      expect(dictionary[text]).not.toBe(text);
    }
  });
});
