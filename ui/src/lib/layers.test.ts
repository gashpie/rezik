import { describe, expect, it } from "vitest";
import { DEFAULT_SETTING, cutIsPossible, invalidFields, jobKey, operationsOf, type LayerSetting } from "./layers";

const on = (patch: Partial<LayerSetting> = {}): LayerSetting => ({ ...DEFAULT_SETTING, enabled: true, ...patch });

describe("the default setting of a layer", () => {
  it("cuts nothing until the user switches the layer on, and starts with a low power", () => {
    expect(DEFAULT_SETTING).toEqual({ enabled: false, power_percent: 10, feed: 600, passes: 1 });
  });
});

describe("invalidFields", () => {
  it("accepts the limits of power, a positive feed and a whole number of passes", () => {
    expect(invalidFields(on({ power_percent: 0 }))).toEqual([]);
    expect(invalidFields(on({ power_percent: 100, feed: 0.1, passes: 5 }))).toEqual([]);
  });

  it("names every field that is out of range or not a number", () => {
    expect(invalidFields(on({ power_percent: 100.5 }))).toEqual(["power_percent"]);
    expect(invalidFields(on({ power_percent: -1 }))).toEqual(["power_percent"]);
    expect(invalidFields(on({ feed: 0 }))).toEqual(["feed"]);
    expect(invalidFields(on({ passes: 0 }))).toEqual(["passes"]);
    expect(invalidFields(on({ passes: 1.5 }))).toEqual(["passes"]);
    expect(invalidFields(on({ power_percent: NaN, feed: Infinity, passes: NaN }))).toEqual([
      "power_percent",
      "feed",
      "passes",
    ]);
  });
});

describe("operationsOf", () => {
  const settings = {
    outline: on({ power_percent: 80, feed: 600, passes: 2 }),
    marks: { ...DEFAULT_SETTING },
    "": on(),
  };

  it("makes an operation of every layer that is switched on, in the shape of operations.json", () => {
    expect(operationsOf(["outline", "marks", ""], settings)).toEqual([
      { layer: "outline", operation: "cut", power_percent: 80, feed: 600, passes: 2 },
      { layer: "", operation: "cut", power_percent: 10, feed: 600, passes: 1 },
    ]);
  });

  it("has nothing for a drawing in which no layer is switched on", () => {
    expect(operationsOf(["marks"], settings)).toEqual([]);
  });
});

describe("cutIsPossible", () => {
  it("needs a layer that is switched on, and every such layer valid", () => {
    expect(cutIsPossible(["a"], { a: { ...DEFAULT_SETTING } })).toBe(false);
    expect(cutIsPossible(["a"], { a: on() })).toBe(true);
    expect(cutIsPossible(["a", "b"], { a: on(), b: on({ passes: 0 }) })).toBe(false);
    // A layer that is off does not matter, even if its fields are nonsense.
    expect(cutIsPossible(["a", "b"], { a: on(), b: { ...DEFAULT_SETTING, passes: 0 } })).toBe(true);
    expect(cutIsPossible([], {})).toBe(false);
  });
});

describe("jobKey", () => {
  const operations = operationsOf(["a"], { a: on() });

  it("is the same for the same drawing and operations", () => {
    expect(jobKey("<svg/>", operations)).toBe(jobKey("<svg/>", operationsOf(["a"], { a: on() })));
  });

  it("changes with the drawing, the power, the feed, the passes and the layers", () => {
    const key = jobKey("<svg/>", operations);

    expect(jobKey("<svg />", operations)).not.toBe(key);
    expect(jobKey("<svg/>", operationsOf(["a"], { a: on({ power_percent: 11 }) }))).not.toBe(key);
    expect(jobKey("<svg/>", operationsOf(["a"], { a: on({ feed: 601 }) }))).not.toBe(key);
    expect(jobKey("<svg/>", operationsOf(["a"], { a: on({ passes: 2 }) }))).not.toBe(key);
    expect(jobKey("<svg/>", operationsOf(["b"], { b: on() }))).not.toBe(key);
  });
});
