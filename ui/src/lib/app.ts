// The state of the application and what the user can do with it. The components only show these
// stores and call these functions. What may be pressed is decided by `controls`, and every action
// asks it again before it sends anything, so that a button that is shown by mistake cannot start a
// machine.
import { derived, get, writable } from "svelte/store";
import { callBytes, call } from "./core";
import { controls, type Controls } from "./controls";
import { applyChange, isCancelled, type Cancelled, type Change, type Cut, type DocumentState } from "./document";
import { cutIsPossible } from "./layers";
import type { Snapshot } from "./protocol";
import type { Server } from "./server";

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

/** The document as the core last showed it, or null before the first answer. */
export const document = writable<DocumentState | null>(null);
export const snapshot = writable<Snapshot>(DISCONNECTED);
export const ports = writable<string[]>([]);
export const selectedPort = writable("");
/** A message for the user: the last thing that went wrong. */
export const notice = writable<string | null>(null);
/** The link to the server is alive. */
export const serverUp = writable(false);
/** The revision of the document whose job the server holds. */
const sentRevision = writable<number | null>(null);
/** The user was asked whether to start, and has not answered yet. */
export const confirming = writable(false);

export const cutPossible = derived(document, ($document) => cutIsPossible($document));

/** The job at the server is the one of the document on the screen: any change of it, also an undo, makes a new revision. */
export const prepared = derived(
  [document, sentRevision, snapshot],
  ([$document, $sent, $snapshot]) =>
    $document !== null && $sent === $document.revision && $snapshot.job.type !== "None",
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
  // The document stays, so that a new connection to the server loses no work.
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
  document.set(null);
  snapshot.set(DISCONNECTED);
  ports.set([]);
  selectedPort.set("");
  notice.set(null);
  serverUp.set(false);
  sentRevision.set(null);
  confirming.set(false);
}

/**
 * Runs a command of the editor in the core and shows what changed. A cancelled dialog changes
 * nothing, and a failure is a message for the user. Gives the change, or null.
 */
async function edit(command: string, args?: unknown): Promise<Change | null> {
  notice.set(null);
  try {
    const answer = await call<Change | Cancelled>(command, args);
    if (isCancelled(answer)) return null;
    document.update((state) => applyChange(state, answer));
    // A change of the document, of any kind, makes the question about Start out of date.
    confirming.set(false);
    return answer;
  } catch (failure) {
    notice.set(messageOf(failure));
    return null;
  }
}

/** The document that the core has open now, for the start of the application. */
export const loadDocument = () => edit("doc.state");

/** Adds a drawing to the project, as one step of undo. */
export const importSvg = (svg: string) => edit("doc.import_svg", { svg });

export const undo = () => edit("doc.undo");
export const redo = () => edit("doc.redo");

/** The name, the colour and the cut of a layer; what is left out stays. */
export function updateLayer(id: number, patch: { name?: string; color?: string; cut?: Cut }) {
  return edit("doc.update_layer", { id, ...patch });
}

/** The core asks with a dialog where to and whether to throw away the work that is not saved. */
export const newProject = () => edit("project.new");
export const openProject = () => edit("project.open");
export const saveProject = () => edit("project.save");
export const saveProjectAs = () => edit("project.save_as");

/** Makes the job of the document, the plan of the core, and sends it to the server. */
export async function prepareJob(): Promise<void> {
  notice.set(null);
  const $document = get(document);
  if (server === null || $document === null || !get(buttons).canPrepare) return;
  const revision = $document.revision;
  try {
    const bytes = await callBytes("cam.plan");
    await server.upload(bytes);
    sentRevision.set(revision);
  } catch (failure) {
    sentRevision.set(null);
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

/** The English texts of the dialogs that the core opens. */
const DIALOG_TEXTS = [
  "Open project",
  "Save project",
  "Vojeto project",
  "The project has changes that are not saved. Throw them away?",
  "Changes that are not saved",
  "Throw away",
  "Cancel",
] as const;

/** Gives the core the dialog texts in the language of the UI. */
export async function sendDialogTexts(translate: (text: string) => string): Promise<void> {
  const texts = Object.fromEntries(DIALOG_TEXTS.map((text) => [text, translate(text)]));
  await call("app.texts", { texts }).catch(() => {});
}
