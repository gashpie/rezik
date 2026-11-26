// What the user may press. It is decided in one place, and from the state that the server
// reports, so that no button can start a machine that the server says is not ready.
import type { Snapshot } from "./protocol";

export interface Controls {
  canConnect: boolean;
  canDisconnect: boolean;
  /** Make the job from the drawing and send it to the server. */
  canPrepare: boolean;
  canStart: boolean;
  /** What a prepared job still waits for (a text for the user), or null. */
  startNeeds: string | null;
  canPause: boolean;
  canResume: boolean;
  canStop: boolean;
  /** Clear an alarm or the door state. */
  canUnlock: boolean;
  /** Make the place of the head the origin of the drawing. */
  canSetOrigin: boolean;
  /** Run the homing cycle, on a machine whose configuration allows it. */
  canHome: boolean;
  /** Move the head with the arrows. */
  canJog: boolean;
  canGoToOrigin: boolean;
  /** Change the settings of the machine: not while a job runs. */
  canSetSettings: boolean;
}

/**
 * `prepared` says that the job at the server is the one of the drawing and settings on the screen,
 * and `cutPossible` that at least one layer is switched on and all such layers are valid.
 */
export function controls(snapshot: Snapshot, prepared: boolean, cutPossible: boolean): Controls {
  const connected = snapshot.connection.type === "Connected";
  const state = snapshot.status?.state ?? null;
  const running = snapshot.job.type === "Running";
  const paused = snapshot.job.type === "Running" && snapshot.job.paused;
  let startNeeds: string | null = null;
  if (prepared && cutPossible && !running) {
    if (!connected) startNeeds = "Connect the machine to start.";
    else if (state !== "Idle") startNeeds = "The machine must be idle to start.";
    else if (!snapshot.origin_set) startNeeds = "Set the origin to start.";
  }
  return {
    startNeeds,
    canConnect: !connected && !running,
    canDisconnect: connected && !running,
    canPrepare: cutPossible && !running,
    // The origin of this connection: the machine remembers an old one, which may be anywhere.
    canStart: connected && state === "Idle" && !running && prepared && cutPossible && snapshot.origin_set,
    canPause: running && !paused,
    canResume: running && paused,
    canStop: connected,
    canUnlock: connected && !running && (state === "Alarm" || state === "Door"),
    canSetOrigin: connected && state === "Idle" && !running,
    canHome: connected && !running && snapshot.homing_allowed && (state === "Idle" || state === "Alarm"),
    canJog: connected && !running && (state === "Idle" || state === "Jog"),
    canGoToOrigin: connected && state === "Idle" && !running && snapshot.origin_set,
    canSetSettings: !running,
  };
}
