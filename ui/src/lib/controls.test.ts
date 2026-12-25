import { describe, expect, it } from "vitest";
import { DEFAULT_MACHINE } from "./settings";
import { controls } from "./controls";
import type { Connection, Job, Snapshot } from "./protocol";

const connected: Connection = { type: "Connected", port: "fake:laser", version: "1.5C" };

function snapshot(connection: Connection, state: string | null, job: Job = { type: "None" }, origin_set = true): Snapshot {
  const status = state === null ? null : { state, position: null, work_position: null, probe: false };
  return { connection, status, job, origin_set, z_set: false, alarm: null, feed_percent: 100, power_percent: 100, time: null, broken: null, laid: null, homing_allowed: false, ...DEFAULT_MACHINE };
}

const running = (paused = false): Job => ({ type: "Running", acked: 1, total: 10, paused });

describe("Start", () => {
  const ready = (s: Snapshot) => controls(s, true).canStart;

  it("is possible only for a connected machine that is idle, with a job that is ready and no job running", () => {
    expect(ready(snapshot(connected, "Idle", { type: "Loaded", lines: 5 }))).toBe(true);
    // After a job that has ended the same job may be cut again.
    for (const job of [{ type: "Finished" }, { type: "Stopped" }, { type: "Failed", reason: "x" }] as Job[]) {
      expect(ready(snapshot(connected, "Idle", job))).toBe(true);
    }
  });

  it("is never possible in any other state of the machine", () => {
    for (const state of ["Run", "Hold", "Alarm", "Door", "Jog", "Home"]) {
      expect(ready(snapshot(connected, state))).toBe(false);
    }
    expect(ready(snapshot(connected, null))).toBe(false);
  });

  it("is not possible without a connection", () => {
    expect(ready(snapshot({ type: "Disconnected" }, null))).toBe(false);
    expect(ready(snapshot({ type: "Lost", reason: "x" }, null))).toBe(false);
  });

  it("is not possible while a job runs, even if the machine says it is idle for a moment", () => {
    expect(ready(snapshot(connected, "Idle", running()))).toBe(false);
    expect(ready(snapshot(connected, "Idle", running(true)))).toBe(false);
  });

  it("needs a layer to cut, and says so", () => {
    const idle = snapshot(connected, "Idle");

    expect(controls(idle, true).canStart).toBe(true);
    expect(controls(idle, false).canStart).toBe(false);
    expect(controls(idle, false).startNeeds).toBe("Switch on a layer with valid values.");
  });
});

describe("Going on with a job that was broken off", () => {
  const broken = { at: 5, ended: 6, length: 20, x: 1, y: 2, chosen: true, tool: null, same_tool: true };
  const can = (patch: Partial<Snapshot>, state = "Idle") => controls({ ...snapshot(connected, state), broken, ...patch }, false).canGoOn;

  it("needs a place, a machine that is idle and nothing of the drawing", () => {
    expect(can({})).toBe(true);
    expect(can({ broken: null })).toBe(false);
    expect(can({ broken: { ...broken, chosen: false } })).toBe(false);
    expect(can({ connection: { type: "Disconnected" } })).toBe(false);
    expect(can({ job: running() })).toBe(false);
    expect(can({}, "Alarm")).toBe(false);
  });

  it("needs the zero of Z of another tool than the one that was in", () => {
    const mill = { abilities: { ...DEFAULT_MACHINE.abilities, z: true } };
    expect(can(mill)).toBe(true);
    expect(can({ ...mill, broken: { ...broken, same_tool: false } })).toBe(false);
    // It was set for the tool of another place.
    expect(can({ ...mill, broken: { ...broken, same_tool: false }, z_set: true })).toBe(false);
  });
});

describe("Pause, Resume and Stop", () => {
  it("pause only a running job, resume only a paused one", () => {
    const run = controls(snapshot(connected, "Run", running()), true);
    expect([run.canPause, run.canResume]).toEqual([true, false]);

    const held = controls(snapshot(connected, "Hold", running(true)), true);
    expect([held.canPause, held.canResume]).toEqual([false, true]);

    const none = controls(snapshot(connected, "Idle"), true);
    expect([none.canPause, none.canResume]).toEqual([false, false]);
  });

  it("a machine works unless it surely stands", () => {
    const working = (state: string | null, job?: Snapshot["job"]) => controls(snapshot(connected, state, job), true).working;
    expect([working("Idle"), working("Alarm")]).toEqual([false, false]);
    expect([working("Jog"), working("Home"), working("Run"), working("Hold"), working("Door"), working(null)]).toEqual(Array(6).fill(true));
    expect([working("Idle", running(false)), working("Idle", running(true))]).toEqual([true, true]);
    expect(controls(snapshot({ type: "Disconnected" }, null), true).working).toBe(false);
  });

  it("Stop is possible whenever the machine is connected, and in no other case", () => {
    expect(controls(snapshot(connected, "Idle"), false).canStop).toBe(true);
    expect(controls(snapshot(connected, "Alarm"), false).canStop).toBe(true);
    expect(controls(snapshot(connected, "Run", running(true)), true).canStop).toBe(true);
    expect(controls(snapshot({ type: "Disconnected" }, null), true).canStop).toBe(false);
    expect(controls(snapshot({ type: "Lost", reason: "x" }, null), true).canStop).toBe(false);
  });
});

describe("Unlock", () => {
  it("is offered for an alarm and for the door state, and not while a job runs", () => {
    expect(controls(snapshot(connected, "Alarm"), false).canUnlock).toBe(true);
    expect(controls(snapshot(connected, "Door"), false).canUnlock).toBe(true);
    expect(controls(snapshot(connected, "Idle"), false).canUnlock).toBe(false);
    expect(controls(snapshot(connected, "Alarm", running()), false).canUnlock).toBe(false);
    expect(controls(snapshot({ type: "Disconnected" }, null), false).canUnlock).toBe(false);
  });
});

describe("Connect and Disconnect", () => {
  it("connects when there is no connection or it was lost, and disconnects when there is none running", () => {
    expect(controls(snapshot({ type: "Disconnected" }, null), false).canConnect).toBe(true);
    expect(controls(snapshot({ type: "Lost", reason: "x" }, null), false).canConnect).toBe(true);
    expect(controls(snapshot(connected, "Idle"), false).canConnect).toBe(false);
    expect(controls(snapshot(connected, "Idle"), false).canDisconnect).toBe(true);
    expect(controls(snapshot(connected, "Run", running()), false).canDisconnect).toBe(false);
  });
});

describe("the origin", () => {
  it("must be set in this connection before Start is possible", () => {
    const loaded: Job = { type: "Loaded", lines: 5 };
    expect(controls(snapshot(connected, "Idle", loaded, false), true).canStart).toBe(false);
    expect(controls(snapshot(connected, "Idle", loaded, true), true).canStart).toBe(true);
    // Start says what it waits for, so that a dead Start button is not a riddle.
    const needs = (s: Snapshot) => controls(s, true).startNeeds;
    expect(needs(snapshot(connected, "Idle", loaded, false))).toBe("Set the origin to start.");
    expect(needs(snapshot(connected, "Alarm", loaded, true))).toBe("The machine must be idle to start.");
    expect(needs(snapshot(connected, "Idle", loaded, true))).toBeNull();
  });

  it("can be set only on a connected machine that is idle, with no job running", () => {
    const can = (s: Snapshot) => controls(s, false).canSetOrigin;
    expect(can(snapshot(connected, "Idle", { type: "None" }, false))).toBe(true);
    // Again too, to move it.
    expect(can(snapshot(connected, "Idle"))).toBe(true);
    for (const state of ["Run", "Hold", "Alarm", "Door", "Jog"]) {
      expect(can(snapshot(connected, state))).toBe(false);
    }
    expect(can(snapshot(connected, "Idle", running()))).toBe(false);
    expect(can(snapshot({ type: "Disconnected" }, null))).toBe(false);
  });
});

describe("homing", () => {
  const can = (s: Snapshot) => controls(s, false).canHome;
  const allowed = (state: string | null, job?: Job): Snapshot => ({ ...snapshot(connected, state, job), homing_allowed: true });

  it("is never offered for a machine whose configuration does not allow it", () => {
    for (const state of ["Idle", "Alarm"]) expect(can(snapshot(connected, state))).toBe(false);
  });

  it("is offered for an allowed machine that is idle or in alarm, with no job running", () => {
    expect(can(allowed("Idle"))).toBe(true);
    expect(can(allowed("Alarm"))).toBe(true);
    for (const state of ["Run", "Hold", "Door", "Jog", "Home"]) expect(can(allowed(state))).toBe(false);
    expect(can(allowed("Idle", running()))).toBe(false);
    expect(can({ ...allowed(null), connection: { type: "Disconnected" } })).toBe(false);
  });
});

describe("jogging and the way to the origin", () => {
  it("is possible on a connected machine that is idle or jogs already, with no job running", () => {
    const can = (s: Snapshot) => controls(s, false).canJog;
    expect(can(snapshot(connected, "Idle", { type: "None" }, false))).toBe(true);
    expect(can(snapshot(connected, "Jog"))).toBe(true);
    for (const state of ["Run", "Hold", "Alarm", "Door", "Home"]) expect(can(snapshot(connected, state))).toBe(false);
    expect(can(snapshot(connected, "Idle", running()))).toBe(false);
    expect(can(snapshot({ type: "Disconnected" }, null))).toBe(false);
  });

  it("goes to the origin only when there is one, from a machine that is idle", () => {
    const can = (s: Snapshot) => controls(s, false).canGoToOrigin;
    expect(can(snapshot(connected, "Idle"))).toBe(true);
    expect(can(snapshot(connected, "Idle", { type: "None" }, false))).toBe(false);
    expect(can(snapshot(connected, "Jog"))).toBe(false);
    expect(can(snapshot(connected, "Idle", running()))).toBe(false);
  });
});

describe("a plotter, whose origin is set and whose head is moved on its panel", () => {
  const plotter = (state: string | null, job: Job = { type: "Loaded", lines: 5 }): Snapshot => ({
    ...snapshot({ type: "Connected", port: "fake:plotter", version: null }, state, job, false),
    settings: { ...DEFAULT_MACHINE.settings, name: "Plotter", kind: "hpgl-plotter" },
    abilities: { jog: false, origin: false, unlock: false, z: false, feed: false, power: false },
  });

  it("starts without an origin of the application and is never asked for one", () => {
    const buttons = controls(plotter("Idle"), true);
    expect(buttons.canStart).toBe(true);
    expect(buttons.startNeeds).toBeNull();
  });

  it("offers no jog, no origin, no unlock and no homing", () => {
    for (const state of ["Idle", "Alarm", "Door"]) {
      const buttons = controls({ ...plotter(state), homing_allowed: true }, true);
      expect([buttons.canJog, buttons.canSetOrigin, buttons.canGoToOrigin, buttons.canUnlock, buttons.canHome]).toEqual([false, false, false, false, false]);
    }
  });

  it("can be paused and stopped while it runs", () => {
    const buttons = controls(plotter("Run", running()), true);
    expect([buttons.canPause, buttons.canStop, buttons.canStart]).toEqual([true, true, false]);
  });
});

describe("a mill, which needs the zero of Z and changes its tool between two programs", () => {
  const mill = (job: Job = { type: "Loaded", lines: 5 }, z_set = true): Snapshot => ({
    ...snapshot({ type: "Connected", port: "fake:mill", version: "1.1h" }, "Idle", job),
    z_set,
    settings: { ...DEFAULT_MACHINE.settings, name: "Mill", kind: "grbl-mill" },
    abilities: { jog: true, origin: true, unlock: true, z: true, feed: true, power: false },
  });
  const change: Job = { type: "ToolChange", tool: 2, next: 2, parts: 2 };

  it("starts only when the zero of Z is set, and says so", () => {
    expect(controls(mill(), true).canStart).toBe(true);
    const buttons = controls(mill(undefined, false), true);
    expect(buttons.canStart).toBe(false);
    expect(buttons.startNeeds).toBe("Set the zero of Z to start.");
  });

  it("continues after a tool change only with the new zero of Z, and does not start anew", () => {
    expect(controls(mill(change, false), true).canContinue).toBe(false);
    const buttons = controls(mill(change), true);
    expect([buttons.canContinue, buttons.canStart, buttons.canStop, buttons.canZ]).toEqual([true, false, true, true]);
    expect(buttons.startNeeds).toBeNull();
    expect(controls(mill(), true).canContinue).toBe(false);
  });
});

describe("the list of machines", () => {
  it("changes only while no machine is connected", () => {
    expect(controls(snapshot({ type: "Disconnected" }, null), false).canChangeMachines).toBe(true);
    expect(controls(snapshot({ type: "Lost", reason: "x", fault: "LineBroken" }, null), false).canChangeMachines).toBe(true);
    expect(controls(snapshot(connected, "Idle"), false).canChangeMachines).toBe(false);
    expect(controls(snapshot(connected, "Run", running()), false).canChangeMachines).toBe(false);
  });
});
