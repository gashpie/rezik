import { render } from "svelte/server";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import MachinePanel from "../components/MachinePanel.svelte";
import StatusBar from "../components/StatusBar.svelte";
import { reset, serverUp, snapshot } from "./app";
import { controls } from "./controls";
import { locale } from "./i18n";
import { jogNeeds, nextStep } from "./next";
import type { Abilities, Job, Kind, Snapshot } from "./protocol";
import { DEFAULT_MACHINE } from "./settings";

const ABILITIES: Record<Kind, Abilities> = {
  "grbl-laser": { jog: true, origin: true, unlock: true, z: false, feed: true, power: true },
  "grbl-mill": { jog: true, origin: true, unlock: true, z: true, feed: true, power: false },
  "hpgl-plotter": { jog: false, origin: false, unlock: false, z: false, feed: false, power: false },
};
const KINDS = Object.keys(ABILITIES) as Kind[];
const running = (paused: boolean): Job => ({ type: "Running", acked: 58, total: 100, paused });
const toolChange: Job = { type: "ToolChange", tool: 1, next: 2, parts: 2 };

function machine(kind: Kind, state = "Idle", patch: Partial<Snapshot> = {}): Snapshot {
  return {
    ...DEFAULT_MACHINE, settings: { ...DEFAULT_MACHINE.settings, kind }, abilities: ABILITIES[kind],
    connection: { type: "Connected", port: "fake", version: null }, status: { state, position: [1, 2, 3], work_position: [1, 2, 3], probe: false },
    job: { type: "Loaded", lines: 9 }, origin_set: true, z_set: true, alarm: null, feed_percent: 100, power_percent: 100, time: null, broken: null, laid: null, homing_allowed: false, ...patch,
  };
}
const next = (s: Snapshot, possible = true, port = "fake") => nextStep(s, controls(s, possible), port);

describe("the main button", () => {
  it("goes from the connection to the start on every kind of machine", () => {
    for (const kind of KINDS) {
      const away = machine(kind, "Idle", { connection: { type: "Disconnected" }, status: null });
      expect(next(away)).toEqual({ step: "connect", enabled: true, needs: null });
      expect(next(away, true, "")).toMatchObject({ step: "connect", enabled: false, needs: "Choose a port to connect." });
      expect(next(machine(kind), false)).toEqual({ step: "start", enabled: false, needs: "Switch on a layer with valid values." });
      expect(next(machine(kind))).toEqual({ step: "start", enabled: true, needs: null });
      expect(next(machine(kind, "Run", { job: running(false) }))).toMatchObject({ step: "pause", enabled: true });
      expect(next(machine(kind, "Hold", { job: running(true) }))).toMatchObject({ step: "resume", enabled: true });
      for (const job of [{ type: "Finished" }, { type: "Stopped" }, { type: "Failed", reason: "x" }] as Job[]) {
        expect(next(machine(kind, "Idle", { job }))).toMatchObject({ step: "start", enabled: true });
      }
    }
  });

  it("does not start before the origin and the zero of Z are set, nor from an alarm, and says why", () => {
    expect(next(machine("grbl-laser", "Idle", { origin_set: false }))).toEqual({ step: "start", enabled: false, needs: "Set the origin to start." });
    expect(next(machine("grbl-mill", "Idle", { z_set: false }))).toEqual({ step: "start", enabled: false, needs: "Set the zero of Z to start." });
    expect(next(machine("grbl-laser", "Alarm"))).toEqual({ step: "start", enabled: false, needs: "The machine must be idle to start." });
  });

  it("goes on after a change of the tool only with its zero of Z", () => {
    expect(next(machine("grbl-mill", "Idle", { job: toolChange, z_set: false }))).toEqual({ step: "continue", enabled: false, needs: "Set the zero of Z to continue." });
    expect(next(machine("grbl-mill", "Idle", { job: toolChange }))).toEqual({ step: "continue", enabled: true, needs: null });
  });
});

it("the arrows say why they do not move the head", () => {
  const needs = (s: Snapshot) => jogNeeds(s, controls(s, true));
  expect(needs(machine("grbl-laser"))).toBeNull();
  expect(needs(machine("grbl-laser", "Hold", { job: running(true) }))).toMatch(/paused job/);
  expect(needs(machine("grbl-laser", "Run", { job: running(false) }))).toMatch(/job ends/);
  expect(needs(machine("grbl-laser", "Alarm"))).toMatch(/unlocked/);
  expect(needs(machine("grbl-laser", "Home"))).toMatch(/moving/);
});

describe("the window", () => {
  beforeEach(() => {
    reset();
    locale.set("en");
    serverUp.set(true);
  });
  afterEach(reset);
  const show = (s: Snapshot) => {
    snapshot.set(s);
    const panel = render(MachinePanel).body;
    const has = (name: string) => panel.includes(`data-test="${name}"`);
    return { panel, has, canStop: !/<button[^>]*data-test="stop"[^>]*disabled/.test(render(StatusBar).body) };
  };

  it("can be stopped in every state of a connected machine, a plotter only in a job, and has one main button", () => {
    const states: [string, Partial<Snapshot>][] = [
      ["Idle", {}], ["Run", { job: running(false) }], ["Hold", { job: running(true) }], ["Alarm", { alarm: 1 }], ["Idle", { job: { type: "Finished" } }], ["Idle", { job: { type: "Stopped" } }],
    ];
    for (const kind of KINDS) {
      for (const [state, patch] of states) {
        const { panel, canStop } = show(machine(kind, state, patch));
        expect(canStop, `${kind} ${state}`).toBe(kind !== "hpgl-plotter" || patch.job?.type === "Running");
        expect(panel.match(/class="main /g), `${kind} ${state}`).toHaveLength(1);
      }
      expect(show(machine(kind, "Idle", { connection: { type: "Disconnected" }, status: null })).canStop).toBe(false);
    }
  });

  it("has a quiet Stop only while the machine stands", () => {
    const quiet = (s: Snapshot) => {
      snapshot.set(s);
      return /<button[^>]*data-test="stop"[^>]*class="[^"]*quiet/.test(render(StatusBar).body);
    };
    expect([quiet(machine("grbl-mill")), quiet(machine("grbl-mill", "Alarm"))]).toEqual([true, true]);
    expect([quiet(machine("grbl-mill", "Jog")), quiet(machine("grbl-mill", "Run", { job: running(false) }))]).toEqual([false, false]);
    // The mill stands, but Stop would end the job.
    expect(quiet(machine("grbl-mill", "Idle", { job: toolChange }))).toBe(false);
  });

  it("changes the feed and the power only of a job that runs, as far as the machine can", () => {
    const rows = (kind: Kind, patch: Partial<Snapshot> = {}) => {
      const { has } = show(machine(kind, "Run", { job: running(false), ...patch }));
      return [has("feed"), has("power")];
    };
    expect(KINDS.map((kind) => rows(kind))).toEqual([[true, true], [true, false], [false, false]]);
    expect(rows("grbl-mill", { abilities: { ...ABILITIES["grbl-mill"], power: true } })).toEqual([true, true]);
    expect(rows("grbl-laser", { job: { type: "Finished" } })).toEqual([false, false]);
    const { panel } = show(machine("grbl-laser", "Run", { job: running(false), feed_percent: 200, power_percent: 90 }));
    expect(panel).toMatch(/data-test="feed-more"[^>]*disabled/);
    expect(panel).not.toMatch(/data-test="power-(more|less|reset)"[^>]*disabled/);
  });

  it("offers each machine only what it can do", () => {
    const plotter = show(machine("hpgl-plotter"));
    expect(["jog", "origin", "zero-z"].filter(plotter.has)).toEqual([]);
    expect(plotter.has("panel-note")).toBe(true);
    const laser = show(machine("grbl-laser"));
    expect([laser.has("jog"), laser.has("origin"), laser.has("zero-z")]).toEqual([true, true, false]);
    expect(show(machine("grbl-mill")).has("zero-z")).toBe(true);
  });

  it("asks for the zero of Z and never for the origin while the tool is changed", () => {
    const { has } = show(machine("grbl-mill", "Idle", { job: toolChange, z_set: false }));
    expect([has("tool-change"), has("zero-z"), has("jog"), has("origin"), has("outline")]).toEqual([true, true, true, false, false]);
  });

  it("offers to go on with a broken job, also before the machine is connected, but not while one runs", () => {
    const broken = { at: 5, ended: 6, length: 20, x: 1, y: 2, chosen: true, tool: null, same_tool: true };
    const { panel, has } = show(machine("grbl-laser", "Idle", { broken, job: { type: "Stopped" } }));
    expect(panel).toContain("25 %");
    // Only after the user has said that the origin holds.
    expect(panel).toMatch(/data-test="go-on"[^>]*disabled/);
    expect(has("place-ended")).toBe(true);
    expect(show(machine("grbl-laser", "Idle", { broken, connection: { type: "Disconnected" }, status: null })).has("broken")).toBe(true);
    expect(show(machine("grbl-laser", "Run", { broken, job: running(false) })).has("broken")).toBe(false);
    const plotter = show(machine("hpgl-plotter", "Idle", { broken: { ...broken, chosen: false } }));
    expect([plotter.has("place-needed"), plotter.has("place-ended")]).toEqual([true, false]);
    expect(show(machine("grbl-mill", "Idle", { broken: { ...broken, tool: 2, same_tool: false } })).panel).toMatch(/needs the tool.*2.*set its zero of Z/s);
  });

  it("explains a lost machine, and warns of the spindle of a mill", () => {
    const lost = { connection: { type: "Lost", reason: "end of line", fault: "LineBroken" }, status: null } as const;
    const { panel, has, canStop } = show(machine("grbl-mill", "", lost));
    expect(panel).toMatch(/cable was pulled out.*spindle may still turn/s);
    expect([has("lost-detail"), has("connect"), has("port"), canStop]).toEqual([true, true, true, false]);
  });

  it("offers another computer while no server answers", () => {
    snapshot.set(machine("grbl-laser"));
    serverUp.set(false);
    const { body } = render(MachinePanel);
    expect(body).toMatch(/data-test="server-down"/);
    expect(body).toMatch(/data-test="server"/);
  });
});
