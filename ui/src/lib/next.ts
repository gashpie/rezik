// The one big button of the machine: what comes next in the state that the server reports, and why it cannot be yet.
import type { Controls } from "./controls";
import type { Kind, Snapshot } from "./protocol";

export type Step = "connect" | "prepare" | "start" | "pause" | "resume" | "continue";

export interface Next {
  step: Step;
  enabled: boolean;
  /** What it waits for (a text for the user), or null. */
  needs: string | null;
}

export function nextStep(snapshot: Snapshot, can: Controls, prepared: boolean, port: string): Next {
  const { connection, job } = snapshot;
  if (connection.type !== "Connected") {
    return { step: "connect", enabled: can.canConnect && port !== "", needs: can.canConnect && port === "" ? "Choose a port to connect." : null };
  }
  if (job.type === "Running") return job.paused ? { step: "resume", enabled: can.canResume, needs: null } : { step: "pause", enabled: can.canPause, needs: null };
  if (job.type === "ToolChange") return { step: "continue", enabled: can.canContinue, needs: can.canContinue ? null : "Set the zero of Z to continue." };
  if (prepared) return { step: "start", enabled: can.canStart, needs: can.startNeeds };
  return { step: "prepare", enabled: can.canPrepare, needs: can.canPrepare ? "The job has to be prepared for this drawing." : "Switch on a layer with valid values." };
}

/** Why the arrows do not move the head now (a text for the user), or null. */
export function jogNeeds(snapshot: Snapshot, can: Controls): string | null {
  if (can.canJog) return null;
  const { job, status } = snapshot;
  if (job.type === "Running") {
    return job.paused ? "A paused job holds its place. The head can be moved after the job ends, or after Stop." : "The head can be moved when the job ends.";
  }
  if (can.canUnlock) return "The head can be moved after the machine is unlocked.";
  return status === null ? "The machine has not said its state yet." : "The machine is moving.";
}

/** What the user is told before a machine is set to work. */
export const DANGERS: Record<Kind, string> = {
  "hpgl-plotter": "The plotter moves. Keep your hands away from the head.",
  "grbl-mill": "The spindle starts and the mill moves. Wear eye protection and keep your hands away from the spindle.",
  "grbl-laser": "The laser moves and switches on. Nobody may be near it without eye protection.",
};
