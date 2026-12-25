import { get } from "svelte/store";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import * as app from "./app";
import { setTransport } from "./core";
import type { Change, LayerView, ObjectView } from "./document";
import { t } from "./i18n";
import { apply, type Matrix } from "./matrix";

/** A core that keeps objects and layers well enough to see what the editor sends. */
class EditorCore {
  revision = 0;
  layers: LayerView[] = [];
  objects: ObjectView[] = [];
  next = 100;
  calls: { command: string; args: any }[] = [];
  picked: number | null = null;
  inside: number[] = [];

  object(id: number, layer: number, box: [number, number, number, number]): ObjectView {
    return { id, layer, transform: [1, 0, 0, 1, 0, 0], bounds: box, paths: [] };
  }

  change(created: number[] = [], removed: number[] = [], reset = false): Change {
    this.revision++;
    return {
      reset, revision: this.revision, dirty: true, path: null, can_undo: true, can_redo: false,
      layers: this.layers, stock: { cut: { material: null, thickness: 3 }, plot: { material: null, thickness: 0 }, mill: { material: null, thickness: 6 } }, order: this.objects.map((o) => o.id), changed: this.objects, removed, created,
    };
  }

  async answer(command: string, args: any): Promise<unknown> {
    this.calls.push({ command, args });
    switch (command) {
      case "doc.state":
        return this.change([], [], true);
      case "doc.pick":
        return this.picked;
      case "doc.pick_inside":
        return this.inside;
      case "doc.add_layer": {
        const id = this.next++;
        this.layers = [...this.layers, { id, name: args.name, color: "#000000", cut: { enabled: false, power_percent: 10, feed: 600, passes: 1 } }];
        return this.change();
      }
      case "doc.add_shape": {
        const id = this.next++;
        this.objects = [...this.objects, this.object(id, args.layer, [args.x, args.y, args.x + args.width, args.y + args.height])];
        return this.change([id]);
      }
      case "doc.duplicate": {
        const ids = (args.ids as number[]).map(() => this.next++);
        return this.change(ids);
      }
      case "doc.remove": {
        this.objects = this.objects.filter((o) => !args.ids.includes(o.id));
        return this.change([], args.ids);
      }
      default:
        return this.change();
    }
  }

  sent(command: string) {
    return this.calls.filter((c) => c.command === command).map((c) => c.args);
  }
}

let core: EditorCore;

beforeEach(async () => {
  core = new EditorCore();
  core.layers = [{ id: 1, name: "cut", color: "#1f77b4", cut: { enabled: false, power_percent: 10, feed: 600, passes: 1 } }];
  core.objects = [core.object(10, 1, [0, 0, 10, 10]), core.object(11, 1, [20, 0, 40, 20])];
  setTransport((command, args) => core.answer(command, args));
  await app.loadDocument();
});

afterEach(() => {
  app.reset();
  setTransport(null);
});

/** Where the matrix that was sent last takes a point. */
function lastMatrix(): Matrix {
  return core.sent("doc.transform").at(-1).matrix;
}

describe("selecting", () => {
  it("a click picks the object on top, and with Shift adds it or takes it away", async () => {
    core.picked = 11;
    await app.pickAt(25, 5, 0.5, false);
    expect(get(app.selection)).toEqual([11]);
    expect(core.sent("doc.pick").at(-1)).toEqual({ x: 25, y: 5, tolerance: 0.5 });

    core.picked = 10;
    await app.pickAt(5, 5, 0.5, true);
    expect(get(app.selection)).toEqual([11, 10]);
    await app.pickAt(5, 5, 0.5, true);
    expect(get(app.selection)).toEqual([11]);

    core.picked = null;
    await app.pickAt(90, 90, 0.5, false);
    expect(get(app.selection)).toEqual([]);
  });

  it("a frame picks the objects that are wholly inside it, and select all takes everything", async () => {
    core.inside = [10];
    await app.pickInside([-1, -1, 15, 15], false);
    expect(get(app.selection)).toEqual([10]);
    expect(core.sent("doc.pick_inside").at(-1)).toEqual({ x0: -1, y0: -1, x1: 15, y1: 15 });

    app.selectAll();
    expect(get(app.selection)).toEqual([10, 11]);
  });

  it("forgets the objects that are gone, and selects what a command made", async () => {
    app.selectAll();
    await app.deleteSelection();
    expect(core.sent("doc.remove").at(-1)).toEqual({ ids: [10, 11] });
    expect(get(app.selection)).toEqual([]);
  });

  it("has the bounds of the selected objects", () => {
    app.select([10, 11]);
    expect(get(app.selectionBox)).toEqual([0, 0, 40, 20]);
    app.select([]);
    expect(get(app.selectionBox)).toBe(null);
  });
});

describe("changing the selection", () => {
  beforeEach(() => app.select([10, 11]));

  it("moves, nudges and mirrors it as one command each", async () => {
    await app.transformSelection([1, 0, 0, 1, 5, 0]);
    expect(core.sent("doc.transform").at(-1)).toEqual({ ids: [10, 11], matrix: [1, 0, 0, 1, 5, 0] });

    await app.nudge(0, -10);
    expect(apply(lastMatrix(), [0, 0])).toEqual([0, -10]);

    // Mirrored left to right about the middle of the selection, x = 20.
    await app.mirror("horizontal");
    expect(apply(lastMatrix(), [0, 5])).toEqual([40, 5]);
    await app.mirror("vertical");
    expect(apply(lastMatrix(), [0, 0])).toEqual([0, 20]);
  });

  it("takes a new place and size from the panel, and refuses a size of nothing", async () => {
    await app.setFrame({ x: 100 }, false);
    expect(apply(lastMatrix(), [0, 0])).toEqual([100, 0]);

    // From the bottom-left corner, which stays: the top edge (y 0 of the document) goes up.
    await app.setFrame({ width: 80 }, true);
    expect(apply(lastMatrix(), [0, 20])).toEqual([0, 20]);
    expect(apply(lastMatrix(), [40, 0])).toEqual([80, -20]);

    const sent = core.sent("doc.transform").length;
    await app.setFrame({ width: 0 }, false);
    expect(core.sent("doc.transform").length).toBe(sent);
  });

  it("turns to an angle about the middle of the selection", async () => {
    await app.setAngle(90);

    const m = lastMatrix();
    expect(apply(m, [20, 10]).map(Math.round)).toEqual([20, 10]);
    expect(Math.round((Math.atan2(m[1], m[0]) * 180) / Math.PI)).toBe(90);
  });

  it("repeats it in a grid, away from the corner where the head starts", async () => {
    const [x0, y0, x1, y1] = get(app.selectionBox)!;
    await app.repeatSelection(3, 2, 5);
    expect(core.sent("doc.repeat").at(-1)).toEqual({ ids: [10, 11], columns: 3, rows: 2, dx: x1 - x0 + 5, dy: -(y1 - y0 + 5) });
  });

  it("duplicates it and selects the copies", async () => {
    await app.duplicateSelection();

    expect(core.sent("doc.duplicate").at(-1)).toEqual({ ids: [10, 11] });
    expect(get(app.selection)).toEqual([100, 101]);
  });

  it("aligns and distributes it in the core", async () => {
    await app.alignSelection("right");
    await app.distributeSelection("vertical");

    expect(core.sent("doc.align").at(-1)).toEqual({ ids: [10, 11], how: "right" });
    expect(core.sent("doc.distribute").at(-1)).toEqual({ ids: [10, 11], axis: "vertical" });
  });

  it("does nothing without a selection", async () => {
    app.select([]);
    await app.nudge(1, 0);
    await app.deleteSelection();
    await app.mirror("horizontal");

    expect(core.sent("doc.transform")).toEqual([]);
    expect(core.sent("doc.remove")).toEqual([]);
  });
});

describe("shapes", () => {
  it("are drawn on the active layer and selected, and the tool goes back to selecting", async () => {
    app.tool.set("rectangle");

    await app.addShape("rectangle", 5, 6, 30, 20);

    expect(core.sent("doc.add_shape").at(-1)).toEqual({ shape: "rectangle", layer: 1, x: 5, y: 6, width: 30, height: 20 });
    expect(get(app.selection)).toEqual([100]);
    expect(get(app.tool)).toBe("select");
  });

  it("make a layer first in a project that has none", async () => {
    core.layers = [];
    core.objects = [];
    await app.loadDocument();

    await app.addShape("ellipse", 0, 0, 10, 10);

    expect(core.sent("doc.add_layer")).toEqual([{ name: `${get(t)("Layer")} 1` }]);
    expect(core.sent("doc.add_shape").at(-1).layer).toBe(100);
  });
});

describe("layers", () => {
  it("are added, renamed, coloured, moved and removed, and the selection moves to a layer", async () => {
    await app.addLayer("engrave");
    expect(get(app.document)?.layers.map((l) => l.name)).toEqual(["cut", "engrave"]);

    await app.updateLayer(1, { name: "outline" });
    await app.updateLayer(1, { color: "#ff0000" });
    await app.moveLayer(1, 1);
    app.select([10]);
    await app.moveSelectionToLayer(100);
    await app.removeLayer(100);

    expect(core.sent("doc.update_layer")).toEqual([{ id: 1, name: "outline" }, { id: 1, color: "#ff0000" }]);
    expect(core.sent("doc.move_layer")).toEqual([{ id: 1, to: 1 }]);
    expect(core.sent("doc.move_to_layer")).toEqual([{ ids: [10], layer: 100 }]);
    expect(core.sent("doc.remove_layer")).toEqual([{ id: 100 }]);
  });

  it("the active one is the first one until another is chosen, and a removed one is not active", async () => {
    expect(get(app.activeLayer)).toBe(1);
    await app.addLayer("engrave");
    app.activeLayer.set(100);
    core.layers = core.layers.filter((l) => l.id !== 100);
    await app.removeLayer(100);

    expect(get(app.activeLayer)).toBe(1);
  });
});

describe("the chosen layer", () => {
  it("follows what gets selected, and a change of the document does not take it back", async () => {
    await app.addLayer("engrave");
    app.select([]);
    app.activeLayer.set(100);
    app.select([10]);
    expect(get(app.activeLayer)).toBe(1);

    app.activeLayer.set(100);
    await app.updateLayer(100, { name: "other" });
    expect(get(app.activeLayer)).toBe(100);
  });
});

describe("keys", () => {
  it("do what the editor does", async () => {
    app.select([10]);
    await app.runKey("duplicate");
    expect(core.sent("doc.duplicate")).toHaveLength(1);
    await app.runKey({ nudge: [10, 0] });
    expect(apply(lastMatrix(), [0, 0])).toEqual([10, 0]);
    await app.runKey("undo");
    await app.runKey("redo");
    expect(core.calls.map((c) => c.command)).toContain("doc.undo");
    expect(core.calls.map((c) => c.command)).toContain("doc.redo");
    await app.runKey("escape");
    expect(get(app.selection)).toEqual([]);
    await app.runKey("select-all");
    expect(get(app.selection)).toEqual([10, 11]);
    await app.runKey("delete");
    expect(core.sent("doc.remove").at(-1)).toEqual({ ids: [10, 11] });
  });
});
