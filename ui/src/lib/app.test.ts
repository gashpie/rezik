import { get } from "svelte/store";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import * as app from "./app";
import { setTransport } from "./core";
import type { ClientMessage, Snapshot } from "./protocol";
import type { Server } from "./server";

const idle: Snapshot = { connection: { type: "Disconnected" }, status: null, job: { type: "None" } };
const ready: Snapshot = {
  connection: { type: "Connected", port: "fake:laser", version: "1.5C" },
  status: { state: "Idle", position: null },
  job: { type: "None" },
};

class FakeServer implements Server {
  state: Snapshot = idle;
  sent: ClientMessage[] = [];
  uploads: Uint8Array[] = [];
  uploadError: string | null = null;
  ports = ["/dev/ttyUSB0", "fake:laser"];
  private stateListeners = new Set<(s: Snapshot) => void>();
  private errorListeners = new Set<(m: string) => void>();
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
  onError(listener: (m: string) => void) {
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
  fail(message: string) {
    this.errorListeners.forEach((l) => l(message));
  }
  drop() {
    this.closeListeners.forEach((l) => l());
  }
}

const SVG = "<svg>square</svg>";
const imported = {
  layers: [
    { id: "outline", paths: [{ points: [[5, 5], [15, 5], [15, 15], [5, 15]], closed: true }] },
    { id: "marks", paths: [{ points: [[1, 1], [2, 2]], closed: false }] },
  ],
};

let server: FakeServer;
let calls: { command: string; args: unknown; binary: boolean | undefined }[];

beforeEach(() => {
  server = new FakeServer();
  calls = [];
  setTransport(async (command, args, binary) => {
    calls.push({ command, args, binary });
    if (command === "svg.import") {
      if ((args as { svg: string }).svg === "bad") throw "the drawing is not an SVG";
      return imported;
    }
    if (command === "cam.plan") return new Uint8Array([7, 7, 7]).buffer;
    throw new Error(`unexpected ${command}`);
  });
  app.attach(server);
});

afterEach(() => {
  app.reset();
  setTransport(null);
});

/** A drawing is open and the layer outline is on. */
async function drawingWithOutlineOn() {
  await app.openSvg(SVG, "square.svg");
  app.setLayer("outline", { enabled: true });
}

describe("opening a drawing", () => {
  it("shows its layers, all switched off", async () => {
    await app.openSvg(SVG, "square.svg");

    expect(get(app.drawing)?.layers.map((l) => l.id)).toEqual(["outline", "marks"]);
    expect(get(app.settings).outline.enabled).toBe(false);
    expect(get(app.settings).marks.enabled).toBe(false);
    expect(get(app.cutPossible)).toBe(false);
    expect(calls).toEqual([{ command: "svg.import", args: { svg: SVG }, binary: false }]);
  });

  it("says so when the file is not a drawing, and keeps what was open", async () => {
    await app.openSvg(SVG, "square.svg");

    await app.openSvg("bad", "bad.svg");

    expect(get(app.notice)).toContain("not an SVG");
    expect(get(app.drawing)?.name).toBe("square.svg");
  });
});

describe("preparing the job", () => {
  it("sends the operations of the layers that are on to the planner and the bytes to the server", async () => {
    await drawingWithOutlineOn();
    app.setLayer("outline", { power_percent: 80, passes: 2 });

    await app.prepareJob();

    const plan = calls.find((c) => c.command === "cam.plan")!;
    expect(plan.binary).toBe(true);
    expect(plan.args).toEqual({
      svg: SVG,
      operations: [{ layer: "outline", operation: "cut", power_percent: 80, feed: 600, passes: 2 }],
    });
    expect(server.uploads).toEqual([new Uint8Array([7, 7, 7])]);
    expect(get(app.prepared)).toBe(true);
  });

  it("is refused when nothing would be cut or a value is not valid, and nothing is sent", async () => {
    await app.openSvg(SVG, "square.svg");
    await app.prepareJob();
    app.setLayer("outline", { enabled: true, power_percent: 150 });
    await app.prepareJob();

    expect(server.uploads).toEqual([]);
    expect(calls.some((c) => c.command === "cam.plan")).toBe(false);
    expect(get(app.prepared)).toBe(false);
  });

  it("is not done when the server refuses the toolpath, and the job stays not prepared", async () => {
    await drawingWithOutlineOn();
    server.uploadError = "not a toolpath";

    await app.prepareJob();

    expect(get(app.notice)).toContain("not a toolpath");
    expect(get(app.prepared)).toBe(false);
  });

  it("stops being prepared when the settings or the drawing change", async () => {
    await drawingWithOutlineOn();
    await app.prepareJob();
    expect(get(app.prepared)).toBe(true);

    app.setLayer("outline", { power_percent: 11 });
    expect(get(app.prepared)).toBe(false);

    await app.prepareJob();
    expect(get(app.prepared)).toBe(true);
    app.setLayer("marks", { enabled: true });
    expect(get(app.prepared)).toBe(false);

    await app.prepareJob();
    await app.openSvg(SVG, "again.svg");
    expect(get(app.prepared)).toBe(false);
  });
});

describe("Start", () => {
  async function readyToStart() {
    server.emit(ready);
    await drawingWithOutlineOn();
    await app.prepareJob();
  }

  it("is asked for first and sent only after the confirmation", async () => {
    await readyToStart();

    app.askStart();
    expect(get(app.confirming)).toBe(true);
    expect(server.sent).toEqual([]);

    app.confirmStart();
    expect(server.sent).toEqual([{ type: "Start" }]);
    expect(get(app.confirming)).toBe(false);
  });

  it("is not sent without being asked for, and the confirmation can be cancelled", async () => {
    await readyToStart();

    app.confirmStart();
    expect(server.sent).toEqual([]);

    app.askStart();
    app.cancelStart();
    app.confirmStart();
    expect(server.sent).toEqual([]);
  });

  it("is not asked for when the machine is not ready", async () => {
    await readyToStart();
    server.emit({ ...ready, status: { state: "Alarm", position: null } });

    app.askStart();

    expect(get(app.confirming)).toBe(false);
    expect(server.sent).toEqual([]);
  });

  it("is cancelled when the settings change or the machine leaves the idle state while it waits", async () => {
    await readyToStart();
    app.askStart();
    app.setLayer("outline", { power_percent: 99 });
    expect(get(app.confirming)).toBe(false);

    await app.prepareJob();
    app.askStart();
    server.emit({ ...ready, job: { type: "Loaded", lines: 9 }, status: { state: "Door", position: null } });
    expect(get(app.confirming)).toBe(false);
    app.confirmStart();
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
    server.emit({ ...ready, status: { state: "Alarm", position: null } });
    app.unlock();
    app.pause();
    app.resume();
    app.stop();
    expect(server.sent).toEqual([{ type: "Unlock" }, { type: "Stop" }]);

    server.sent = [];
    server.emit({ ...ready, job: { type: "Running", acked: 1, total: 9, paused: false }, status: { state: "Run", position: null } });
    app.pause();
    app.resume();
    app.unlock();
    expect(server.sent).toEqual([{ type: "Pause" }]);

    server.sent = [];
    server.emit({ ...ready, job: { type: "Running", acked: 1, total: 9, paused: true }, status: { state: "Hold", position: null } });
    app.pause();
    app.resume();
    expect(server.sent).toEqual([{ type: "Resume" }]);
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
    expect(get(app.notice)).toContain("server");
    expect(get(app.buttons).canStop).toBe(false);
  });
});

describe("a new connection to the server", () => {
  it("keeps the drawing and the settings", async () => {
    await drawingWithOutlineOn();
    const second = new FakeServer();

    app.attach(second);

    expect(get(app.drawing)?.name).toBe("square.svg");
    expect(get(app.settings).outline.enabled).toBe(true);
    expect(get(app.serverUp)).toBe(true);
    // And the old server is not listened to any more.
    server.fail("old");
    expect(get(app.notice)).toBe(null);
  });
});
