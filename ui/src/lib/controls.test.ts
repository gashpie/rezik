import { describe, expect, it } from "vitest";
import { DEFAULT_MACHINE } from "./settings";
import { controls } from "./controls";
import type { Connection, Job, Snapshot } from "./protocol";

const connected: Connection = { type: "Connected", port: "fake:laser", version: "1.5C" };

function snapshot(connection: Connection, state: string | null, job: Job = { type: "None" }, origin_set = true): Snapshot {
  const status = state === null ? null : { state, position: null, work_position: null, probe: false };
  return { connection, status, job, origin_set, z_set: false, alarm: null, homing_allowed: false, ...DEFAULT_MACHINE };
}

const running = (paused = false): Job => ({ type: "Running", acked: 1, total: 10, paused });

describe("Start", () => {
  const ready = (s: Snapshot) => controls(s, true, true).canStart;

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

  it("needs a job that was prepared from what is on the screen, and a layer to cut", () => {
    const idle = snapshot(connected, "Idle");

    expect(controls(idle, false, true).canStart).toBe(false);
    expect(controls(idle, true, false).canStart).toBe(false);
  });
});

describe("Pause, Resume and Stop", () => {
  it("pause only a running job, resume only a paused one", () => {
    const run = controls(snapshot(connected, "Run", running()), true, true);
    expect([run.canPause, run.canResume]).toEqual([true, false]);

    const held = controls(snapshot(connected, "Hold", running(true)), true, true);
    expect([held.canPause, held.canResume]).toEqual([false, true]);

    const none = controls(snapshot(connected, "Idle"), true, true);
    expect([none.canPause, none.canResume]).toEqual([false, false]);
  });

  it("Stop is possible whenever the machine is connected, and in no other case", () => {
    expect(controls(snapshot(connected, "Idle"), false, false).canStop).toBe(true);
    expect(controls(snapshot(connected, "Alarm"), false, false).canStop).toBe(true);
    expect(controls(snapshot(connected, "Run", running(true)), true, true).canStop).toBe(true);
    expect(controls(snapshot({ type: "Disconnected" }, null), true, true).canStop).toBe(false);
    expect(controls(snapshot({ type: "Lost", reason: "x" }, null), true, true).canStop).toBe(false);
  });
});

describe("Unlock", () => {
  it("is offered for an alarm and for the door state, and not while a job runs", () => {
    expect(controls(snapshot(connected, "Alarm"), false, false).canUnlock).toBe(true);
    expect(controls(snapshot(connected, "Door"), false, false).canUnlock).toBe(true);
    expect(controls(snapshot(connected, "Idle"), false, false).canUnlock).toBe(false);
    expect(controls(snapshot(connected, "Alarm", running()), false, false).canUnlock).toBe(false);
    expect(controls(snapshot({ type: "Disconnected" }, null), false, false).canUnlock).toBe(false);
  });
});

describe("Connect, Disconnect and Prepare", () => {
  it("connects when there is no connection or it was lost, and disconnects when there is none running", () => {
    expect(controls(snapshot({ type: "Disconnected" }, null), false, false).canConnect).toBe(true);
    expect(controls(snapshot({ type: "Lost", reason: "x" }, null), false, false).canConnect).toBe(true);
    expect(controls(snapshot(connected, "Idle"), false, false).canConnect).toBe(false);
    expect(controls(snapshot(connected, "Idle"), false, false).canDisconnect).toBe(true);
    expect(controls(snapshot(connected, "Run", running()), false, false).canDisconnect).toBe(false);
  });

  it("prepares a job when there is something to cut and no job runs, connected or not", () => {
    expect(controls(snapshot({ type: "Disconnected" }, null), false, true).canPrepare).toBe(true);
    expect(controls(snapshot({ type: "Disconnected" }, null), false, false).canPrepare).toBe(false);
    expect(controls(snapshot(connected, "Run", running()), false, true).canPrepare).toBe(false);
  });
});

describe("the origin", () => {
  it("must be set in this connection before Start is possible", () => {
    const loaded: Job = { type: "Loaded", lines: 5 };
    expect(controls(snapshot(connected, "Idle", loaded, false), true, true).canStart).toBe(false);
    expect(controls(snapshot(connected, "Idle", loaded, true), true, true).canStart).toBe(true);
    // A prepared job says what it waits for, so that a dead Start button is not a riddle.
    const needs = (s: Snapshot) => controls(s, true, true).startNeeds;
    expect(needs(snapshot(connected, "Idle", loaded, false))).toBe("Set the origin to start.");
    expect(needs(snapshot(connected, "Alarm", loaded, true))).toBe("The machine must be idle to start.");
    expect(needs(snapshot(connected, "Idle", loaded, true))).toBeNull();
    expect(controls(snapshot(connected, "Idle", loaded, false), false, true).startNeeds).toBeNull();
  });

  it("can be set only on a connected machine that is idle, with no job running", () => {
    const can = (s: Snapshot) => controls(s, false, false).canSetOrigin;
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
  const can = (s: Snapshot) => controls(s, false, false).canHome;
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
    const can = (s: Snapshot) => controls(s, false, false).canJog;
    expect(can(snapshot(connected, "Idle", { type: "None" }, false))).toBe(true);
    expect(can(snapshot(connected, "Jog"))).toBe(true);
    for (const state of ["Run", "Hold", "Alarm", "Door", "Home"]) expect(can(snapshot(connected, state))).toBe(false);
    expect(can(snapshot(connected, "Idle", running()))).toBe(false);
    expect(can(snapshot({ type: "Disconnected" }, null))).toBe(false);
  });

  it("goes to the origin only when there is one, from a machine that is idle", () => {
    const can = (s: Snapshot) => controls(s, false, false).canGoToOrigin;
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
    abilities: { jog: false, origin: false, unlock: false, z: false },
  });

  it("starts without an origin of the application and is never asked for one", () => {
    const buttons = controls(plotter("Idle"), true, true);
    expect(buttons.canStart).toBe(true);
    expect(buttons.startNeeds).toBeNull();
  });

  it("offers no jog, no origin, no unlock and no homing", () => {
    for (const state of ["Idle", "Alarm", "Door"]) {
      const buttons = controls({ ...plotter(state), homing_allowed: true }, true, true);
      expect([buttons.canJog, buttons.canSetOrigin, buttons.canGoToOrigin, buttons.canUnlock, buttons.canHome]).toEqual([false, false, false, false, false]);
    }
  });

  it("can be paused and stopped while it runs", () => {
    const buttons = controls(plotter("Run", running()), true, true);
    expect([buttons.canPause, buttons.canStop, buttons.canStart]).toEqual([true, true, false]);
  });
});

describe("a mill, which needs the zero of Z and changes its tool between two programs", () => {
  const mill = (job: Job = { type: "Loaded", lines: 5 }, z_set = true): Snapshot => ({
    ...snapshot({ type: "Connected", port: "fake:mill", version: "1.1h" }, "Idle", job),
    z_set,
    settings: { ...DEFAULT_MACHINE.settings, name: "Mill", kind: "grbl-mill" },
    abilities: { jog: true, origin: true, unlock: true, z: true },
  });
  const change: Job = { type: "ToolChange", tool: 2, next: 2, parts: 2 };

  it("starts only when the zero of Z is set, and says so", () => {
    expect(controls(mill(), true, true).canStart).toBe(true);
    const buttons = controls(mill(undefined, false), true, true);
    expect(buttons.canStart).toBe(false);
    expect(buttons.startNeeds).toBe("Set the zero of Z to start.");
  });

  it("continues after a tool change only with the new zero of Z, and does not start anew", () => {
    expect(controls(mill(change, false), true, true).canContinue).toBe(false);
    const buttons = controls(mill(change), true, true);
    expect([buttons.canContinue, buttons.canStart, buttons.canStop, buttons.canZ]).toEqual([true, false, true, true]);
    expect(buttons.startNeeds).toBeNull();
    expect(controls(mill(), true, true).canContinue).toBe(false);
  });
});

describe("the list of machines", () => {
  it("changes only while no machine is connected", () => {
    expect(controls(snapshot({ type: "Disconnected" }, null), false, false).canChangeMachines).toBe(true);
    expect(controls(snapshot({ type: "Lost", reason: "x", fault: "LineBroken" }, null), false, false).canChangeMachines).toBe(true);
    expect(controls(snapshot(connected, "Idle"), false, false).canChangeMachines).toBe(false);
    expect(controls(snapshot(connected, "Run", running()), false, false).canChangeMachines).toBe(false);
  });
});
