import { describe, expect, it } from "vitest";
import { JOG_STEPS, jogVector } from "./jog";

describe("jogVector", () => {
  it("is the step in mm of the drawing, where y points down", () => {
    expect(jogVector("right", 10)).toEqual({ dx: 10, dy: 0 });
    expect(jogVector("left", 10)).toEqual({ dx: -10, dy: 0 });
    // Up on the screen is towards smaller y.
    expect(jogVector("up", 0.1)).toEqual({ dx: 0, dy: -0.1 });
    expect(jogVector("down", 50)).toEqual({ dx: 0, dy: 50 });
  });

  it("has the steps of the panel, from a fine one to a long one", () => {
    expect(JOG_STEPS).toEqual([0.1, 1, 10, 50]);
  });
});
