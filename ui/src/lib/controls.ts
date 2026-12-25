// What the user may press. It is decided in one place, and from the state that the server
// reports, so that no button can start a machine that the server says is not ready.
import type { Snapshot } from "./protocol";

export interface Controls {
  canConnect: boolean;
  canDisconnect: boolean;
  canStart: boolean;
  /** What Start still waits for (a text for the user), or null. */
  startNeeds: string | null;
  canPause: boolean;
  canResume: boolean;
  canStop: boolean;
  /** Change the feed, and the power of the laser or the speed of the spindle, of the job that runs. */
  canAdjustFeed: boolean;
  canAdjustPower: boolean;
  /** A job is under way or the machine may be moving. False only when it surely stands. */
  working: boolean;
  /** Clear an alarm or the door state. */
  canUnlock: boolean;
  /** Make the place of the head the origin of the drawing. */
  canSetOrigin: boolean;
  /** Run the homing cycle, on a machine whose configuration allows it. */
  canHome: boolean;
  /** Move the head with the arrows. */
  canJog: boolean;
  canGoToOrigin: boolean;
  /** Send the raised head of a plotter to a mark of a printed sheet. */
  canAim: boolean;
  /** Move the tool up and down, set the zero of Z by hand or with the probe. */
  canZ: boolean;
  /** Run the next program of a mill, after its tool was changed and its zero of Z set. */
  canContinue: boolean;
  /** Go on with the job that was broken off, from the place that is chosen. */
  canGoOn: boolean;
  /** Change the settings of the machine: not while a job runs. */
  canSetSettings: boolean;
  /** Work with another machine, add one or remove one: only while none is connected. */
  canChangeMachines: boolean;
}

/**
 * `cutPossible` says that at least one layer is switched on and all such layers are valid, and `missing` that the
 * material has no values for one of them. `unselected` says that only selected objects are cut and none is. `marks` says that the marks of a printed sheet are still to be found.
 */
export function controls(snapshot: Snapshot, cutPossible: boolean, missing = false, marks = false, unselected = false): Controls {
  const connected = snapshot.connection.type === "Connected";
  const state = snapshot.status?.state ?? null;
  const running = snapshot.job.type === "Running";
  const paused = snapshot.job.type === "Running" && snapshot.job.paused;
  const able = snapshot.abilities;
  // A machine whose origin is set on its own panel is not asked for one.
  const origin = snapshot.origin_set || !able.origin;
  // A machine with Z needs its zero of this connection, as the origin.
  const zero = snapshot.z_set || !able.z;
  // A mill waits between two programs for its tool to be changed: that is no time to start anew.
  const changing = snapshot.job.type === "ToolChange";
  const broken = snapshot.broken;
  let startNeeds: string | null = null;
  if (!running && !changing) {
    if (!connected) startNeeds = "Connect the machine to start.";
    else if (unselected) startNeeds = "Select the objects to cut.";
    else if (missing) startNeeds = "Fill in the values of the layers that are marked red.";
    else if (!cutPossible) startNeeds = "Switch on a layer with valid values.";
    else if (state !== "Idle") startNeeds = "The machine must be idle to start.";
    else if (marks) startNeeds = "Find the marks of the printed sheet to start.";
    else if (!origin) startNeeds = "Set the origin to start.";
    else if (!zero) startNeeds = "Set the zero of Z to start.";
  }
  return {
    startNeeds,
    canConnect: !connected && !running,
    canDisconnect: connected && !running,
    // The origin of this connection: the machine remembers an old one, which may be anywhere.
    canStart: connected && state === "Idle" && !running && !changing && cutPossible && !missing && !marks && origin && zero,
    canPause: running && !paused,
    canResume: running && paused,
    // A plotter has nothing to stop but the sending of its job; the others may move, or have the laser on, without one.
    canAdjustFeed: able.feed && connected && running,
    canAdjustPower: able.power && connected && running,
    canStop: connected && (able.jog || running),
    working: connected && (running || changing || (state !== "Idle" && state !== "Alarm")),
    canUnlock: able.unlock && connected && !running && (state === "Alarm" || state === "Door"),
    canSetOrigin: able.origin && connected && state === "Idle" && !running,
    canHome: able.unlock && connected && !running && snapshot.homing_allowed && (state === "Idle" || state === "Alarm"),
    canJog: able.jog && connected && !running && (state === "Idle" || state === "Jog"),
    canZ: able.z && connected && !running && state === "Idle",
    canContinue: changing && connected && state === "Idle" && snapshot.z_set,
    // The zero of Z is that of the tool which was in when the job ended, or of the one that it was set for since.
    canGoOn: broken !== null && broken.chosen && connected && state === "Idle" && !running && !changing && (!able.z || broken.same_tool),
    canGoToOrigin: able.jog && connected && state === "Idle" && !running && snapshot.origin_set,
    canAim: snapshot.settings.kind === "hpgl-plotter" && connected && state === "Idle" && !running,
    canSetSettings: !running && !changing,
    canChangeMachines: !connected && !running,
  };
}
