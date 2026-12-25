import { describe, expect, it } from "vitest";
import { applyChange, type Cut, type LayerView, type Mill, type ObjectView, type Plot } from "./document";
import sk from "../locales/sk.json";
import { cutIsPossible, defaultKind, invalidFields, invalidMillFields, invalidPlotFields, KINDS, millWarnings, OPERATIONS, PLOT_TOOLS, summaryOf } from "./layers";
import type { Tool } from "./protocol";

const cut = (patch: Partial<Cut> = {}): Cut => ({ enabled: true, power_percent: 10, feed: 600, passes: 1, ...patch });

describe("invalidFields", () => {
  it("accepts the limits of power, a positive feed and a whole number of passes", () => {
    expect(invalidFields(cut({ power_percent: 0 }))).toEqual([]);
    expect(invalidFields(cut({ power_percent: 100, feed: 0.1, passes: 5 }))).toEqual([]);
  });

  it("names every field that is out of range or not a number", () => {
    expect(invalidFields(cut({ power_percent: 100.5 }))).toEqual(["power_percent"]);
    expect(invalidFields(cut({ power_percent: -1 }))).toEqual(["power_percent"]);
    expect(invalidFields(cut({ feed: 0 }))).toEqual(["feed"]);
    expect(invalidFields(cut({ passes: 0 }))).toEqual(["passes"]);
    expect(invalidFields(cut({ passes: 1.5 }))).toEqual(["passes"]);
    expect(invalidFields(cut({ power_percent: NaN, feed: Infinity, passes: NaN }))).toEqual(["power_percent", "feed", "passes"]);
  });
});

function state(layers: LayerView[], objects: { layer: number; image?: boolean }[]) {
  const views: ObjectView[] = objects.map((o, k) => ({
    id: 100 + k,
    layer: o.layer,
    transform: [1, 0, 0, 1, 0, 0],
    bounds: [0, 0, 1, 1],
    paths: [],
    image: o.image === true ? { width: 2, height: 2, width_mm: 1, height_mm: 1 } : null,
  }));
  return applyChange(null, {
    reset: true, stock: { cut: { material: null, thickness: 3 }, plot: { material: null, thickness: 0 }, mill: { material: null, thickness: 6 } }, revision: 1, dirty: false, path: null, can_undo: false, can_redo: false,
    layers, order: views.map((v) => v.id), changed: views, removed: [], created: [],
  });
}

const plot = (patch: Partial<Plot> = {}): Plot => ({ enabled: true, tool: "knife", passes: 1, fill: null, ...patch });
const mill = (patch: Partial<Mill> = {}): Mill => ({
  enabled: true, operation: "outside", tool: 1, cutting: null, depth: 2, tabs: { count: 0, width: 4, height: 1 }, ...patch,
});
const layer = (id: number, c: Cut, p: Plot = plot({ enabled: false }), m: Mill = mill({ enabled: false })): LayerView => ({
  id, name: `l${id}`, color: "#000000", cut: c, plot: p, mill: m,
});
const tool: Tool = {
  number: 1, name: "Flat 3", shape: "flat", diameter: 3, angle: 0, feed: 600, plunge: 200, rpm: 10000, pass_depth: 1,
};

describe("the layers of a mill", () => {
  it("take a beam and a lead-in of 0 or more", () => {
    const cut = { enabled: true, power_percent: 80, feed: 300, passes: 1 };
    expect(invalidFields({ ...cut, kerf: -1, lead: NaN })).toEqual(["kerf", "lead"]);
    expect(invalidFields({ ...cut, kerf: 0.2, lead: 2 })).toEqual([]);
  });

  it("need a tool of the machine, a depth above zero and tabs that can be made", () => {
    expect(invalidMillFields(mill(), [tool])).toEqual([]);
    expect(invalidMillFields(mill({ tool: 2, depth: 0 }), [tool])).toEqual(["tool", "depth"]);
    expect(invalidMillFields(mill({ tabs: { count: 1.5, width: 0, height: NaN } }), [tool])).toEqual([
      "tabs_count", "tabs_width", "tabs_height",
    ]);
    // A pocket has no tabs, so what is in them does not matter.
    expect(invalidMillFields(mill({ operation: "pocket", tabs: { count: -1, width: 0, height: 0 } }), [tool])).toEqual([]);
    // Only a V bit carves.
    const carving = mill({ operation: "vcarve" });
    expect(invalidMillFields(carving, [tool])).toEqual(["tool"]);
    expect(invalidMillFields(carving, [{ ...tool, shape: "v", angle: 60 }])).toEqual([]);
  });

  it("make a job only from the layers that are on for the mill, with curves", () => {
    const laserOnly = layer(1, cut(), undefined, mill({ enabled: false }));
    expect(cutIsPossible(state([laserOnly], [{ layer: 1 }]), "grbl-mill", [tool])).toBe(false);
    const milled = layer(1, cut({ enabled: false }), undefined, mill());
    expect(cutIsPossible(state([milled], [{ layer: 1 }]), "grbl-mill", [tool])).toBe(true);
    expect(cutIsPossible(state([milled], [{ layer: 1 }]), "grbl-mill", [])).toBe(false);
    expect(cutIsPossible(state([milled], [{ layer: 1, image: true }]), "grbl-mill", [tool])).toBe(false);
  });
});

describe("cutIsPossible", () => {
  it("needs a layer that is switched on and has something on it, and every such layer valid", () => {
    expect(cutIsPossible(null)).toBe(false);
    expect(cutIsPossible(state([layer(1, cut({ enabled: false }))], [{ layer: 1 }]))).toBe(false);
    expect(cutIsPossible(state([layer(1, cut())], [{ layer: 1 }]))).toBe(true);
    expect(cutIsPossible(state([layer(1, cut())], []))).toBe(false);
    expect(cutIsPossible(state([layer(1, cut()), layer(2, cut({ passes: 0 }))], [{ layer: 1 }, { layer: 2 }]))).toBe(false);
  });

  it("does not mind a layer that is off or empty, even with nonsense in it", () => {
    const off = layer(2, cut({ enabled: false, passes: 0 }));
    const empty = layer(3, cut({ feed: -1 }));

    expect(cutIsPossible(state([layer(1, cut()), off, empty], [{ layer: 1 }, { layer: 2 }]))).toBe(true);
  });
});

describe("the kind of a layer", () => {
  it("has usable settings when it is chosen", () => {
    for (const type of ["cut", "fill", "engrave"] as const) {
      expect(defaultKind(type).type).toBe(type);
      expect(invalidFields(cut({ kind: defaultKind(type) }))).toEqual([]);
    }
    expect(defaultKind("engrave")).toEqual({ type: "engrave", lines_per_mm: 10, shading: "dither", overscan: 2.5 });
    expect(defaultKind("fill")).toEqual({ type: "fill", gap: 0.1, angle: 0 });
  });

  it("names the settings of a fill and of an engraving that cannot be used", () => {
    const fill = (gap: number, angle: number) => cut({ kind: { type: "fill", gap, angle } });
    expect(invalidFields(fill(0, 0))).toEqual(["gap"]);
    expect(invalidFields(fill(-0.1, NaN))).toEqual(["gap", "angle"]);
    expect(invalidFields(fill(0.05, -45))).toEqual([]);

    const engrave = (lines_per_mm: number, overscan: number) =>
      cut({ kind: { type: "engrave", lines_per_mm, shading: "grey", overscan } });
    expect(invalidFields(engrave(0, 1))).toEqual(["lines_per_mm"]);
    expect(invalidFields(engrave(NaN, -1))).toEqual(["lines_per_mm", "overscan"]);
    expect(invalidFields(engrave(12.5, 0))).toEqual([]);
  });

  it("does something only with objects of its kind: an engraving with images, a cut or a fill with curves", () => {
    const engraving = layer(1, cut({ kind: defaultKind("engrave") }));
    expect(cutIsPossible(state([engraving], [{ layer: 1 }]))).toBe(false);
    expect(cutIsPossible(state([engraving], [{ layer: 1, image: true }]))).toBe(true);
    expect(cutIsPossible(state([layer(1, cut())], [{ layer: 1, image: true }]))).toBe(false);
    expect(cutIsPossible(state([layer(1, cut({ kind: defaultKind("fill") }))], [{ layer: 1 }]))).toBe(true);
    // A layer with nothing of its kind is not in the job, so nonsense in it does not matter.
    const empty = layer(2, cut({ kind: { type: "engrave", lines_per_mm: 0, shading: "grey", overscan: 1 } }));
    expect(cutIsPossible(state([layer(1, cut()), empty], [{ layer: 1 }, { layer: 2 }]))).toBe(true);
  });
});

describe("the layers of a plotter", () => {
  it("are valid with whole passes and, for a pen that fills, a gap above zero and an angle", () => {
    expect(invalidPlotFields(plot())).toEqual([]);
    expect(invalidPlotFields(plot({ tool: "pen", fill: { gap: 1, angle: 45 } }))).toEqual([]);
    expect(invalidPlotFields(plot({ passes: 0 }))).toEqual(["passes"]);
    expect(invalidPlotFields(plot({ passes: 1.5, fill: { gap: 0, angle: NaN } }))).toEqual(["passes", "gap", "angle"]);
  });

  it("make a job when one is on for the plotter and has curves, whatever the laser does with it", () => {
    const off = cut({ enabled: false });
    expect(cutIsPossible(state([layer(1, off, plot())], [{ layer: 1 }]), "hpgl-plotter")).toBe(true);
    // The same layers are nothing for the laser, and a layer of the laser is nothing for the plotter.
    expect(cutIsPossible(state([layer(1, off, plot())], [{ layer: 1 }]), "grbl-laser")).toBe(false);
    expect(cutIsPossible(state([layer(1, cut())], [{ layer: 1 }]), "hpgl-plotter")).toBe(false);
    // An image is nothing that a plotter can do, and a bad layer stops the job.
    expect(cutIsPossible(state([layer(1, off, plot())], [{ layer: 1, image: true }]), "hpgl-plotter")).toBe(false);
    expect(cutIsPossible(state([layer(1, off, plot()), layer(2, off, plot({ passes: 0 }))], [{ layer: 1 }, { layer: 2 }]), "hpgl-plotter")).toBe(false);
  });
});

describe("the line about a layer", () => {
  const layer: LayerView = {
    id: 1, name: "a", color: "#000000",
    cut: { enabled: true, power_percent: 35, feed: 3000, passes: 1, kind: { type: "fill", gap: 0.1, angle: 0 } },
    plot: { enabled: true, tool: "knife", passes: 2, fill: null },
    mill: { enabled: true, operation: "outside", tool: 1, cutting: null, depth: 3.2, tabs: { count: 0, width: 1, height: 1 } },
  };
  const slovak = (text: string) => (sk as Record<string, string>)[text];

  it("says what each kind of machine does", () => {
    expect(summaryOf(layer, "grbl-laser", slovak, "sk")).toBe("Vyplniť tvary, 35 %, 3000 mm/min");
    expect(summaryOf(layer, "hpgl-plotter", slovak, "sk")).toBe("Nôž, prechody: 2");
    expect(summaryOf(layer, "grbl-mill", slovak, "sk")).toBe("Vyrezať (zvonka), 3,2 mm");
    expect(summaryOf({ ...layer, plot: { ...layer.plot, enabled: false } }, "hpgl-plotter", slovak, "sk")).toBe("Nereže sa");
  });

  it("has a translation of every choice", () => {
    for (const [, label] of [...KINDS, ...PLOT_TOOLS, ...OPERATIONS]) expect(sk).toHaveProperty([label]);
  });
});

describe("millWarnings", () => {
  it("says that a finishing pass goes around a part that nothing holds", () => {
    const layer = (patch: Partial<Mill>) => ({
      id: 1, name: "part", color: "#000000", cut: cut({ enabled: false }), plot: plot({ enabled: false }),
      mill: { enabled: true, operation: "outside", tool: 1, cutting: null, depth: 6, tabs: { count: 0, width: 4, height: 1 }, finish: 0.2, ...patch },
    }) as LayerView;
    const warned = (patch: Partial<Mill>) =>
      millWarnings(state([layer(patch)], [{ layer: 1 }]), 6, { idle: [], straight: [] } as unknown as Parameters<typeof millWarnings>[2]).map((w) => w.text);
    expect(warned({})).toEqual(["The finishing pass goes around parts that are loose by then: add tabs"]);
    expect(warned({ tabs: { count: 2, width: 4, height: 1 } })).toEqual([]);
    expect(warned({ finish: 0 })).toEqual([]);
    expect(warned({ depth: 3 })).toEqual([]);
    expect(warned({ operation: "inside" })).toEqual([]);
  });
});
