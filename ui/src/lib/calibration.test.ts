import { describe, expect, it } from "vitest";
import { pictureBox, profileOf, svgMatrix } from "./calibration";
import { DEFAULT_SETTINGS } from "./settings";

describe("a picture of the calibration", () => {
  it("gives SVG its matrix by columns", () => {
    // x' = 0 x - 1 y, y' = 1 x + 0 y: a quarter turn.
    expect(svgMatrix([0, -1, 1, 0])).toBe("matrix(0 1 -1 0 0 0)");
    expect(svgMatrix([1, 0, 0, 1])).toBe("matrix(1 0 0 1 0 0)");
  });

  it("has room for the pattern in every direction from the origin", () => {
    expect(pictureBox(100, 50)).toBe("-108 -108 216 216");
    expect(pictureBox(100, 50, 0)).toBe("-100 -100 200 200");
  });
});

describe("the profile of the settings", () => {
  it("is what the calibration computes, and nothing of the connection", () => {
    const settings = { ...DEFAULT_SETTINGS, port: "/dev/ttyUSB0", invert_y: true, scale_x: 1.01, power_max: 255 };
    expect(profileOf(settings)).toEqual({ swap_xy: false, invert_x: false, invert_y: true, scale_x: 1.01, scale_y: 1, power_max: 255 });
  });
});
