import { describe, expect, it } from "vitest";
import { DEFAULT_SETTINGS, feedAxis, fromForm, invalidFields, toForm } from "./settings";

describe("the form of the settings", () => {
  it("gives back the settings it was made of", () => {
    const settings = { ...DEFAULT_SETTINGS, port: "/dev/ttyUSB0", invert_y: true, scale_x: 1.002, power_max: 255, jog_feed: 1500.5, homing: true };
    expect(fromForm(toForm(settings))).toEqual(settings);
    expect(fromForm(toForm(DEFAULT_SETTINGS))).toEqual(DEFAULT_SETTINGS);
  });

  it("has no port when none is chosen", () => {
    expect(toForm(DEFAULT_SETTINGS).port).toBe("");
    expect(fromForm({ ...toForm(DEFAULT_SETTINGS), port: "" })?.port).toBeNull();
  });

  it("reads a decimal comma and spaces around a number", () => {
    const form = { ...toForm(DEFAULT_SETTINGS), scale_x: " 1,01 ", jog_feed: "2000" };
    expect(fromForm(form)).toMatchObject({ scale_x: 1.01, jog_feed: 2000 });
  });

  it("names every field that is not a usable number, and then gives no settings", () => {
    const good = toForm(DEFAULT_SETTINGS);
    expect(invalidFields(good)).toEqual([]);
    for (const [field, text] of [
      ["scale_x", ""], ["scale_x", "0"], ["scale_x", "abc"], ["scale_x", "101"], ["scale_y", "-1"], ["scale_y", "0.2"],
      ["power_max", "0"], ["power_max", "1.5"], ["power_max", "x"], ["jog_feed", "0"], ["jog_feed", "-5"], ["jog_feed", "Infinity"],
      ["speed", "0"], ["speed", ""], ["name", "  "], ["knife_offset", "-0.1"], ["knife_offset", "9"], ["overcut", "x"], ["panel", "-1"], ["panel", ""],
      ["tool_time", "-1"], ["tool_time", "3000"], ["tool_time", ""],
      ["probe_plate", "-1"], ["probe_plate", "101"], ["probe_plate", ""],
    ] as const) {
      const form = { ...good, [field]: text };
      expect(invalidFields(form), `${field} = "${text}"`).toEqual([field]);
      expect(fromForm(form)).toBeNull();
    }
    expect(invalidFields({ ...good, scale_x: "", jog_feed: "" })).toEqual(["scale_x", "jog_feed"]);
  });

  it("finds the axis of the drawing along which the material is fed", () => {
    // The plotter feeds along its x; with swapped axes that is y of the drawing.
    expect(feedAxis({ swap_xy: false, feed_axis_y: false })).toBe("x");
    expect(feedAxis({ swap_xy: true, feed_axis_y: false })).toBe("y");
    expect(feedAxis({ swap_xy: false, feed_axis_y: true })).toBe("y");
    expect(feedAxis({ swap_xy: true, feed_axis_y: true })).toBe("x");
  });
});
