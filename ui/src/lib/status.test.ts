import { describe, expect, it } from "vitest";
import type { Snapshot } from "./protocol";
import { DEFAULT_MACHINE } from "./settings";
import { duration, statusOf } from "./status";

const able = { jog: true, origin: true, unlock: true, z: false, feed: true, power: true };
const base: Snapshot = {
  connection: { type: "Connected", port: "fake", version: null }, job: { type: "None" }, origin_set: false, z_set: false, alarm: null, feed_percent: 100, power_percent: 100, time: null, broken: null, laid: null, homing_allowed: false,
  ...DEFAULT_MACHINE, abilities: able,
  status: { state: "Idle", position: [1, 2, 3], work_position: [10, 20, 30], probe: false },
};
const state = (name: string, patch: Partial<Snapshot> = {}) => statusOf({ ...base, status: { ...base.status!, state: name }, ...patch }, true);

describe("the bar of the machine", () => {
  it("counts from the origin once it is set, and shows Z only for a machine with Z", () => {
    expect(statusOf(base, true)).toEqual({ text: "Idle", lamp: "ready", fromOrigin: false, axes: [{ name: "X", value: 1 }, { name: "Y", value: 2 }] });
    const mill = statusOf({ ...base, origin_set: true, abilities: { ...able, z: true } }, true);
    expect(mill.fromOrigin).toBe(true);
    expect(mill.axes?.map(({ value }) => value)).toEqual([10, 20, 30]);
  });

  it("shows no position of a plotter, which cannot be asked", () => {
    expect(statusOf({ ...base, abilities: { jog: false, origin: false, unlock: false, z: false, feed: false, power: false } }, true).axes).toBeNull();
  });

  it("says each state with its lamp", () => {
    expect([state("Run").lamp, state("Alarm").lamp, state("Door").lamp]).toEqual(["busy", "bad", "bad"]);
    const running = { type: "Running", acked: 1, total: 9, paused: true } as const;
    expect(state("Hold", { job: running })).toMatchObject({ text: "Paused", lamp: "wait" });
    expect(state("Idle", { job: { type: "ToolChange", tool: 2, next: 2, parts: 2 } })).toMatchObject({ text: "Change the tool", lamp: "wait" });
    // An alarm is more than the job that it broke.
    expect(state("Alarm", { job: running })).toMatchObject({ text: "Alarm", lamp: "bad" });
    expect(statusOf({ ...base, connection: { type: "Disconnected" } }, true)).toMatchObject({ text: "Not connected", lamp: "off", axes: null });
    expect(statusOf({ ...base, connection: { type: "Lost", reason: "", fault: "LineBroken" } }, true)).toMatchObject({ lamp: "bad", axes: null });
    expect(statusOf(base, false)).toMatchObject({ text: "No server", lamp: "bad", axes: null });
  });
});

it("says a time in the units that matter", () => {
  expect([0, 59.6, 151, 3600, 7384].map(duration)).toEqual(["0 s", "1 min 0 s", "2 min 31 s", "1 h 0 min", "2 h 3 min"]);
});
