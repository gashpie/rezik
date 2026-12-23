// What the bar at the bottom says: the state of the machine and where its head is.
import type { Snapshot } from "./protocol";

export type Lamp = "ready" | "busy" | "wait" | "bad" | "off";

export interface Status {
  /** A text for the user. */
  text: string;
  lamp: Lamp;
  /** X, Y and Z of a machine with Z, or null when the machine does not say where it is. */
  axes: { name: string; value: number }[] | null;
  /** The axes count from the origin that was set, not from where the machine was switched on. */
  fromOrigin: boolean;
}

export function statusOf(snapshot: Snapshot, serverUp: boolean): Status {
  const { connection, status, job, abilities } = snapshot;
  const none = { axes: null, fromOrigin: false };
  if (!serverUp) return { text: "No server", lamp: "bad", ...none };
  if (connection.type === "Lost") return { text: "The machine is lost", lamp: "bad", ...none };
  if (connection.type !== "Connected") return { text: "Not connected", lamp: "off", ...none };
  const fromOrigin = snapshot.origin_set && status?.work_position != null;
  const at = fromOrigin ? status!.work_position : (status?.position ?? null);
  const names = abilities.z ? ["X", "Y", "Z"] : ["X", "Y"];
  const axes = !abilities.jog || at === null ? null : names.map((name, k) => ({ name, value: at[k] }));
  const [text, lamp] = said();
  return { text, lamp, axes, fromOrigin };

  function said(): [string, Lamp] {
    const state = status?.state ?? "";
    if (state === "Alarm" || state === "Door") return [state, "bad"];
    if (job.type === "ToolChange") return ["Change the tool", "wait"];
    if (job.type === "Running" && job.paused) return ["Paused", "wait"];
    if (state === "Idle") return [state, "ready"];
    return state === "" ? ["Connected", "wait"] : [state, "busy"];
  }
}
