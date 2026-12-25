import { get } from "svelte/store";
import { DEFAULT_MACHINE, DEFAULT_SETTINGS } from "./settings";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import * as app from "./app";
import { setTransport } from "./core";
import type { Change, Mill } from "./document";
import type { ClientMessage, Fault, Snapshot } from "./protocol";
import type { Server } from "./server";
import { t } from "./i18n";
import { chosen, servers, THIS_COMPUTER } from "./servers";

const idle: Snapshot = { connection: { type: "Disconnected" }, status: null, job: { type: "None" }, origin_set: false, z_set: false, alarm: null, feed_percent: 100, power_percent: 100, time: null, broken: null, homing_allowed: false, ...DEFAULT_MACHINE };
const ready: Snapshot = {
  feed_percent: 100, power_percent: 100,
  connection: { type: "Connected", port: "fake:laser", version: "1.5C" },
  status: { state: "Idle", position: null, work_position: null, probe: false },
  job: { type: "None" },
  origin_set: true,
  z_set: false,
  broken: null,
  alarm: null,
  time: null,
  homing_allowed: false,
  ...DEFAULT_MACHINE,
};

class FakeServer implements Server {
  state: Snapshot = idle;
  problem = null;
  sent: ClientMessage[] = [];
  uploads: Uint8Array[] = [];
  uploadError: string | null = null;
  ports = ["/dev/ttyUSB0", "fake:laser"];
  private stateListeners = new Set<(s: Snapshot) => void>();
  private errorListeners = new Set<(m: string, fault: Fault) => void>();
  private closeListeners = new Set<() => void>();

  send(message: ClientMessage) {
    this.sent.push(message);
  }
  async upload(bytes: Uint8Array<ArrayBuffer>) {
    this.uploads.push(bytes);
    if (this.uploadError !== null) throw new Error(this.uploadError);
    this.emit({ ...this.state, job: { type: "Loaded", lines: 9 } });
    return 9;
  }
  async waitFor() {
    return this.state;
  }
  async listPorts() {
    return this.ports;
  }
  onState(listener: (s: Snapshot) => void) {
    this.stateListeners.add(listener);
    return () => this.stateListeners.delete(listener);
  }
  onError(listener: (m: string, fault: Fault) => void) {
    this.errorListeners.add(listener);
    return () => this.errorListeners.delete(listener);
  }
  onClose(listener: () => void) {
    this.closeListeners.add(listener);
    return () => this.closeListeners.delete(listener);
  }
  close() {}

  emit(snapshot: Snapshot) {
    this.state = snapshot;
    this.stateListeners.forEach((l) => l(snapshot));
  }
  fail(message: string, fault: Fault = "Other") {
    this.errorListeners.forEach((l) => l(message, fault));
  }
  drop() {
    this.closeListeners.forEach((l) => l());
  }
}

/** A core with a small document: one layer, and an object on it after an import. */
class FakeCore {
  revision = 0;
  dirty = false;
  cut = { enabled: false, power_percent: 10, feed: 600, passes: 1 };
  plot = { enabled: false, tool: "knife" as "knife" | "pen", passes: 1, fill: null as { gap: number; angle: number } | null };
  mill: Mill = { enabled: false, operation: "outside", tool: 1, cutting: null, depth: 1, tabs: { count: 0, width: 4, height: 1 } };
  stock: Change["stock"] = { cut: { material: null, thickness: 3 }, plot: { material: null, thickness: 0 }, mill: { material: null, thickness: 6 } };
  hasObject = false;
  dxf: object = { left_out: [] };
  calls: { command: string; args: unknown; binary: boolean | undefined }[] = [];
  /** What the next project command answers: a dialog that the user cancels, or a failure. */
  cancel = false;
  fail: string | null = null;
  /** The copy that a crash left, and where the project is saved. */
  left: { name: string | null; time: number } | null = null;
  path: string | null = null;

  change(reset = false): Change {
    const object = {
      id: 7,
      layer: 1,
      transform: [1, 0, 0, 1, 0, 0] as [number, number, number, number, number, number],
      bounds: [0, 0, 10, 10] as [number, number, number, number],
      paths: [{ points: [[0, 0], [10, 0], [10, 10]] as [number, number][], closed: true }],
    };
    return {
      reset,
      revision: this.revision,
      dirty: this.dirty,
      path: this.path,
      can_undo: this.revision > 0,
      can_redo: false,
      layers: [{ id: 1, name: "outline", color: "#1f77b4", cut: { ...this.cut }, plot: { ...this.plot }, mill: { ...this.mill } }],
      stock: this.stock,
      order: this.hasObject ? [7] : [],
      changed: this.hasObject ? [object] : [],
      removed: [],
      created: [],
    };
  }

  async answer(command: string, args: unknown, binary: boolean | undefined): Promise<unknown> {
    this.calls.push({ command, args, binary });
    if (this.fail !== null) throw this.fail;
    switch (command) {
      case "doc.state":
        return this.change(true);
      case "doc.import_dxf":
        if ("no_unit" in this.dxf) return this.dxf;
        this.revision++;
        return { ...this.change(), ...this.dxf };
      case "text.fonts":
        return ["Abc", "Noto Sans"];
      case "doc.import_svg":
        this.hasObject = true;
        break;
      case "doc.update_layer":
        this.cut = { ...this.cut, ...(args as { cut?: object }).cut };
        this.plot = { ...this.plot, ...(args as { plot?: object }).plot };
        this.mill = { ...this.mill, ...(args as { mill?: object }).mill };
        break;
      case "doc.set_stock": {
        const { stock, layers } = args as { stock?: Change["stock"]; layers: { cut?: object; plot?: object; mill?: object }[] };
        this.stock = stock ?? this.stock;
        for (const layer of layers) {
          this.cut = { ...this.cut, ...layer.cut };
          this.plot = { ...this.plot, ...layer.plot };
          this.mill = { ...this.mill, ...layer.mill };
        }
        break;
      }
      case "doc.add_layer":
      case "doc.add_shape":
      case "doc.set_text":
      case "doc.undo":
        break;
      case "project.new":
      case "project.open":
      case "project.save":
        if (this.cancel) return { cancelled: true };
        if (command === "project.save") this.dirty = false;
        this.revision++;
        return this.change(command !== "project.save");
      case "cam.plan":
        return new Uint8Array([7, 7, 7]).buffer;
      case "cam.mill_preview":
        return { cuts: [{ depth: 2, points: [[0, 0], [10, 0]] }], seconds: 150, idle: ["holes"], straight: [], first_tool: 2, tabs: [{ object: 1, at: [5, 0] }] };
      case "backup.last":
        return this.left;
      case "backup.write":
        return null;
      case "backup.forget":
        this.left = null;
        return null;
      case "backup.restore":
        this.left = null;
        this.dirty = true;
        this.hasObject = true;
        this.revision++;
        return this.change(true);
      case "cam.burned":
        return [{ kerf: 0.2, points: [[0, 0], [10, 0]] }];
      case "calibration.toolpath":
      case "material.kerf_toolpath":
        return new Uint8Array([5, 5]).buffer;
      case "calibration.mill_toolpath":
        return new Uint8Array([6, 6]).buffer;
      case "calibration.solve":
        return { swap_xy: false, invert_x: false, invert_y: true, scale_x: 1.01, scale_y: 1, power_max: 1000 };
      default:
        throw new Error(`unexpected ${command}`);
    }
    this.revision++;
    this.dirty = true;
    return this.change();
  }
}

let server: FakeServer;
let core: FakeCore;

beforeEach(async () => {
  server = new FakeServer();
  core = new FakeCore();
  setTransport((command, args, binary) => core.answer(command, args, binary));
  app.attach(server);
  await app.loadDocument();
});

afterEach(() => {
  chosen.set(0);
  servers.set([THIS_COMPUTER]);
  app.reset();
  setTransport(null);
});

const outlineOn = { enabled: true, power_percent: 10, feed: 600, passes: 1 };

/** A drawing is in the project and the layer outline is on. */
async function drawingWithOutlineOn() {
  await app.importSvg("<svg>square</svg>");
  await app.updateLayer(1, { cut: outlineOn });
}

const last = (command: string) => core.calls.filter((c) => c.command === command).at(-1);

describe("a DXF", () => {
  it("is imported, and what was left out is said", async () => {
    core.dxf = { left_out: [["TEXT", 2], ["hidden", 1]] };
    await app.importDxf("dxf");
    expect(last("doc.import_dxf")?.args).toEqual({ dxf: "dxf", unit: null, corner: { right: false, bottom: true } });
    expect(get(app.notice)).toContain("left out");
    expect(get(app.noticeDetail)).toBe(`2× TEXT, 1× ${get(t)("on hidden layers")}`);
    core.dxf = { left_out: [] };
    await app.importDxf("dxf");
    expect(get(app.notice)).toBeNull();
  });

  it("asks for a unit that the file does not say", async () => {
    core.dxf = { no_unit: [10, 4] };
    await app.importDxf("dxf");
    expect(get(app.unitlessDxf)).toEqual({ dxf: "dxf", size: [10, 4] });
    core.dxf = { left_out: [] };
    await app.importDxf("dxf", 25.4);
    expect(last("doc.import_dxf")?.args).toMatchObject({ unit: 25.4 });
    expect(get(app.unitlessDxf)).toBeNull();
  });

  it("that cannot be read is said", async () => {
    core.fail = "this is not a DXF drawing";
    await app.importDxf("x");
    expect(get(app.notice)).toBe("this is not a DXF drawing");
  });
});

describe("a text", () => {
  const text = { content: "Hi", font: "Noto Sans", height: 10, spacing: 0, line_spacing: 100, align: "left" as const };

  it("is written at the place of the click, on the active layer", async () => {
    expect(await app.loadFonts()).toBe("Noto Sans");
    app.tool.set("text");
    app.newText(3, 4);
    app.newText(5, 6);
    await app.saveText(get(app.textEdit)!, text);
    expect(last("doc.set_text")?.args).toEqual({ text, layer: get(app.activeLayer), x: 5, y: 6 });
    expect(get(app.textEdit)).toBeNull();
    expect(get(app.tool)).toBe("select");
  });

  it("is opened again from its object, and stays open when the core refuses it", async () => {
    await drawingWithOutlineOn();
    app.changeText(7);
    expect(get(app.textEdit)).toBeNull();
    app.document.update((state) => {
      const objects = new Map(state!.objects);
      objects.set(7, { ...objects.get(7)!, text });
      return { ...state!, objects };
    });
    app.changeText(7);
    expect(get(app.textEdit)).toMatchObject({ id: 7, form: { content: "Hi", height: "10" } });
    core.fail = "the font is not on this computer";
    await app.saveText(get(app.textEdit)!, text);
    expect(last("doc.set_text")?.args).toEqual({ text, id: 7 });
    expect(get(app.textEdit)).not.toBeNull();
    expect(get(app.notice)).toBe("the font is not on this computer");
  });
});

describe("the document", () => {
  it("comes from the core at the start", () => {
    expect(get(app.document)?.layers.map((l) => l.name)).toEqual(["outline"]);
    expect(get(app.cutPossible)).toBe(false);
  });

  it("follows every change of the core: an import, a layer switched on, an undo", async () => {
    await app.importSvg("<svg>square</svg>");
    expect(get(app.document)?.objects.size).toBe(1);
    expect(last("doc.import_svg")?.args).toEqual({ svg: "<svg>square</svg>", corner: { right: false, bottom: true } });

    await app.updateLayer(1, { cut: outlineOn });
    expect(last("doc.update_layer")?.args).toEqual({ id: 1, cut: outlineOn });
    expect(get(app.document)?.layers[0].cut.enabled).toBe(true);
    expect(get(app.cutPossible)).toBe(true);

    await app.undo();
    expect(core.calls.some((c) => c.command === "doc.undo")).toBe(true);
  });

  it("sends an image file to the core as base64", async () => {
    await app.importImage(new TextEncoder().encode("foobar"));

    expect(last("doc.import_image")?.args).toEqual({ data: "Zm9vYmFy", corner: { right: false, bottom: true } });
  });

  it("shows a failure of the core and keeps the document as it was", async () => {
    await drawingWithOutlineOn();
    const before = get(app.document);
    core.fail = "the drawing is not an SVG";

    await app.importSvg("bad");

    expect(get(app.notice)).toContain("not an SVG");
    expect(get(app.document)).toBe(before);
  });

  it("shows what the beam burns when a layer says how wide it is, until something is changed", async () => {
    await drawingWithOutlineOn();
    await app.updateLayer(1, { cut: { ...outlineOn, kerf: 0.2 } });
    await vi.waitFor(() => expect(get(app.shownBurned)).toHaveLength(1));
    await app.updateLayer(1, { cut: outlineOn });
    expect(get(app.shownBurned)).toEqual([]);
  });

  it("is copied against a crash a while after a change, and what a crash left can be opened", async () => {
    vi.useFakeTimers();
    try {
      await drawingWithOutlineOn();
      expect(last("backup.write")).toBeUndefined();
      await vi.advanceTimersByTimeAsync(2_000);
      expect(core.calls.filter((c) => c.command === "backup.write")).toHaveLength(1);
      // Without a rest between the changes it is copied too.
      for (let k = 0; k < 20; k++) {
        await app.updateLayer(1, { cut: { ...outlineOn, feed: 100 + k } });
        await vi.advanceTimersByTimeAsync(1_000);
      }
      expect(core.calls.filter((c) => c.command === "backup.write")).toHaveLength(2);
    } finally {
      vi.useRealTimers();
    }
    core.left = { name: "box.rezik", time: 1 };
    await app.findCopy();
    expect(get(app.leftCopy)?.name).toBe("box.rezik");
    await app.restoreCopy();
    expect(get(app.document)?.dirty).toBe(true);
    expect(get(app.leftCopy)).toBeNull();
  });

  it("remembers the last projects, and forgets one that does not open", async () => {
    app.recent.set([]);
    for (const path of ["/a.rezik", "/b.rezik", "/a.rezik"]) {
      core.path = path;
      await app.openProject();
    }
    expect(get(app.recent)).toEqual(["/a.rezik", "/b.rezik"]);
    await app.openRecent("/b.rezik");
    expect(last("project.open")?.args).toEqual({ path: "/b.rezik" });
    core.fail = "no such file";
    await app.openRecent("/b.rezik");
    expect(get(app.recent)).toEqual(["/a.rezik"]);
  });

  it("changes nothing when the user cancels a dialog", async () => {
    await drawingWithOutlineOn();
    const before = get(app.document);
    core.cancel = true;

    await app.openProject();
    await app.saveProject();

    expect(get(app.document)).toBe(before);
    expect(get(app.notice)).toBe(null);
  });

  it("is saved and a new project starts empty", async () => {
    await drawingWithOutlineOn();
    expect(get(app.document)?.dirty).toBe(true);

    await app.saveProject();
    expect(get(app.document)?.dirty).toBe(false);

    core.hasObject = false;
    await app.newProject();
    expect(get(app.document)?.objects.size).toBe(0);
  });
});

describe("the view", () => {
  it("is asked to show everything after an import, an open and a new project, and not after a cancelled dialog", async () => {
    const asked = () => get(app.fitRequests);
    const start = asked();

    await app.importSvg("<svg>square</svg>");
    expect(asked()).toBe(start + 1);
    await app.updateLayer(1, { cut: outlineOn });
    expect(asked()).toBe(start + 1);
    await app.openProject();
    await app.newProject();
    expect(asked()).toBe(start + 3);

    core.cancel = true;
    await app.openProject();
    expect(asked()).toBe(start + 3);
  });
});

describe("making the job", () => {
  it("asks the core for the plan of the document and sends the bytes to the server, before the question", async () => {
    server.emit(ready);
    await drawingWithOutlineOn();

    await app.askStart();

    expect(last("cam.plan")).toEqual({ command: "cam.plan", args: {}, binary: true });
    expect(server.uploads).toEqual([new Uint8Array([7, 7, 7])]);
    expect(get(app.confirming)).toBe("Start");
    expect(server.sent).toEqual([]);
  });

  it("is refused when nothing would be cut or a value is not valid, and nothing is sent", async () => {
    server.emit(ready);
    await app.importSvg("<svg>square</svg>");
    await app.askStart();
    await app.updateLayer(1, { cut: { ...outlineOn, power_percent: 150 } });
    await app.askStart();
    await app.outline();

    expect(server.uploads).toEqual([]);
    expect(server.sent).toEqual([]);
    expect(get(app.confirming)).toBeNull();
  });

  it("ends with a message and no question when the server refuses it", async () => {
    server.emit(ready);
    await drawingWithOutlineOn();
    server.uploadError = "not a toolpath";

    await app.askStart();

    expect(get(app.notice)).toContain("not a toolpath");
    expect(get(app.confirming)).toBeNull();
    expect(get(app.preparing)).toBeNull();
  });

  it("is made anew at every start, of what is on the screen then", async () => {
    server.emit(ready);
    await drawingWithOutlineOn();
    await app.askStart();
    await app.undo();
    expect(get(app.confirming)).toBeNull();
    await app.askStart();
    expect(server.uploads).toHaveLength(2);
    expect(get(app.confirming)).toBe("Start");
  });

  /** The upload takes a while: something happens meanwhile. */
  async function meanwhile(act: () => unknown, start: () => Promise<void>) {
    server.emit(ready);
    await drawingWithOutlineOn();
    const upload = server.upload.bind(server);
    server.upload = async (bytes) => {
      expect(get(app.preparing)).not.toBeNull();
      await act();
      return upload(bytes);
    };
    await start();
    expect(get(app.preparing)).toBeNull();
  }

  it("asks nothing when the drawing was changed meanwhile, and says so", async () => {
    await meanwhile(() => app.updateLayer(1, { cut: { ...outlineOn, power_percent: 11 } }), app.askStart);
    expect(get(app.confirming)).toBeNull();
    expect(get(app.notice)).toContain("Something was changed");
  });

  it("moves nothing when Stop was pressed meanwhile", async () => {
    await meanwhile(app.stop, app.outline);
    expect(server.sent).toEqual([{ type: "Stop" }]);
  });

  it("is made once when Start is pressed twice", async () => {
    server.emit(ready);
    await drawingWithOutlineOn();
    await Promise.all([app.askStart(), app.askStart()]);
    expect(server.uploads).toHaveLength(1);
    expect(get(app.confirming)).toBe("Start");
  });
});

describe("Start", () => {
  async function readyToStart() {
    server.emit(ready);
    await drawingWithOutlineOn();
  }

  it("is asked for first and sent only after the confirmation", async () => {
    await readyToStart();

    await app.askStart();
    expect(get(app.confirming)).toBe("Start");
    expect(server.sent).toEqual([]);

    app.confirmReady.set(true);
    app.confirmStart();
    expect(server.sent).toEqual([{ type: "Start" }]);
    expect(get(app.confirming)).toBeNull();
  });

  it("is not sent by the second click of a double click, which lands on the answer", async () => {
    await readyToStart();
    vi.useFakeTimers();
    await app.askStart();
    vi.advanceTimersByTime(500);
    app.confirmStart();
    expect(server.sent).toEqual([]);
    expect(get(app.confirming)).toBe("Start");

    vi.advanceTimersByTime(200);
    app.confirmStart();
    expect(server.sent).toEqual([{ type: "Start" }]);
    vi.useRealTimers();
  });

  it("knows whether the outline of this job was run from this origin", async () => {
    await readyToStart();
    expect(get(app.outlined)).toBe(false);
    await app.outline();
    expect(get(app.outlined)).toBe(true);
    app.setOrigin();
    expect(get(app.outlined)).toBe(false);
  });

  it("is not sent without being asked for, and the confirmation can be cancelled", async () => {
    await readyToStart();

    app.confirmReady.set(true);
    app.confirmStart();
    expect(server.sent).toEqual([]);

    await app.askStart();
    app.cancelStart();
    app.confirmReady.set(true);
    app.confirmStart();
    expect(server.sent).toEqual([]);
  });

  it("is not asked for when the machine is not ready", async () => {
    await readyToStart();
    server.emit({ ...ready, status: { state: "Alarm", position: null, work_position: null, probe: false } });

    await app.askStart();

    expect(get(app.confirming)).toBeNull();
    expect(server.sent).toEqual([]);
  });

  it("is cancelled when a layer or an option of the job changes, or the machine leaves the idle state while it waits", async () => {
    await readyToStart();
    await app.askStart();
    await app.updateLayer(1, { cut: { ...outlineOn, power_percent: 99 } });
    expect(get(app.confirming)).toBeNull();

    await app.askStart();
    server.emit({ ...ready, job: { type: "Loaded", lines: 9 }, status: { state: "Door", position: null, work_position: null, probe: false } });
    expect(get(app.confirming)).toBeNull();
    app.confirmReady.set(true);
    app.confirmStart();
    expect(server.sent).toEqual([]);
  });
});

describe("jogging", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => {
    app.stopJog();
    vi.useRealTimers();
  });

  it("moves by the chosen step with a click, and the step is carried out to its end", () => {
    server.emit(ready);
    app.jogStep.set(10);

    app.startJog("left");
    vi.advanceTimersByTime(100);
    app.stopJog();

    expect(server.sent).toEqual([{ type: "Jog", dx: -10, dy: 0 }]);
  });

  it("goes on while the button is held and stops at once when it is let go", () => {
    server.emit(ready);
    app.jogStep.set(1);

    app.startJog("down");
    vi.advanceTimersByTime(1000);
    const held = server.sent.length;
    expect(held).toBeGreaterThan(3);
    expect(server.sent.every((m) => m.type === "Jog" && m.dx === 0 && m.dy === 1)).toBe(true);

    app.stopJog();
    expect(server.sent.at(-1)).toEqual({ type: "JogCancel" });
    vi.advanceTimersByTime(1000);
    expect(server.sent).toHaveLength(held + 1);
  });

  it("is not sent when the machine is not ready, and stops when the machine stops being ready", () => {
    server.emit({ ...ready, status: { state: "Alarm", position: null, work_position: null, probe: false } });
    app.startJog("up");
    vi.advanceTimersByTime(1000);
    expect(server.sent).toEqual([]);

    server.emit(ready);
    app.startJog("up");
    vi.advanceTimersByTime(1000);
    const held = server.sent.length;
    server.emit({ ...ready, job: { type: "Running", acked: 0, total: 9, paused: false }, status: { state: "Run", position: null, work_position: null, probe: false } });
    vi.advanceTimersByTime(1000);
    expect(server.sent).toHaveLength(held);
  });

  it("goes to the origin and runs the outline only when they are allowed", async () => {
    server.emit({ ...ready, origin_set: false });
    app.goToOrigin();
    void app.outline();
    expect(server.sent).toEqual([]);

    vi.useRealTimers();
    server.emit(ready);
    await drawingWithOutlineOn();
    app.goToOrigin();
    await app.outline();
    expect(server.sent).toEqual([{ type: "GoToOrigin" }, { type: "Outline" }]);
  });
});

describe("homing", () => {
  const homing: Snapshot = { ...ready, homing_allowed: true };

  it("is asked for first and sent only after the confirmation", () => {
    server.emit(homing);

    app.confirmHome();
    expect(server.sent).toEqual([]);

    app.askHome();
    expect(get(app.confirmingHome)).toBe(true);
    expect(server.sent).toEqual([]);
    app.confirmHome();
    expect(server.sent).toEqual([{ type: "Home" }]);
    expect(get(app.confirmingHome)).toBe(false);
  });

  it("is not asked for, and not sent, for a machine that may not home", () => {
    server.emit(ready);

    app.askHome();
    app.confirmHome();

    expect(get(app.confirmingHome)).toBe(false);
    expect(server.sent).toEqual([]);
  });

  it("can be cancelled, and the question goes away when the machine starts to move", () => {
    server.emit(homing);
    app.askHome();
    app.cancelHome();
    app.confirmHome();
    expect(server.sent).toEqual([]);

    app.askHome();
    server.emit({ ...homing, status: { state: "Jog", position: null, work_position: null, probe: false } });
    expect(get(app.confirmingHome)).toBe(false);
    app.confirmHome();
    expect(server.sent).toEqual([]);
  });
});

describe("the machine", () => {
  it("fills the list of ports and connects to the one that is chosen", async () => {
    await app.refreshPorts();
    expect(get(app.ports)).toEqual(["/dev/ttyUSB0", "fake:laser"]);

    app.selectedPort.set("fake:laser");
    app.connectPort();

    expect(server.sent).toEqual([{ type: "Connect", port: "fake:laser" }]);
  });

  it("does not connect without a port chosen", () => {
    app.selectedPort.set("");

    app.connectPort();

    expect(server.sent).toEqual([]);
  });

  it("sends Pause, Resume and Stop and Unlock only when they are possible", () => {
    server.emit({ ...ready, status: { state: "Alarm", position: null, work_position: null, probe: false } });
    app.unlock();
    app.pause();
    app.resume();
    app.stop();
    expect(server.sent).toEqual([{ type: "Unlock" }, { type: "Stop" }]);

    server.sent = [];
    server.emit({ ...ready, job: { type: "Running", acked: 1, total: 9, paused: false }, status: { state: "Run", position: null, work_position: null, probe: false } });
    app.pause();
    app.resume();
    app.unlock();
    expect(server.sent).toEqual([{ type: "Pause" }]);

    server.sent = [];
    server.emit({ ...ready, job: { type: "Running", acked: 1, total: 9, paused: true }, status: { state: "Hold", position: null, work_position: null, probe: false } });
    app.pause();
    app.resume();
    expect(server.sent).toEqual([{ type: "Resume" }]);
  });

  it("does not start a pattern after Stop, however long it takes to make", async () => {
    server.emit(ready);
    const started = app.runMaterialTest({ side: 30, power_percent: 80, feed: 400, passes: 1 });
    app.stop();
    expect(await started).toBe("The cut was stopped.");
    expect(server.sent).toEqual([{ type: "Stop" }]);
    expect(server.uploads).toEqual([]);
    server.sent = [];
    expect(await app.runMaterialTest({ side: 30, power_percent: 80, feed: 400, passes: 1 })).toBeNull();
    expect(server.sent).toEqual([{ type: "Start" }]);
  });

  it("asks anew whether the origin holds when it may have moved", () => {
    const broken = { at: 5, ended: 6, length: 20, x: 1, y: 2, chosen: true, tool: null, same_tool: true };
    server.emit({ ...ready, broken });
    app.originHolds.set(true);
    server.emit({ ...ready, broken });
    expect(get(app.originHolds)).toBe(true);
    app.setOrigin();
    expect(get(app.originHolds)).toBe(false);
    app.originHolds.set(true);
    server.emit({ ...ready, broken, connection: { type: "Disconnected" } });
    expect(get(app.originHolds)).toBe(false);
  });

  it("forgets the marks of a sheet when it goes to another server", () => {
    app.setPrinting({ found: [[1, 1]] });
    app.attach(new FakeServer());
    expect(get(app.printing).found).toEqual([]);
  });

  it("goes on with a broken job after the question, and the drawing has to be prepared anew then", () => {
    const broken = { at: 5, ended: 6, length: 20, x: 1, y: 2, chosen: false, tool: null, same_tool: true };
    server.emit({ ...ready, broken });
    app.askGoOn();
    expect(get(app.confirming)).toBeNull();

    app.tool.set("place");
    app.choosePlaceNear(3, 4);
    app.choosePlace(null);
    server.emit({ ...ready, broken: { ...broken, chosen: true } });
    app.askGoOn();
    expect(get(app.confirming)).toBe("GoOn");
    app.confirmReady.set(true);
    app.confirmStart();
    expect(server.sent).toEqual([{ type: "ChoosePlaceNear", x: 3, y: 4 }, { type: "ChoosePlace", at: null }, { type: "GoOn", at: 5, holds: true }]);
    expect(get(app.prepared)).toBe(false);
    // It runs, so there is no place to choose any more.
    server.emit({ ...ready, broken: null });
    expect(get(app.tool)).toBe("select");
  });

  it("asks before a machine on another computer goes on, but never before it stops", () => {
    servers.set([THIS_COMPUTER, { address: "mill.lan:7878", key: "k" }]);
    chosen.set(1);
    server.emit({ ...ready, job: { type: "Running", acked: 1, total: 9, paused: true }, status: { state: "Hold", position: null, work_position: null, probe: false } });

    app.resume();
    expect(get(app.confirming)).toBe("Resume");
    expect(server.sent).toEqual([]);
    app.confirmReady.set(true);
    app.confirmStart();
    app.stop();
    expect(server.sent).toEqual([{ type: "Resume" }, { type: "Stop" }]);
  });
});

describe("the link to the server", () => {
  it("shows the state that the server sends", () => {
    server.emit(ready);

    expect(get(app.snapshot)).toEqual(ready);
  });

  it("shows the error that the server sends", () => {
    server.fail("a job is running");

    expect(get(app.notice)).toBe("a job is running");
  });

  it("says when the connection to the server is lost, and has nothing to press", () => {
    server.emit(ready);

    server.drop();

    expect(get(app.serverUp)).toBe(false);
    expect(get(app.buttons).canStop).toBe(false);
  });
});

describe("a new connection to the server", () => {
  it("keeps the document", async () => {
    await drawingWithOutlineOn();
    const before = get(app.document);
    const second = new FakeServer();

    app.attach(second);

    expect(get(app.document)).toBe(before);
    expect(get(app.serverUp)).toBe(true);
    // The server knows the job only of the connection that uploaded it.
    expect(get(app.prepared)).toBe(false);
    // And the old server is not listened to any more.
    server.fail("old");
    expect(get(app.notice)).toBe(null);
  });
});

describe("the settings of the machine", () => {
  const changed = { ...DEFAULT_SETTINGS, invert_y: true, jog_feed: 1500 };

  it("are sent to the server, also with no machine connected", () => {
    server.emit(idle);
    app.saveSettings(changed);
    expect(server.sent).toEqual([{ type: "SetSettings", settings: changed }]);
  });

  it("are not sent while a job runs", () => {
    server.emit({ ...ready, status: { state: "Run", position: null, work_position: null, probe: false }, job: { type: "Running", acked: 1, total: 9, paused: false } });
    app.saveSettings(changed);
    expect(server.sent).toEqual([]);
  });

  it("of the server are what the application shows", () => {
    server.emit({ ...idle, settings: changed });
    expect(get(app.snapshot).settings).toEqual(changed);
  });
});

describe("a job for the plotter", () => {
  const plotter = {
    ...ready,
    origin_set: false,
    settings: { ...DEFAULT_SETTINGS, name: "Plotter", kind: "hpgl-plotter" as const, knife_offset: 0.25, overcut: 0.5 },
    abilities: { jog: false, origin: false, unlock: false, z: false, feed: false, power: false },
  };

  it("is made of the layers that are on for the plotter, with the blade of the settings", async () => {
    server.emit(plotter);
    await drawingWithOutlineOn();
    // On for the laser only: nothing for the plotter to do.
    expect(get(app.cutPossible)).toBe(false);
    await app.askStart();
    expect(core.calls.some((c) => c.command === "cam.plan")).toBe(false);

    await app.updateLayer(1, { plot: { enabled: true, tool: "knife", passes: 1, fill: null } });
    expect(get(app.cutPossible)).toBe(true);
    await app.askStart();

    expect(last("cam.plan")).toEqual({ command: "cam.plan", args: { plotter: { knife_offset: 0.25, overcut: 0.5 } }, binary: true });
    expect(get(app.prepared)).toBe(true);
    // No origin is set in the application, and the job can start.
    expect(get(app.buttons).canStart).toBe(true);
  });
});

describe("a job of the mill", () => {
  const tool = { number: 1, name: "Flat", shape: "flat" as const, diameter: 3, angle: 0, feed: 600, plunge: 200, rpm: 10000, pass_depth: 1 };
  const mill = {
    ...ready,
    z_set: true,
    settings: { ...DEFAULT_SETTINGS, name: "Mill", kind: "grbl-mill" as const, tools: [tool] },
    abilities: { jog: true, origin: true, unlock: true, z: true, feed: true, power: false },
  };

  it("is made of the layers that are on for the mill, with its tools and the safe height", async () => {
    app.setMillJob({ safe_z: 5 });
    server.emit(mill);
    await drawingWithOutlineOn();
    expect(get(app.cutPossible)).toBe(false);

    await app.updateLayer(1, { mill: { enabled: true, operation: "outside", tool: 1, cutting: null, depth: 2, tabs: { count: 0, width: 4, height: 1 } } });
    expect(get(app.cutPossible)).toBe(true);
    // The preview comes on its own, with nothing sent to the server.
    await vi.waitFor(() => expect(get(app.shownMillPreview)?.seconds).toBe(150));
    expect(server.uploads).toEqual([]);
    await app.askStart();
    expect(core.calls.filter((c) => c.command === "cam.mill_preview")).toHaveLength(1);

    expect(last("cam.plan")).toEqual({ command: "cam.plan", args: { mill: { safe_z: 5, mirrored: false, tools: [tool] } }, binary: true });
    expect(last("cam.mill_preview")?.args).toEqual({ mill: { safe_z: 5, mirrored: false, tools: [tool] } });
    expect(get(app.shownMillPreview)?.seconds).toBe(150);
    expect(get(app.buttons).canStart).toBe(true);
    // The layers that cut nothing, and with a thinner material the layer that goes through it.
    expect(get(app.millWarningsShown)).toEqual([{ text: expect.stringContaining("Cut nothing"), layers: ["holes"] }]);
    expect(get(app.confirming)).toBe("Start");
    await app.setStock({ thickness: 1 });
    await vi.waitFor(() => expect(get(app.millWarningsShown).map((w) => w.layers)).toEqual([["outline"], ["holes"]]));
    // A layer that goes through the material follows its thickness.
    await app.updateLayer(1, { mill: { ...get(app.document)!.layers[0].mill, through: true } });
    await app.setStock({ thickness: 4 });
    expect(get(app.document)!.layers[0].mill.depth).toBe(4);
    await app.askStart();
    // Another safe height makes the job and the question stale, and the preview is not shown.
    app.setMillJob({ safe_z: 10 });
    expect(get(app.confirming)).toBeNull();
    expect(get(app.shownMillPreview)).toBeNull();
    // The tabs are asked for by hand as points of the drawing.
    await app.setTabs(1, [[5, 0]]);
    expect(last("doc.set_tabs")?.args).toEqual({ items: [{ id: 1, points: [[5, 0]] }] });
  });
});

describe("cutting around a print", () => {
  const plotter = {
    ...ready,
    origin_set: false,
    settings: { ...DEFAULT_SETTINGS, name: "Plotter", kind: "hpgl-plotter" as const, knife_offset: 0.25, overcut: 0.5 },
    abilities: { jog: false, origin: false, unlock: false, z: false, feed: false, power: false },
  };
  const headAt = (x: number, y: number) => server.emit({ ...plotter, status: { ...plotter.status!, position: [x, y, 0] } });

  it("starts only after the four marks were found, and lays the job on them", async () => {
    server.emit(plotter);
    await drawingWithOutlineOn();
    await app.updateLayer(1, { plot: { enabled: true, tool: "knife", passes: 1, fill: null } });
    expect(get(app.buttons).canStart).toBe(true);
    app.setPrinting({ on: true, margin: 10 });
    expect(get(app.buttons).startNeeds).toBe("Find the marks of the printed sheet to start.");
    const marks = get(app.printMarks)!;
    const [width, height] = [marks[1]![0] - marks[0]![0], marks[2]![1] - marks[0]![1]];

    server.sent.length = 0;
    app.aimAtMark();
    headAt(0, 0);
    app.jogStep.set(1);
    app.nudgeHead("right");
    headAt(1, 0);
    const now = vi.spyOn(Date, "now");
    let time = 1e6;
    const found = () => {
      now.mockReturnValue((time += 700));
      app.markFound();
    };
    found();
    headAt(1 + width, 0);
    // A double click is not a word about the next mark.
    app.markFound();
    expect(get(app.foundMarks).length).toBe(1);
    found();
    headAt(1, height);
    found();
    headAt(1 + width, height);
    expect(get(app.buttons).canStart).toBe(false);
    found();
    now.mockRestore();
    expect(server.sent).toEqual([
      { type: "Aim", x: 0, y: 0 }, { type: "Aim", x: 1, y: 0 }, { type: "Aim", x: 1 + width, y: 0 }, { type: "Aim", x: 1, y: height },
      { type: "Aim", x: 1 + width, y: height },
    ]);
    expect(get(app.buttons).canStart).toBe(true);
    await app.askStart();
    const places = [[1, 0], [1 + width, 0], [1, height], [1 + width, height]];
    expect(last("cam.plan")?.args).toEqual({ plotter: { knife_offset: 0.25, overcut: 0.5, sheet: { marks, found: places } } });

    // Other marks are not those of the sheet, and the next sheet lies elsewhere.
    app.setPrinting({ margin: 12 });
    expect(get(app.foundMarks)).toEqual([]);
    app.setPrinting({ margin: 10 });
    expect(get(app.foundMarks).length).toBe(4);
    server.emit({ ...plotter, job: { type: "Running", acked: 1, total: 2, paused: false } });
    server.emit({ ...plotter, job: { type: "Finished" } });
    expect(get(app.foundMarks)).toEqual([]);
    app.setPrinting({ on: false });
  });
});

describe("the weeding frame", () => {
  const plotter = {
    ...ready,
    origin_set: false,
    settings: { ...DEFAULT_SETTINGS, name: "Plotter", kind: "hpgl-plotter" as const, knife_offset: 0.25, overcut: 0.5 },
    abilities: { jog: false, origin: false, unlock: false, z: false, feed: false, power: false },
  };

  it("goes into the job of a plotter when it is on, and a change of it makes the job stale", async () => {
    app.setWeeding({ on: false, margin: 5, divide: false });
    server.emit(plotter);
    await drawingWithOutlineOn();
    await app.updateLayer(1, { plot: { enabled: true, tool: "knife", passes: 1, fill: null } });
    await app.askStart();
    expect(get(app.prepared)).toBe(true);

    app.setWeeding({ on: true, margin: 8, divide: true });
    expect(get(app.prepared)).toBe(false);
    await app.askStart();
    expect(last("cam.plan")?.args).toEqual({ plotter: { knife_offset: 0.25, overcut: 0.5, frame: { margin: 8, divide: true } } });
    expect(get(app.prepared)).toBe(true);

    // A margin that is no number is refused before the core is asked.
    app.setWeeding({ margin: NaN });
    const asked = core.calls.filter((c) => c.command === "cam.plan").length;
    await app.askStart();
    expect(core.calls.filter((c) => c.command === "cam.plan").length).toBe(asked);
    expect(get(app.prepared)).toBe(false);
    app.setWeeding({ on: false, margin: 5, divide: false });
  });

  it("comes with the panels of a long job when the settings have a length, along the feed of the machine", async () => {
    server.emit({ ...plotter, settings: { ...plotter.settings, panel: 400, swap_xy: true } });
    await drawingWithOutlineOn();
    await app.updateLayer(1, { plot: { enabled: true, tool: "knife", passes: 1, fill: null } });
    await app.askStart();
    expect(last("cam.plan")?.args).toEqual({ plotter: { knife_offset: 0.25, overcut: 0.5, panels: { length: 400, along: "y", from_end: false } } });
  });

  it("is nothing for the laser", async () => {
    app.setWeeding({ on: true, margin: 8, divide: true });
    server.emit(ready);
    await drawingWithOutlineOn();
    await app.askStart();
    expect(last("cam.plan")?.args).toEqual({});
    app.setWeeding({ on: false, margin: 5, divide: false });
  });
});

describe("what of the drawing is cut and where", () => {
  const plotter: Snapshot = {
    ...ready,
    origin_set: false,
    settings: { ...DEFAULT_SETTINGS, name: "Plotter", kind: "hpgl-plotter" },
    abilities: { jog: false, origin: false, unlock: false, z: false, feed: false, power: false },
  };
  const box = (x0: number, y0: number, x1: number, y1: number) => [x0, y0, x1, y1] as [number, number, number, number];

  /** Two squares above the origin (y goes down), the ids 7 and 8. */
  async function twoSquares() {
    await drawingWithOutlineOn();
    await app.updateLayer(1, { plot: { enabled: true, tool: "knife", passes: 1, fill: null } });
    app.document.update((state) => {
      const one = state!.objects.get(7)!;
      return { ...state!, order: [7, 8], objects: new Map([[7, { ...one, bounds: box(20, -40, 30, -30) }], [8, { ...one, id: 8, bounds: box(50, -40, 60, -30) }]]) };
    });
    app.selection.set([]);
  }

  it("is only what is selected, and without a selection there is nothing to start", async () => {
    server.emit(ready);
    await twoSquares();
    app.setJobScope({ only: true });
    expect(get(app.buttons).startNeeds).toBe("Select the objects to cut.");
    expect(get(app.buttons).canStart).toBe(false);

    app.selection.set([8]);
    expect(get(app.jobCount)).toEqual({ cut: 1, all: 2 });
    await app.askStart();
    expect(last("cam.plan")?.args).toEqual({ only: [8], at: [0, 0] });
    app.confirming.set(null);

    // Another selection is another job.
    await app.outline();
    expect(get(app.outlined)).toBe(true);
    app.selection.set([7]);
    expect(get(app.prepared)).toBe(false);
    expect(get(app.outlined)).toBe(false);
  });

  it("does not depend on the selection when all is cut", async () => {
    server.emit(ready);
    await twoSquares();
    await app.askStart();
    app.selection.set([7]);
    expect(get(app.prepared)).toBe(true);
    expect(last("cam.plan")?.args).toEqual({});
  });

  it("starts in the corner of what is cut, on a plotter in the one that it counts from", async () => {
    server.emit(ready);
    await twoSquares();
    app.setJobScope({ corner: true });
    expect(get(app.jobStart)).toEqual([20, -30]);
    app.setJobScope({ only: true });
    app.selection.set([8]);
    expect(get(app.jobStart)).toEqual([50, -30]);
    for (const [invert_x, invert_y, at] of [[false, false, [50, -40]], [true, false, [60, -40]], [false, true, [50, -30]], [true, true, [60, -30]]] as const) {
      server.emit({ ...plotter, settings: { ...plotter.settings, invert_x, invert_y } });
      expect(get(app.jobStart)).toEqual(at);
    }
    app.setWeeding({ on: true, margin: 5 });
    expect(get(app.jobStart)).toEqual([65, -25]);
    app.setWeeding({ on: false });
    await app.askStart();
    expect(last("cam.plan")?.args).toMatchObject({ only: [8], at: [60, -30], plotter: {} });
  });

  it("stays in its place of the whole drawing on a plotter that counts from the other side", async () => {
    server.emit({ ...plotter, settings: { ...plotter.settings, invert_x: true, invert_y: true } });
    await twoSquares();
    app.setJobScope({ only: true });
    app.selection.set([7]);
    expect(get(app.jobStart)).toEqual([60, 0]);
  });

  it("is laid by the marks when it is cut around a print", async () => {
    server.emit(plotter);
    await twoSquares();
    app.setJobScope({ only: true, corner: true });
    app.selection.set([8]);
    app.setPrinting({ on: true, margin: 10 });
    const marks = get(app.printMarks)!;
    expect(marks[0][0]).toBeLessThan(20);
    app.setPrinting({ found: marks, of: JSON.stringify([marks, get(app.printFirst)]) });
    expect(get(app.jobStart)).toEqual(get(app.printOrigin));
    await app.askStart();
    expect(last("cam.plan")?.args).toMatchObject({ only: [8] });
    expect(last("cam.plan")?.args).not.toHaveProperty("at");
    app.setPrinting({ on: false, found: [] });
  });

  it("holds the place of the head and of a broken-off job, whatever is selected meanwhile", async () => {
    server.emit(ready);
    await twoSquares();
    app.setJobScope({ only: true, corner: true });
    app.selection.set([8]);
    await app.askStart();
    server.emit({ ...ready, job: { type: "Running", acked: 1, total: 9, paused: false } });
    app.selection.set([7]);
    expect(get(app.headOrigin)).toEqual([50, -30]);

    const broken = { at: 5, ended: 6, length: 20, x: 1, y: -2, chosen: true, tool: null, same_tool: true };
    server.emit({ ...ready, broken });
    expect(get(app.headOrigin)).toEqual([20, -30]);
    expect(get(app.brokenPlace)).toEqual([51, -32]);
    app.choosePlaceNear(55, -35);
    expect(server.sent.at(-1)).toEqual({ type: "ChoosePlaceNear", x: 5, y: -5 });

    // Another job that is made but not started does not move the place of the one that was broken off.
    await app.askStart();
    expect(get(app.brokenPlace)).toEqual([51, -32]);
  });

  it("is all of the drawing again in another project", async () => {
    await app.importSvg("<svg>square</svg>");
    app.selection.set([7]);
    app.setJobScope({ only: true });
    await app.openProject();
    expect(get(app.jobScope).only).toBe(false);
    // The new project has an object of the same number.
    expect(get(app.document)?.order).toEqual([7]);
    expect(get(app.selection)).toEqual([]);
  });
});

describe("the machines", () => {
  const two = { ...idle, machines: [{ name: "Laser", kind: "grbl-laser" as const }, { name: "Plotter", kind: "hpgl-plotter" as const }] };

  it("are chosen, added and removed through the server while none is connected", () => {
    server.emit(two);
    app.selectMachine(1);
    app.addMachine("hpgl-plotter");
    app.removeMachine();
    expect(server.sent).toEqual([
      { type: "SelectMachine", index: 1 },
      { type: "AddMachine", kind: "hpgl-plotter" },
      { type: "RemoveMachine", index: 0 },
    ]);
  });

  it("each offer their own port", () => {
    server.emit(two);
    app.ports.set(["/dev/ttyUSB0", "/dev/ttyUSB1"]);
    app.selectedPort.set("/dev/ttyUSB0");
    server.emit({ ...two, selected: 1, settings: { ...two.settings, port: "/dev/ttyUSB1" } });
    expect(get(app.selectedPort)).toBe("/dev/ttyUSB1");
    server.emit({ ...two, selected: 0, settings: { ...two.settings, port: null } });
    expect(get(app.selectedPort)).toBe("");
  });

  it("are left alone when the machine is already the chosen one, when it is the last, and while one is connected", () => {
    server.emit(two);
    app.selectMachine(0);
    server.emit(idle);
    app.removeMachine();
    server.emit({ ...ready, machines: two.machines });
    app.selectMachine(1);
    app.addMachine("grbl-laser");
    app.removeMachine();
    expect(server.sent).toEqual([]);
  });
});

describe("the calibration guide", () => {
  const upsideDown = { swapped: false, mirrored_x: false, mirrored_y: true };

  it("cuts its pattern: uploads it and starts it, which is not the job of the drawing", async () => {
    server.emit(ready);
    await drawingWithOutlineOn();
    await app.askStart();
    expect(get(app.prepared)).toBe(true);
    server.sent = [];

    expect(await app.cutCalibrationPattern(10, 600, 400)).toBeNull();

    expect(core.calls.at(-1)).toEqual({ command: "calibration.toolpath", args: { power_percent: 10, feed: 600, long: 400 }, binary: true });
    expect(server.uploads.at(-1)).toEqual(new Uint8Array([5, 5]));
    expect(server.sent).toEqual([{ type: "Start" }]);
    expect(get(app.prepared)).toBe(false);
  });

  it("is engraved by a mill with the tool that is chosen, and only with the zero of Z", async () => {
    const tool = { number: 2, name: "V", shape: "v" as const, diameter: 6, angle: 60, feed: 400, plunge: 100, rpm: 12000, pass_depth: 0.5 };
    const mill = {
      ...ready,
      settings: { ...DEFAULT_SETTINGS, kind: "grbl-mill" as const, tools: [tool] },
      abilities: { jog: true, origin: true, unlock: true, z: true, feed: true, power: false },
    };
    app.setMillJob({ safe_z: 5 });
    server.emit(mill);
    expect(await app.cutCalibrationPattern(100, 600, 100, { tool: 2, depth: 0.2 })).toBe("Set the zero of Z to start.");
    server.emit({ ...mill, z_set: true });
    expect(await app.cutCalibrationPattern(100, 600, 100, { tool: 9, depth: 0.2 })).toBe("Choose a tool of the mill.");

    expect(await app.cutCalibrationPattern(100, 600, 100, { tool: 2, depth: 0.2 })).toBeNull();

    expect(core.calls.at(-1)).toEqual({
      command: "calibration.mill_toolpath", args: { long: 100, depth: 0.2, safe_z: 5, tool }, binary: true,
    });
    expect(server.uploads.at(-1)).toEqual(new Uint8Array([6, 6]));
  });

  it("does not cut without the origin, and says what it waits for", async () => {
    server.emit({ ...ready, origin_set: false });
    expect(app.calibrationNeeds()).toBe("Set the origin to start.");

    expect(await app.cutCalibrationPattern(10, 600, 100)).toBe("Set the origin to start.");

    expect(server.uploads).toEqual([]);
    expect(server.sent).toEqual([]);
  });

  it("does not cut on a machine that is not connected or not idle", async () => {
    server.emit(idle);
    expect(await app.cutCalibrationPattern(10, 600, 100)).toBe("Connect the machine to start.");
    server.emit({ ...ready, status: { state: "Alarm", position: null, work_position: null, probe: false } });
    expect(await app.cutCalibrationPattern(10, 600, 100)).toBe("The machine must be idle to start.");
    expect(server.sent).toEqual([]);
  });

  it("does not start what the server refused to take", async () => {
    server.emit(ready);
    server.uploadError = "not a toolpath";
    expect(await app.cutCalibrationPattern(10, 600, 100)).toBe("not a toolpath");
    expect(server.sent).toEqual([]);
  });

  it("saves the profile that the core computed and keeps the rest of the settings", async () => {
    const settings = { ...DEFAULT_SETTINGS, port: "/dev/ttyUSB0", jog_feed: 1500 };
    server.emit({ ...ready, settings });

    expect(await app.applyCalibration(upsideDown, 396, 200, 400)).toBeNull();

    expect(core.calls.at(-1)).toMatchObject({
      command: "calibration.solve",
      args: { profile: { swap_xy: false, invert_x: false, invert_y: false, scale_x: 1, scale_y: 1, power_max: 1000 }, seen: upsideDown, long: 396, short: 200, drawn: 400 },
    });
    expect(server.sent).toEqual([{ type: "SetSettings", settings: { ...settings, invert_y: true, scale_x: 1.01 } }]);
  });

  it("saves nothing when the core refuses the measures", async () => {
    server.emit(ready);
    core.fail = "the short side is not a length";
    expect(await app.applyCalibration(upsideDown, 100, 0, 100)).toBe("the short side is not a length");
    expect(server.sent).toEqual([]);
  });
});

describe("a failure that the server names by its kind", () => {
  it("is explained to the user, with what the server said as the detail", () => {
    server.fail("cannot open /dev/ttyUSB0: Permission denied", "PortDenied");
    expect(get(app.notice)).toMatch(/^You have no right to use this port/);
    expect(get(app.noticeDetail)).toBe("cannot open /dev/ttyUSB0: Permission denied");
  });

  it("of no kind is shown as the server said it, and a new notice drops an old detail", () => {
    server.fail("cannot open /dev/ttyUSB0: Permission denied", "PortDenied");
    server.fail("no job");
    expect(get(app.notice)).toBe("no job");
    expect(get(app.noticeDetail)).toBeNull();

    server.fail("cannot open COM3", "PortBusy");
    app.notice.set(null);
    expect(get(app.noticeDetail)).toBeNull();
  });
});

describe("the port of the settings", () => {
  it("is chosen when the ports are listed and it is among them", async () => {
    server.emit({ ...idle, settings: { ...DEFAULT_SETTINGS, port: "fake:laser" } });
    await app.refreshPorts();
    expect(get(app.selectedPort)).toBe("fake:laser");
  });

  it("does not replace a port that the user chose, and is not chosen when it is not plugged in", async () => {
    server.emit({ ...idle, settings: { ...DEFAULT_SETTINGS, port: "/dev/ttyUSB7" } });
    await app.refreshPorts();
    expect(get(app.selectedPort)).toBe("");

    app.selectedPort.set("/dev/ttyUSB0");
    server.emit({ ...idle, settings: { ...DEFAULT_SETTINGS, port: "fake:laser" } });
    await app.refreshPorts();
    expect(get(app.selectedPort)).toBe("/dev/ttyUSB0");
  });
});

describe("a machine that connects on its own", () => {
  const known: Snapshot = { ...idle, settings: { ...DEFAULT_SETTINGS, port: "fake:laser" } };
  const connects = () => server.sent.filter((m) => m.type === "Connect").length;

  it("is connected once to the port that is remembered, and not after it was disconnected or lost", async () => {
    server.emit(known);
    await app.refreshPorts();
    expect(server.sent).toEqual([{ type: "Connect", port: "fake:laser" }]);

    server.emit({ ...ready, settings: known.settings });
    server.emit(known);
    await app.refreshPorts();
    server.emit({ ...known, connection: { type: "Lost", reason: "x", fault: "LineBroken" } });
    await app.refreshPorts();
    expect(connects()).toBe(1);
  });

  it("is left alone when it is switched off in the settings, with no port remembered, and with another one chosen", async () => {
    server.emit({ ...known, settings: { ...known.settings, auto_connect: false } });
    await app.refreshPorts();
    server.emit(idle);
    await app.refreshPorts();
    app.selectedPort.set("/dev/ttyUSB0");
    server.emit(known);
    await app.refreshPorts();
    expect(server.sent).toEqual([]);
  });

  it("is left alone when another computer has it connected already, also after that one disconnects it", async () => {
    server.state = { ...ready, settings: known.settings };
    app.attach(server);
    await app.refreshPorts();
    server.emit(known);
    await app.refreshPorts();
    expect(server.sent).toEqual([]);
  });

  it("is connected when it is plugged in later", async () => {
    vi.useFakeTimers();
    app.attach(server);
    server.ports = [];
    server.emit(known);
    await vi.advanceTimersByTimeAsync(5_000);
    expect(server.sent).toEqual([]);
    server.ports = ["fake:laser"];
    await vi.advanceTimersByTimeAsync(5_000);
    expect(connects()).toBe(1);
    vi.useRealTimers();
  });

  it("is connected when it is chosen here, and not when another client chooses it", async () => {
    const machines = [{ name: "Laser", kind: "grbl-laser" as const }, { name: "Mill", kind: "grbl-mill" as const }];
    server.emit({ ...ready, machines });
    server.emit({ ...idle, machines });
    await app.refreshPorts();
    server.emit({ ...known, machines, selected: 1 });
    expect(connects()).toBe(0);
    server.emit({ ...idle, machines });
    app.selectMachine(1);
    server.emit({ ...known, machines, selected: 1 });
    expect(connects()).toBe(1);
  });

  const locked: Snapshot = { ...ready, status: { state: "Alarm", position: null, work_position: null, probe: false } };
  const connectTo = (state: Snapshot) => {
    app.selectedPort.set("fake:laser");
    app.connectPort();
    server.sent = [];
    server.emit(state);
  };

  it("is unlocked once when it is locked at the connection, and the user is told", () => {
    connectTo(locked);
    expect(server.sent).toEqual([{ type: "Unlock" }]);
    expect(get(app.notice)).toContain("it was unlocked");
    // It locks itself again, or an alarm comes later: that is for the user.
    server.emit(ready);
    server.emit(locked);
    expect(server.sent).toHaveLength(1);
  });

  it("is not unlocked in an alarm with a number, at an open door, when it may home, when it is switched off, or on another computer", () => {
    const cases: Snapshot[] = [
      { ...locked, alarm: 1 },
      { ...locked, status: { ...locked.status!, state: "Door" } },
      { ...locked, homing_allowed: true },
      { ...locked, settings: { ...locked.settings, auto_connect: false } },
    ];
    for (const state of cases) {
      server.emit(idle);
      connectTo(state);
      expect(server.sent).toEqual([]);
    }
    servers.set([THIS_COMPUTER, { address: "mill.lan:7878", key: "k" }]);
    chosen.set(1);
    server.emit(idle);
    connectTo(locked);
    expect(server.sent).toEqual([]);
  });

  it("is not unlocked when somebody else has connected it", () => {
    server.emit(locked);
    expect(server.sent).toEqual([]);
  });
});

describe("the material of the job", () => {
  const cut = (power_percent: number, thickness?: number) => ({ operation: "cut", power_percent, feed: 300, passes: 2, ...(thickness === undefined ? {} : { thickness }) });
  const plywood = { name: "Plywood", note: "", rows: [cut(80, 3), cut(90, 4)] };
  const layer = () => get(app.document)!.layers[0];
  const source = () => get(app.stock)?.sources.get(1);

  beforeEach(() => server.emit({ ...ready, materials: [plywood] }));

  it("fills the layers together with the choice, and a change of the thickness fills them again", async () => {
    await drawingWithOutlineOn();
    expect(source()).toBe("free");
    const before = core.calls.length;

    await app.chooseMaterial("Plywood");

    // One command is one step of undo.
    expect(core.calls.slice(before).map((c) => c.command)).toEqual(["doc.set_stock"]);
    expect(layer().cut).toMatchObject({ enabled: true, power_percent: 80, feed: 300, passes: 2, own: false });
    expect(source()).toBe("material");
    await app.setStock({ thickness: 4 });
    expect(layer().cut.power_percent).toBe(90);
  });

  it("nothing starts while a layer that is on has no values", async () => {
    await drawingWithOutlineOn();
    await app.chooseMaterial("Plywood");
    expect(get(app.buttons).canStart).toBe(true);

    await app.setStock({ thickness: 6 });

    expect(source()).toBe("missing");
    // It does not keep the values of another thickness.
    expect(layer().cut.power_percent).toBe(10);
    expect(get(app.buttons)).toMatchObject({ canStart: false, startNeeds: expect.stringContaining("marked red") });
    await app.askStart();
    expect(get(app.confirming)).toBeNull();
  });

  it("own values stay, until they are saved into the material", async () => {
    await drawingWithOutlineOn();
    await app.updateLayer(1, { cut: { ...outlineOn, power_percent: 55, own: true } });
    await app.chooseMaterial("Plywood");
    expect([source(), layer().cut.power_percent]).toEqual(["own", 55]);

    await app.keepInMaterial(layer());

    const sent = server.sent.at(-1) as { type: string; materials: (typeof plywood)[] };
    expect(sent.type).toBe("SetMaterials");
    expect(sent.materials[0].rows).toEqual([cut(90, 4), { ...cut(55, 3), kerf: 0, feed: 600, passes: 1 }]);
    server.emit({ ...ready, materials: sent.materials });
    expect(source()).toBe("material");
  });

  it("a layer that is imported gets the values as a part of the import", async () => {
    await app.chooseMaterial("Plywood");
    core.cut = { ...core.cut, power_percent: 10 };
    // The layer of this small core is there always; an empty document makes it new.
    app.document.update((state) => ({ ...state!, layers: [] }));

    await app.importSvg("<svg>square</svg>");

    expect(last("doc.set_stock")?.args).toMatchObject({ amend: true, layers: [{ id: 1, cut: { power_percent: 80 } }] });
  });

  it("the first shape of an empty project gets a layer with the values", async () => {
    await app.chooseMaterial("Plywood");
    core.cut = { ...core.cut, power_percent: 10 };
    app.document.update((state) => ({ ...state!, layers: [] }));

    app.activeLayer.set(null);
    await app.addShape("rectangle", 0, 0, 10, 10);

    expect(last("doc.set_stock")?.args).toMatchObject({ amend: true, layers: [{ id: 1, cut: { power_percent: 80 } }] });
    expect(core.calls.at(-1)?.command).toBe("doc.add_shape");
  });

  it("a material that was changed elsewhere, or is not here, leaves the values of the project", async () => {
    await drawingWithOutlineOn();
    await app.chooseMaterial("Plywood");
    server.emit({ ...ready, materials: [{ ...plywood, rows: [cut(70, 3)] }] });
    expect([source(), layer().cut.power_percent, get(app.buttons).canStart]).toEqual(["changed", 80, true]);
    await app.setStock();
    expect([source(), layer().cut.power_percent]).toEqual(["material", 70]);

    server.emit({ ...ready, materials: [] });
    expect([source(), layer().cut.power_percent]).toEqual(["free", 70]);
  });

  it("a material with another name stays chosen", async () => {
    await app.chooseMaterial("Plywood");
    await app.saveMaterials([{ ...plywood, name: "Birch" }], "Birch");
    expect(server.sent.at(-1)).toEqual({ type: "SetMaterials", materials: [{ ...plywood, name: "Birch" }] });
    expect(get(app.document)?.stock.cut.material).toBe("Birch");
  });
});

describe("the nesting", () => {
  /** A core whose nesting answers when it is told to. */
  function solver() {
    const asked: { args: unknown; answer: (value: unknown) => void }[] = [];
    let cancels = 0;
    setTransport((command, args, binary) => {
      if (command === "nest.lay_out") return new Promise((resolve) => asked.push({ args, answer: resolve }));
      if (command === "nest.cancel") return Promise.resolve(void cancels++);
      return core.answer(command, args, binary);
    });
    return { asked, cancels: () => cancels };
  }

  it("lays out what is selected, and otherwise everything", async () => {
    await drawingWithOutlineOn();
    const { asked } = solver();
    app.selection.set([]);
    const work = app.layOut();
    expect(asked[0].args).toMatchObject({ ids: get(app.document)!.order, along: "x", width: 300, length: null, pieces: 1 });
    expect(get(app.nestingRun)).not.toBeNull();
    // One at a time.
    await app.layOut();
    expect(asked).toHaveLength(1);

    core.revision++;
    asked[0].answer({ ...core.change(), length: 123.4, width: 50 });
    await work;
    expect(get(app.nestingRun)).toBeNull();
    expect(get(app.usedSize)).toEqual([123.4, 50]);
    // It is the size of that layout only.
    await app.undo();
    expect(get(app.usedSize)).toBeNull();
  });

  it("says why there is no layout, and selects the part that is to blame", async () => {
    await drawingWithOutlineOn();
    const { asked } = solver();
    const work = app.layOut();
    asked[0].answer({ refused: { text: "A part is wider than the material. It is selected now.", detail: null, ids: [2] } });
    await work;
    expect(get(app.notice)).toContain("wider");
    expect(get(app.selection)).toEqual([2]);
  });

  it("a cancel does not wait for the solver, and the late end leaves the next one running", async () => {
    await drawingWithOutlineOn();
    const { asked, cancels } = solver();
    const first = app.layOut();
    app.cancelNesting();
    expect(get(app.nestingRun)).toBeNull();
    expect(cancels()).toBe(1);
    const second = app.layOut();
    asked[0].answer({ cancelled: true });
    await first;
    expect(get(app.nestingRun)).not.toBeNull();
    expect(get(app.notice)).toBeNull();
    asked[1].answer({ cancelled: true });
    await second;
  });
});
