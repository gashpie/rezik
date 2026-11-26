import { describe, expect, it } from "vitest";
import sk from "../locales/sk.json";
import { alarmText } from "./alarms";

describe("the explanation of an alarm", () => {
  it("is there for every alarm of GRBL, each its own, in English and in Slovak", () => {
    const texts = Array.from({ length: 10 }, (_, k) => alarmText(k + 1));
    expect(new Set(texts).size).toBe(10);
    for (const text of texts) {
      expect(text.length).toBeGreaterThan(20);
      expect((sk as Record<string, string>)[text], text).toBeTruthy();
    }
  });

  it("says what homing with no switches is, which the laser would do", () => {
    expect(alarmText(9)).toMatch(/no limit switch/i);
  });

  it("is a general text for a number that is not known", () => {
    expect(alarmText(0)).toBe(alarmText(77));
    expect((sk as Record<string, string>)[alarmText(77)]).toBeTruthy();
    expect(alarmText(77)).not.toBe(alarmText(1));
  });
});
