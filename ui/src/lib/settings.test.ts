import { describe, expect, it } from "vitest";
import { DEFAULT_SETTINGS, feedAxis, startCorner, fromForm, invalidFields, invalidToolFields, isMirrored, newTool, toForm } from "./settings";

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
    expect(invalidFields({ ...good, speed: "9" })).toEqual([]);
    expect(invalidFields({ ...good, speed: "9", speed_control: true })).toEqual(["speed"]);
    expect(invalidFields({ ...good, speed: "10", speed_control: true })).toEqual([]);
    expect(invalidFields({ ...good, scale_x: "", jog_feed: "" })).toEqual(["scale_x", "jog_feed"]);
  });

  it("does not mind the plate of a probe that the mill does not have", () => {
    const form = { ...toForm(DEFAULT_SETTINGS), probe: false, probe_plate: "x" };
    expect(fromForm(form)).toMatchObject({ probe: false, probe_plate: DEFAULT_SETTINGS.probe_plate });
  });

  it("finds the axis of the drawing along which the material is fed", () => {
    // The plotter feeds along its x; with swapped axes that is y of the drawing.
    expect(feedAxis({ swap_xy: false, feed_axis_y: false })).toBe("x");
    expect(feedAxis({ swap_xy: true, feed_axis_y: false })).toBe("y");
    expect(feedAxis({ swap_xy: false, feed_axis_y: true })).toBe("y");
    expect(feedAxis({ swap_xy: true, feed_axis_y: true })).toBe("x");
  });
});

describe("the tools of a mill in the form", () => {
  const flat = { number: 1, name: "Flat", shape: "flat" as const, diameter: 3.175, angle: 0, feed: 600, plunge: 200, rpm: 10000, pass_depth: 1 };
  const v = { ...flat, number: 2, name: "V", shape: "v" as const, angle: 30, pass_depth: 0.2 };
  const mill = { ...DEFAULT_SETTINGS, kind: "grbl-mill" as const, power_max: 10000, tools: [flat, v] };

  it("gives back the tools it was made of", () => {
    expect(fromForm(toForm(mill))).toEqual(mill);
  });

  it("adds a tool with the next number and the values of the last one", () => {
    const form = toForm(mill);
    expect(newTool(form.tools)).toMatchObject({ number: "3", name: "", shape: "v", angle: "30" });
    expect(newTool([])).toMatchObject({ number: "1", shape: "flat", diameter: "3.175" });
  });

  it("names the fields of a tool that cannot be, and then gives no settings", () => {
    const form = toForm(mill);
    expect(invalidFields(form)).toEqual([]);
    for (const [field, text] of [
      ["number", "0"], ["number", "1.5"], ["number", "1"], ["diameter", "0"], ["diameter", "60"], ["angle", "180"], ["angle", ""],
      ["feed", "0"], ["plunge", "-1"], ["rpm", "20000"], ["rpm", "100.5"], ["pass_depth", "0"],
    ] as const) {
      const tools = [form.tools[0], { ...form.tools[1], [field]: text }];
      expect(invalidToolFields(tools[1], tools, 10000), `${field} = "${text}"`).toContain(field);
      expect(invalidFields({ ...form, tools }), `${field} = "${text}"`).toEqual(["tools"]);
      expect(fromForm({ ...form, tools })).toBeNull();
    }
    // The angle of a flat cutter is not looked at.
    expect(invalidToolFields({ ...form.tools[0], angle: "" }, form.tools, 10000)).toEqual([]);
    expect(fromForm({ ...form, tools: [{ ...form.tools[0], angle: "" }] })?.tools[0].angle).toBe(0);
  });
});

it("a plotter starts in the corner that its inverted axes give, the others at the bottom left", () => {
  const plotter = { kind: "hpgl-plotter" as const, swap_xy: true, invert_x: true, invert_y: true };
  expect(startCorner(plotter)).toEqual({ right: true, bottom: true });
  // With the axes swapped, y of the machine is x of the drawing.
  expect(startCorner({ ...plotter, invert_x: false })).toEqual({ right: true, bottom: false });
  expect(startCorner({ ...plotter, swap_xy: false, invert_x: false })).toEqual({ right: false, bottom: true });
  expect(startCorner({ ...plotter, kind: "grbl-laser" })).toEqual({ right: false, bottom: true });
});

it("knows when the axes turn the drawing over", () => {
  const axes = (swap_xy: boolean, invert_x: boolean, invert_y: boolean) => isMirrored({ swap_xy, invert_x, invert_y });
  expect([axes(false, false, false), axes(false, false, true), axes(false, true, true), axes(true, false, false), axes(true, true, true)])
    .toEqual([false, true, false, true, true]);
});
