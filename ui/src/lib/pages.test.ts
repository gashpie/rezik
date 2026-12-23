import { render } from "svelte/server";
import { afterEach, describe, expect, it } from "vitest";
import Calibration from "../components/Calibration.svelte";
import Steps from "../components/Steps.svelte";
import Settings from "../components/Settings.svelte";
import { reset, serverUp, snapshot } from "./app";
import type { Kind } from "./protocol";
import { DEFAULT_MACHINE } from "./settings";

const nothing = () => {};
const machine = (kind: Kind, job: "None" | "Running" = "None") => {
  serverUp.set(true);
  snapshot.update((s) => ({
    ...s, ...DEFAULT_MACHINE, settings: { ...DEFAULT_MACHINE.settings, kind }, connection: { type: "Connected", port: "fake", version: null },
    job: job === "None" ? { type: job } : { type: job, acked: 1, total: 2, paused: false },
  }));
};
const names = (body: string) => [...body.matchAll(/data-test="([^"]+)"/g)].map(([, name]) => name);
const settings = (page: "machine" | "application" = "machine") => render(Settings, { props: { page, onclose: nothing, oncalibrate: nothing } }).body;

afterEach(reset);

describe("the settings", () => {
  it("have the fields of the kind of machine", () => {
    const own: Record<Kind, string[]> = {
      "grbl-laser": ["settings-power-max", "settings-jog-feed", "settings-homing"],
      "grbl-mill": ["settings-power-max", "settings-jog-feed", "settings-homing", "settings-spindle-control", "settings-probe", "settings-probe-plate", "settings-tools"],
      "hpgl-plotter": ["settings-speed", "settings-speed-control", "settings-tool-time", "settings-knife-offset", "settings-overcut", "settings-panel", "settings-feed-axis-y"],
    };
    const all = new Set(Object.values(own).flat());
    for (const kind of Object.keys(own) as Kind[]) {
      machine(kind);
      const shown = names(settings());
      expect([...all].filter((name) => shown.includes(name)).sort(), kind).toEqual([...own[kind]].sort());
      for (const name of ["name", "port", "baud", "scale-x", "scale-y", "swap-xy", "invert-x", "invert-y"]) expect(shown).toContain(`settings-${name}`);
    }
  });

  it("cannot be saved while a job runs", () => {
    machine("grbl-laser");
    const save = /<button[^>]*data-test="settings-save"[^>]*disabled/;
    expect(settings()).not.toMatch(save);
    machine("grbl-laser", "Running");
    expect(settings()).toMatch(save);
  });

  it("have a page of the application with the language", () => {
    expect(names(settings("application"))).toContain("language");
  });
});

it("the calibration asks each machine for what its pattern needs", () => {
  const shown = (kind: Kind) => {
    machine(kind);
    return names(render(Calibration, { props: { onclose: nothing } }).body);
  };
  const laser = shown("grbl-laser");
  expect([laser.includes("calibration-power"), laser.includes("jog"), laser.includes("feed-test")]).toEqual([true, true, false]);
  const plotter = shown("hpgl-plotter");
  expect([plotter.includes("calibration-power"), plotter.includes("jog"), plotter.includes("feed-test")]).toEqual([false, false, true]);
  const mill = shown("grbl-mill");
  expect([mill.includes("calibration-tool"), mill.includes("calibration-depth"), mill.includes("calibration-power")]).toEqual([true, true, false]);
});

it("a mill without a probe shows nothing of it, and its zero of Z is set by hand", () => {
  const shown = (probe: boolean) => {
    machine("grbl-mill");
    snapshot.update((s) => ({ ...s, abilities: { ...s.abilities, z: true }, settings: { ...s.settings, probe } }));
    return [names(render(Steps, { props: {} }).body), names(settings())].flat()
      .filter((name) => ["set-zero-z", "probe-z", "probe-pin", "settings-probe", "settings-probe-plate"].includes(name)).sort();
  };
  expect(shown(true)).toEqual(["probe-pin", "probe-z", "set-zero-z", "settings-probe", "settings-probe-plate"]);
  expect(shown(false)).toEqual(["set-zero-z", "settings-probe"]);
});
