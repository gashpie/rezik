// The state of the application and what the user can do with it. The components only show these
// stores and call these functions. What may be pressed is decided by `controls`, and every action
// asks it again before it sends anything, so that a button that is shown by mistake cannot start a
// machine.
import { derived, get, writable } from "svelte/store";
import { callBytes, call } from "./core";
import { controls, type Controls } from "./controls";
import { DEFAULT_SETTING, cutIsPossible, jobKey, operationsOf, type LayerSetting } from "./layers";
import type { DrawingLayer } from "./preview";
import type { Snapshot } from "./protocol";
import type { Server } from "./server";

export interface Drawing {
  name: string;
  /** The text of the SVG, which `cam.plan` reads again. */
  svg: string;
  layers: DrawingLayer[];
}

const DISCONNECTED: Snapshot = { connection: { type: "Disconnected" }, status: null, job: { type: "None" } };
const NO_CONTROLS: Controls = {
  canConnect: false,
  canDisconnect: false,
  canPrepare: false,
  canStart: false,
  canPause: false,
  canResume: false,
  canStop: false,
  canUnlock: false,
};

export const drawing = writable<Drawing | null>(null);
export const settings = writable<Record<string, LayerSetting>>({});
export const snapshot = writable<Snapshot>(DISCONNECTED);
export const ports = writable<string[]>([]);
export const selectedPort = writable("");
/** A message for the user: the last thing that went wrong. */
export const notice = writable<string | null>(null);
/** The link to the server is alive. */
export const serverUp = writable(false);
/** The key of the job that the server holds, see `jobKey`. */
const sentKey = writable<string | null>(null);
/** The user was asked whether to start, and has not answered yet. */
export const confirming = writable(false);

const layerIds = derived(drawing, ($drawing) => $drawing?.layers.map((layer) => layer.id) ?? []);

export const cutPossible = derived([layerIds, settings], ([$ids, $settings]) => cutIsPossible($ids, $settings));

/** The job at the server is the one of the drawing and settings that are on the screen. */
export const prepared = derived(
  [drawing, layerIds, settings, sentKey, snapshot],
  ([$drawing, $ids, $settings, $sent, $snapshot]) =>
    $drawing !== null &&
    $sent !== null &&
    $snapshot.job.type !== "None" &&
    jobKey($drawing.svg, operationsOf($ids, $settings)) === $sent,
);

export const buttons = derived([snapshot, prepared, cutPossible, serverUp], ([$snapshot, $prepared, $cut, $up]) =>
  $up ? controls($snapshot, $prepared, $cut) : NO_CONTROLS,
);

let server: Server | null = null;
let detach: (() => void)[] = [];

function messageOf(failure: unknown): string {
  return failure instanceof Error ? failure.message : String(failure);
}

/** Starts to follow a server. */
export function attach(next: Server): void {
  // The drawing and the settings stay, so that a new connection to the server loses no work.
  detach.forEach((stop) => stop());
  server = next;
  snapshot.set(next.state);
  serverUp.set(true);
  detach = [
    next.onState((state) => {
      snapshot.set(state);
      // A question that was asked is of no use when the answer would not be allowed any more.
      if (!get(buttons).canStart) confirming.set(false);
    }),
    next.onError((message) => notice.set(message)),
    next.onClose(() => {
      serverUp.set(false);
      confirming.set(false);
      notice.set("The connection to the server was lost.");
    }),
  ];
}

/** Forgets the server and all that was open. For a new connection, and for the tests. */
export function reset(): void {
  detach.forEach((stop) => stop());
  detach = [];
  server = null;
  drawing.set(null);
  settings.set({});
  snapshot.set(DISCONNECTED);
  ports.set([]);
  selectedPort.set("");
  notice.set(null);
  serverUp.set(false);
  sentKey.set(null);
  confirming.set(false);
}

/** Reads a drawing with the core. The file stays open if it is not an SVG. */
export async function openSvg(svg: string, name: string): Promise<void> {
  notice.set(null);
  try {
    const { layers } = await call<{ layers: DrawingLayer[] }>("svg.import", { svg });
    drawing.set({ name, svg, layers });
    settings.set(Object.fromEntries(layers.map((layer) => [layer.id, { ...DEFAULT_SETTING }])));
    sentKey.set(null);
    confirming.set(false);
  } catch (failure) {
    notice.set(messageOf(failure));
  }
}

export function setLayer(id: string, patch: Partial<LayerSetting>): void {
  settings.update((all) => ({ ...all, [id]: { ...all[id], ...patch } }));
  confirming.set(false);
}

/** Makes the job of the drawing, the plan of the core, and sends it to the server. */
export async function prepareJob(): Promise<void> {
  notice.set(null);
  const $drawing = get(drawing);
  if (server === null || $drawing === null || !get(buttons).canPrepare) return;
  const operations = operationsOf(get(layerIds), get(settings));
  try {
    const bytes = await callBytes("cam.plan", { svg: $drawing.svg, operations });
    await server.upload(bytes);
    sentKey.set(jobKey($drawing.svg, operations));
  } catch (failure) {
    sentKey.set(null);
    notice.set(messageOf(failure));
  }
}

export async function refreshPorts(): Promise<void> {
  try {
    ports.set((await server?.listPorts()) ?? []);
  } catch (failure) {
    notice.set(messageOf(failure));
  }
}

export function connectPort(): void {
  const port = get(selectedPort);
  if (server === null || port === "" || !get(buttons).canConnect) return;
  notice.set(null);
  server.send({ type: "Connect", port });
}

export function disconnectPort(): void {
  if (server === null || !get(buttons).canDisconnect) return;
  notice.set(null);
  server.send({ type: "Disconnect" });
}

/** The first step of Start: the user is asked to confirm. */
export function askStart(): void {
  notice.set(null);
  confirming.set(get(buttons).canStart);
}

export function cancelStart(): void {
  confirming.set(false);
}

/** The second step. Nothing is sent if the question was not asked, or Start is not allowed any more. */
export function confirmStart(): void {
  const allowed = server !== null && get(confirming) && get(buttons).canStart;
  confirming.set(false);
  if (allowed) server!.send({ type: "Start" });
}

function command(type: "Pause" | "Resume" | "Stop" | "Unlock", allowed: keyof Controls): void {
  if (server !== null && get(buttons)[allowed]) server.send({ type });
}

export const pause = () => command("Pause", "canPause");
export const resume = () => command("Resume", "canResume");
export const stop = () => command("Stop", "canStop");
export const unlock = () => command("Unlock", "canUnlock");
