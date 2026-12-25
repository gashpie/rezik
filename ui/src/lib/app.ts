// The state of the application and what the user can do with it. The components only show these
// stores and call these functions. What may be pressed is decided by `controls`, and every action
// asks it again before it sends anything, so that a button that is shown by mistake cannot start a
// machine.
import { derived, get, writable } from "svelte/store";
import { callBytes, call } from "./core";
import { profileOf, type Pattern, type Profile, type Seen } from "./calibration";
import { controls, type Controls } from "./controls";
import { applyChange, isCancelled, type Cancelled, type Change, type DocumentState, type LayerPatch, type LayerView, type Stock } from "./document";
import { toBase64 } from "./images";
import { jogVector, type Direction } from "./jog";
import { t } from "./i18n";
import { LEFT_OUT } from "./dxf";
import type { Action } from "./keys";
import { beamShows, cutIsPossible, enabledFor, millWarnings, workedObjects, type Burned, type MillPreview } from "./layers";
import { chosenMaterial, filled, follow, kept, keptRow, partOf, patchOf, sourceOf, thicknessesOf, valuesFor, type Values } from "./materials";
import type { GridTest, GridView, KerfTest } from "./material-test";
import { scaleAbout, translate, union, type Box, type Matrix } from "./matrix";
import { keepNesting, keptNesting, type Nesting } from "./nest";
import { angleOf, reframe, turnTo, type Frame } from "./panel";
import type { Grid } from "./snap";
import type { Kind, MachineSettings, Material, Snapshot } from "./protocol";
import { expected, firstMark, inOrder, marksOf, originOf, type Place } from "./print";
import { cornerOf, drawingBounds, headAt, headStart } from "./preview";
import { DEFAULT_MACHINE, feedAxis, isMirrored, startCorner } from "./settings";
import { faultText } from "./faults";
import type { Server } from "./server";
import { chosen as chosenServer, elsewhere } from "./servers";
import { allTabs } from "./tabs";
import { firstFont, formOf, NEW_TEXT, type TextEdit, type TextOutline, type TextView } from "./text";

const DISCONNECTED: Snapshot = { connection: { type: "Disconnected" }, status: null, job: { type: "None" }, origin_set: false, z_set: false, alarm: null, feed_percent: 100, power_percent: 100, time: null, broken: null, homing_allowed: false, ...DEFAULT_MACHINE };
const NO_CONTROLS: Controls = {
  canConnect: false,
  canDisconnect: false,
  canStart: false,
  startNeeds: null,
  canSetSettings: false,
  canChangeMachines: false,
  canPause: false,
  canResume: false,
  canStop: false,
  canAdjustFeed: false,
  canAdjustPower: false,
  working: false,
  canUnlock: false,
  canSetOrigin: false,
  canHome: false,
  canJog: false,
  canGoToOrigin: false,
  canAim: false,
  canZ: false,
  canContinue: false,
  canGoOn: false,
};

/** The document as the core last showed it, or null before the first answer. */
export const document = writable<DocumentState | null>(null);

export type Tool = "select" | "rectangle" | "ellipse" | "line" | "text" | "tabs" | "place";

/** The ids of the selected objects, in the order they were selected. */
export const selection = writable<number[]>([]);
export const tool = writable<Tool>("select");
/** The layer that new shapes go on. */
export const activeLayer = writable<number | null>(null);
export const grid = writable<Grid & { show: boolean }>({ size: 10, snap: true, show: true });
/** Grows when the view should show the whole drawing: after an import, an open and a new project. */
export const fitRequests = writable(0);

/** The bounds of the selected objects together. */
export const selectionBox = derived([document, selection], ([$document, $selection]) =>
  union(
    $selection
      .map((id) => $document?.objects.get(id)?.bounds ?? null)
      .filter((box): box is Box => box !== null),
  ),
);
export const snapshot = writable<Snapshot>(DISCONNECTED);
export const ports = writable<string[]>([]);
export const selectedPort = writable("");
const noticeText = writable<string | null>(null);
/** What the server said in its own words, beside a notice that explains it. */
export const noticeDetail = writable<string | null>(null);
/** A message for the user: the last thing that went wrong. Setting it also sets, or clears, its detail. */
export const notice = {
  subscribe: noticeText.subscribe,
  set(text: string | null, detail: string | null = null): void {
    noticeDetail.set(detail);
    noticeText.set(text);
  },
};
/** The link to the server is alive. */
export const serverUp = writable(false);
/** Why there is no link to a server, while there is none. */
export const serverDown = writable<{ text: string; detail: string | null }>({ text: "Connecting to the server.", detail: null });
/** What sets the machine to work, and the control that allows it. */
const RUNS = { Start: "canStart", Resume: "canResume", Continue: "canContinue", GoOn: "canGoOn" } as const;
/** Which of them the user was asked about and has not answered yet. */
export const confirming = writable<keyof typeof RUNS | null>(null);
/** The question has been there long enough to be read. The answer stands where Start was, and a double click on Start is no answer. */
export const confirmReady = writable(false);
const CONFIRM_AFTER_MS = 600;
let confirmTimer: ReturnType<typeof setTimeout> | undefined;
/** The user was asked whether the machine should home. */
export const confirmingHome = writable(false);

/** The weeding frame of a job of the knife: a rectangle around the shapes, and lines through the gaps between them. */
export interface Weeding {
  on: boolean;
  /** Between the shapes and the rectangle, in mm. */
  margin: number;
  divide: boolean;
}

export const weeding = writable<Weeding>({ on: false, margin: 5, divide: false });

/** Changes the weeding frame. */
export function setWeeding(patch: Partial<Weeding>): void {
  weeding.update((current) => ({ ...current, ...patch }));
}

/** Cutting around a print, for a plotter. */
export interface Printing {
  on: boolean;
  /** Between the drawing and the marks, in mm. */
  margin: number;
  /** The marks that were found on the sheet, in the order of finding, and of which marks they are. */
  found: Place[];
  of: string;
}

export const printing = writable<Printing>({ on: false, margin: 10, found: [], of: "" });
export const setPrinting = (patch: Partial<Printing>) => printing.update((current) => ({ ...current, ...patch }));

/** The marks around the drawing, or null when nothing is cut around a print. */
export const printMarks = derived([printing, document, snapshot], ([$printing, $document, { settings }]) =>
  $printing.on && settings.kind === "hpgl-plotter" && $document !== null ? marksOf([...$document.objects.values()], $printing.margin) : null,
);
/** Which of them has the circle: the plotter starts from it. */
export const printFirst = derived(snapshot, ({ settings }) => firstMark(startCorner(settings)));
/** Marks that lie elsewhere now, after a change of the drawing, were not found on this sheet. */
const printKey = derived([printMarks, printFirst], (marks) => JSON.stringify(marks));
export const foundMarks = derived([printing, printKey], ([$printing, $key]) => ($printing.of === $key ? $printing.found : []));
/** The place of the drawing that lies at the origin of the plotter, when a print is cut around. */
export const printOrigin = derived([printMarks, printFirst, foundMarks], ([$marks, $first, $found]) => ($marks === null ? null : originOf($marks, $first, $found)));
/** Where the raised head was sent, in mm of the drawing from the origin of the plotter, or null after a job. */
export const headPlace = derived(snapshot, ($snapshot) => headAt($snapshot, [0, 0]));

/** What of the drawing is cut, and where it lies on the material. */
export interface JobScope {
  /** Only the selected objects. */
  only: boolean;
  /** The corner of what is cut lies at the origin of the machine, not the origin of the drawing. */
  corner: boolean;
}

export const jobScope = writable<JobScope>({ only: false, corner: false });
export const setJobScope = (patch: Partial<JobScope>) => jobScope.update((current) => ({ ...current, ...patch }));

/** The ids that the job is made of, in the order of the drawing, or null for all of them. */
const onlyIds = derived([jobScope, selection, document], ([$scope, $selection, $document]) => {
  const chosen = new Set($selection);
  return $scope.only ? ($document?.order ?? []).filter((id) => chosen.has(id)) : null;
});
/** The drawing with only the objects that the job is made of. */
const jobDrawing = derived([document, onlyIds], ([$document, $only]) => {
  if ($document === null || $only === null) return $document;
  const chosen = new Set($only);
  return { ...$document, objects: new Map([...$document.objects].filter(([id]) => chosen.has(id))) };
});
/** How many objects are cut, and how many would be without the choice. */
export const jobCount = derived([document, jobDrawing, snapshot], ([$document, $job, { settings: { kind } }]) => ({
  cut: $job === null ? 0 : workedObjects($job, kind).length,
  all: $document === null ? 0 : workedObjects($document, kind).length,
}));

/** The layers make a job for the machine that is worked with. */
export const cutPossible = derived([jobDrawing, snapshot], ([$drawing, $snapshot]) =>
  cutIsPossible($drawing, $snapshot.settings.kind, $snapshot.settings.tools),
);

/** What is cut, with the weeding frame around what the knife cuts. */
function cutBoxes(state: DocumentState, kind: Kind, frame: Weeding): Box[] {
  const layers = new Map(state.layers.map((layer) => [layer.id, layer]));
  return workedObjects(state, kind).flatMap(({ bounds, layer }) => {
    if (bounds === null) return [];
    const m = kind === "hpgl-plotter" && frame.on && layers.get(layer)?.plot.tool === "knife" ? frame.margin : 0;
    const [x0, y0, x1, y1] = bounds;
    return [[x0 - m, y0 - m, x1 + m, y1 + m] as Box];
  });
}

/**
 * The place of the whole drawing where the head starts: the origin, but a plotter cannot go to the other side of its
 * corner. The material of the nesting lies there.
 */
export const drawingStart = derived([document, snapshot, weeding, printOrigin], ([$document, { settings }, $weeding, $print]): Place => {
  if ($print !== null) return $print;
  const boxes = $document === null ? [] : cutBoxes($document, settings.kind, $weeding);
  return headStart(drawingBounds(boxes.map((bounds) => ({ bounds }))), startCorner(settings), settings.kind === "hpgl-plotter");
});
/** The place of the drawing that lies at the origin of the machine in the next job. */
export const jobStart = derived(
  [drawingStart, jobDrawing, jobScope, snapshot, weeding, printOrigin],
  ([$start, $drawing, $scope, { settings }, $weeding, $print]): Place => {
    if (!$scope.corner || $print !== null || $drawing === null) return $start;
    const box = union(cutBoxes($drawing, settings.kind, $weeding));
    return box === null ? $start : cornerOf(box, startCorner(settings));
  },
);
/** How far the job is moved, or null when it stays as it is drawn. A print has its marks for that. */
const jobAt = derived([jobScope, jobStart, printMarks], ([$scope, $start, $marks]) => (($scope.only || $scope.corner) && $marks === null ? $start : null));

/** The material that is chosen for the machine that is worked with, and where every layer has its values from. */
export const stock = derived([document, snapshot], ([$document, $snapshot]) => {
  const { settings: { kind }, materials } = $snapshot;
  if ($document === null) return null;
  const chosen = $document.stock[partOf(kind)];
  const material = chosenMaterial($document, kind, materials);
  return { ...chosen, found: material, sources: new Map($document.layers.map((layer) => [layer.id, sourceOf(layer, kind, chosen, material)])) };
});

/** The option of a job of the mill: the height in mm above the material at which the tool moves over it. */
export interface MillJob {
  safe_z: number;
}

export const millJob = writable<MillJob>({ safe_z: 5 });

/** Changes the options of a job of the mill. */
export function setMillJob(patch: Partial<MillJob>): void {
  millJob.update((current) => ({ ...current, ...patch }));
}

/**
 * All that a job is made of: the document (any change of it, also an undo, makes a new revision), the settings
 * and the options of the job.
 */
const jobKey = derived([document, snapshot, weeding, millJob, printMarks, foundMarks, onlyIds, jobAt], ([$document, $snapshot, $weeding, $millJob, $marks, $found, $only, $at]) =>
  JSON.stringify([$document?.revision, $snapshot.settings, $weeding, $millJob.safe_z, $marks, $found, $only, $at]),
);

/** What the job that the server holds was made of. */
const sentKey = writable<string | null>(null);

/** Where the drawing lies in a job: `start` at the origin of the machine, and moved by `at`. */
interface Placement {
  start: Place;
  at: Place;
}
/** Of the job that was sent to the server last from here. */
const sentPlacement = writable<Placement | null>(null);

// ponytail: by the numbers of the server and of its machine; a job that another computer sent is drawn as if it was not moved.
const placementKey = (selected: number) => `job-place-${get(chosenServer)}-${selected}`;
function keptPlacement(selected: number): Placement | null {
  try {
    const kept = JSON.parse(globalThis.localStorage?.getItem(placementKey(selected)) ?? "null") as Placement | null;
    return kept !== null && [kept.start, kept.at].every((p) => p.length === 2 && p.every(Number.isFinite)) ? kept : null;
  } catch {
    // As if nothing was kept.
    return null;
  }
}
/** Of the job that was started last. It is kept on the disk: a job that was broken off can go on after the application was started again. */
const ranPlacement = writable<Placement | null>(null);
// The one of the machine that is worked with, whenever that is another one.
derived(snapshot, ({ selected }) => selected).subscribe((selected) => ranPlacement.set(keptPlacement(selected)));
/** The server forgets the job that was broken off when it starts another one, and only then its place is forgotten too. */
snapshot.subscribe(({ job, broken, selected }) => {
  const sent = get(sentPlacement);
  if (job.type !== "Running" || broken !== null || sent === null || get(ranPlacement) === sent) return;
  ranPlacement.set(sent);
  globalThis.localStorage?.setItem(placementKey(selected), JSON.stringify(sent));
});

/** The place of the drawing at the origin of the machine: of the job that runs, or of the next one. */
export const headOrigin = derived([jobStart, sentPlacement, ranPlacement, snapshot], ([$start, $sent, $ran, { job }]) =>
  job.type === "Running" || job.type === "ToolChange" ? ($sent ?? $ran)?.start ?? $start : $start,
);
/** The place on the drawing that a broken-off job goes on from, or null. */
export const brokenPlace = derived([snapshot, ranPlacement], ([{ broken }, $ran]): Place | null =>
  broken === null ? null : [broken.x + ($ran?.at[0] ?? 0), broken.y + ($ran?.at[1] ?? 0)],
);

/** The job at the server is the one of what is on the screen. */
export const prepared = derived([jobKey, sentKey, snapshot], ([$key, $sent, $snapshot]) => $sent === $key && $snapshot.job.type !== "None");
/** A job is being made for Start or for the outline. Stop gives it up: then it is another one, or null. */
export const preparing = writable<object | null>(null);

/** What the job was made of whose outline was run from the origin that is set. */
const outlinedKey = writable<string | null>(null);
export const outlined = derived([prepared, jobKey, outlinedKey, snapshot], ([$prepared, $key, $outlined, $snapshot]) =>
  $prepared && $key === $outlined && $snapshot.job.type !== "Failed",
);

/** The preview of the job of the mill, and what it was made of. */
const millPreview = writable<{ key: string; preview: MillPreview } | null>(null);
/** It is shown only while it is of what is on the screen. */
export const shownMillPreview = derived([millPreview, jobKey], ([$made, $key]) => ($made?.key === $key ? $made.preview : null));
/** What the beam of a laser burns, on the layers that say how wide it is; as the preview of the mill. */
const burned = writable<{ key: string; lines: Burned[] } | null>(null);
export const shownBurned = derived([burned, jobKey], ([$made, $key]) => ($made?.key === $key ? $made.lines : []));
/** The tabs on the drawing for the machine; the automatic ones of a mill are known only with the preview. */
export const tabs = derived([document, shownMillPreview, snapshot], ([$document, $preview, { settings }]) =>
  $document === null ? [] : allTabs($document, settings.kind, (settings.kind === "grbl-mill" ? $preview?.tabs : $document.laserTabs) ?? []),
);
/** What may be wrong with the job of the mill that is shown. */
export const millWarningsShown = derived([shownMillPreview, document], ([$preview, $document]) =>
  $preview === null || $document === null ? [] : millWarnings($document, $document.stock.mill.thickness, $preview),
);

export const buttons = derived([snapshot, cutPossible, serverUp, jobDrawing, stock, printing, foundMarks, onlyIds, jobCount], ([$snapshot, $cut, $up, $drawing, $stock, $printing, $found, $only, $count]) => {
  const { kind } = $snapshot.settings;
  // Of the layers that nothing was selected of, no values are needed.
  const used = $only === null || $drawing === null ? null : new Set(workedObjects($drawing, kind).map((object) => object.layer));
  const missing = $drawing?.layers.some((layer) => enabledFor(layer, kind) && (used?.has(layer.id) ?? true) && $stock?.sources.get(layer.id) === "missing");
  return $up ? controls($snapshot, $cut, missing, kind === "hpgl-plotter" && $printing.on && $found.length < 4, $only !== null && $count.cut === 0 && $count.all > 0) : NO_CONTROLS;
});

/** The application may still connect the machine on its own: once for a server and for a machine that was chosen. */
let mayConnect = true;
/** The machine that was chosen here, until the server says so. */
let choosing: number | null = null;
/** The machine is being connected from here, so it is unlocked when it turns out to be locked. */
let mayUnlock = false;
/** How often the ports are listed while a machine is waited for, in ms. */
const PORTS_EVERY_MS = 2_000;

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
  // What happened to the machine meanwhile, or to another one, is not known.
  setPrinting({ found: [] });
  originHolds.set(false);
  // The server starts a job only for the connection that uploaded it.
  sentKey.set(null);
  sentPlacement.set(null);
  ranPlacement.set(keptPlacement(next.state.selected));
  serverUp.set(true);
  detach = [
    next.onState((state) => {
      const { selected: before, job } = get(snapshot);
      snapshot.set(state);
      // The next sheet lies elsewhere.
      if (get(printing).found.length > 0 && (state.connection.type !== "Connected" || (job.type === "Running" && state.job.type === "Finished"))) setPrinting({ found: [] });
      if (state.broken === null || state.connection.type !== "Connected") originHolds.set(false);
      if (state.broken === null) tool.update((current) => (current === "place" ? "select" : current));
      // Another machine has a port of its own.
      if (state.selected !== before) {
        selectedPort.set("");
        if (state.selected === choosing) mayConnect = true;
        choosing = null;
        offerPort();
      }
      // It was connected, or lost: from now on only the user connects it.
      if (state.connection.type !== "Disconnected") mayConnect = false;
      if (state.connection.type === "Connected" && state.status !== null) unlockConnected();
      // A question that was asked is of no use when the answer would not be allowed any more.
      const asked = get(confirming);
      if (asked !== null && !get(buttons)[RUNS[asked]]) confirming.set(null);
      if (!get(buttons).canHome) confirmingHome.set(false);
      // A held arrow lets go on its own when the machine may not jog any more.
      if (!get(buttons).canJog) endJog();
    }),
    // A failure with a kind is explained; what the server said stays as the detail.
    next.onError((message, fault) => {
      mayUnlock = false;
      const text = faultText(fault);
      if (text === null) notice.set(message);
      else notice.set(text, message);
    }),
    next.onClose(() => {
      serverUp.set(false);
      preparing.set(null);
      confirming.set(null);
      confirmingHome.set(false);
    }),
  ];
  if (next.state.connection.type !== "Disconnected") mayConnect = false;
  const waiting = setInterval(() => void waitForPort(), PORTS_EVERY_MS);
  detach.push(() => clearInterval(waiting));
}

/** Lets go of the server, for another one. A job that runs there goes on. */
export function leave(): void {
  detach.forEach((stop) => stop());
  detach = [];
  mayConnect = true;
  mayUnlock = false;
  choosing = null;
  server?.close();
  server = null;
  snapshot.set(DISCONNECTED);
  ports.set([]);
  selectedPort.set("");
  serverUp.set(false);
  sentKey.set(null);
  preparing.set(null);
  confirming.set(null);
  confirmingHome.set(false);
}

// A change of what the job is made of makes the question about Start out of date.
prepared.subscribe(($prepared) => {
  if (!$prepared) confirming.update((asked) => (asked === "Start" ? null : asked));
});

// When something else gets selected, its layer is chosen. A change of the document keeps the selection, and the choice with it.
let selectedBefore = "";
selection.subscribe((ids) => {
  if (ids.join() === selectedBefore) return;
  selectedBefore = ids.join();
  const on = new Set(ids.map((id) => get(document)?.objects.get(id)?.layer));
  const [layer] = on;
  if (on.size === 1 && layer !== undefined) activeLayer.set(layer);
});

/** A copy that a program before this one left when it crashed: the name of its project, if it was saved, and when it was made, in ms. */
export const leftCopy = writable<{ name: string | null; time: number | null } | null>(null);
export const findCopy = async () => leftCopy.set(await call<{ name: string | null; time: number | null } | null>("backup.last").catch(() => null));

/** How long nothing changes before the project is copied against a crash, in ms, and how long a user who never stops waits for it. */
const COPY_AFTER_MS = 2_000;
const COPY_AT_MOST_MS = 15_000;
let copyTimer: ReturnType<typeof setTimeout> | undefined;
let copyWaits: number | null = null;
/** A disk that is full says so once, and again only after a copy that went well. */
let copyFails = false;

async function writeCopy(): Promise<void> {
  copyWaits = null;
  try {
    await call("backup.write");
    copyFails = false;
  } catch (failure) {
    if (!copyFails) notice.set("The project cannot be kept against a crash. Save it often.", messageOf(failure));
    copyFails = true;
  }
}

let copied: number | undefined;
document.subscribe((state) => {
  // A save changes no revision, but the copy has to go.
  const now = state === null ? undefined : state.revision * 2 + Number(state.dirty);
  if (now === copied) return;
  const first = copied === undefined;
  copied = now;
  if (first || now === undefined) return;
  copyWaits ??= Date.now();
  clearTimeout(copyTimer);
  copyTimer = setTimeout(() => void writeCopy(), Math.max(0, Math.min(COPY_AFTER_MS, copyWaits + COPY_AT_MOST_MS - Date.now())));
});

/** The work that was left comes back in the place of what is open; the last thing left is shown next. */
export async function restoreCopy(): Promise<void> {
  if (await editAndFit("backup.restore")) await findCopy();
}

export async function forgetCopy(): Promise<void> {
  await call("backup.forget").catch((failure) => notice.set(messageOf(failure)));
  await findCopy();
}

const RECENT = "rezik.recent";
const RECENT_MOST = 8;

function readRecent(text: string | null): string[] {
  try {
    return (JSON.parse(text ?? "") as unknown[]).filter((path): path is string => typeof path === "string").slice(0, RECENT_MOST);
  } catch {
    return [];
  }
}

/** The paths of the projects that were opened or saved, the last one first. */
export const recent = writable<string[]>(readRecent(globalThis.localStorage?.getItem(RECENT) ?? null));
recent.subscribe((paths) => globalThis.localStorage?.setItem(RECENT, JSON.stringify(paths)));

const withoutRecent = (path: string) => recent.update((paths) => paths.filter((other) => other !== path));
document.subscribe((state) => {
  const path = state?.path;
  if (path && get(recent)[0] !== path) recent.update((paths) => [path, ...paths.filter((other) => other !== path)].slice(0, RECENT_MOST));
});

/** A project that cannot be opened any more leaves the list. */
export async function openRecent(path: string): Promise<void> {
  await editAndFit("project.open", { path });
  if (get(notice) !== null) withoutRecent(path);
}

/** Forgets the server and all that was open, for the tests. */
export function reset(): void {
  leave();
  document.set(null);
  selection.set([]);
  jobScope.set({ only: false, corner: false });
  tool.set("select");
  textEdit.set(null);
  unitlessDxf.set(null);
  fonts.set(null);
  activeLayer.set(null);
  notice.set(null);
}

/** Takes over a change that the core has made. */
function show(change: Change): void {
  // The text that is being changed and what is selected were of the project before.
  if (change.reset) {
    textEdit.set(null);
    selection.set([]);
    setJobScope({ only: false });
  }
  document.update((state) => applyChange(state, change));
  // What a command made is selected, and what is gone is not.
  if (change.created.length > 0) selection.set(change.created);
  else selection.update((ids) => ids.filter((id) => change.order.includes(id)));
  if (!change.layers.some((layer) => layer.id === get(activeLayer))) {
    activeLayer.set(change.layers[0]?.id ?? null);
  }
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
    show(answer);
    return answer;
  } catch (failure) {
    notice.set(messageOf(failure));
    return null;
  }
}

/** The document that the core has open now, for the start of the application. */
export const loadDocument = () => edit("doc.state");

/** Runs a command and, if it changed the document, asks the view to show all of it. */
async function editAndFit(command: string, args?: unknown): Promise<Change | null> {
  const change = await edit(command, args);
  if (change !== null) fitRequests.update((n) => n + 1);
  return change;
}

/** Runs a command that makes layers, and gives them the values of the material as a part of the same step of undo. */
async function withNewLayers(run: () => Promise<Change | null>): Promise<Change | null> {
  const before = new Set(get(document)?.layers.map((layer) => layer.id));
  const change = await run();
  const chosen = get(stock);
  if (change === null || chosen === null) return change;
  const layers = follow(change.layers.filter((layer) => !before.has(layer.id)), get(snapshot).settings.kind, chosen, chosen.found);
  if (layers.length > 0) await edit("doc.set_stock", { layers, amend: true });
  return change;
}

/** Adds a drawing to the project, in the corner where the head starts, as one step of undo. */
export const importSvg = (svg: string) =>
  withNewLayers(() => editAndFit("doc.import_svg", { svg, corner: startCorner(get(snapshot).settings) }));
/** Adds an image (the bytes of a PNG or JPEG file) to the project, on a layer that engraves. */
/** A DXF that does not say its unit, with its size in it: the user is asked. */
export const unitlessDxf = writable<{ dxf: string; size: [number, number] } | null>(null);

/** Adds a DXF as [`importSvg`] does, and says what of it was left out. */
export async function importDxf(dxf: string, unit: number | null = null): Promise<void> {
  unitlessDxf.set(null);
  let leftOut: [string, number][] = [];
  const read = async () => {
    try {
      const answer = await call<(Change & { left_out: [string, number][] }) | { no_unit: [number, number] }>("doc.import_dxf", { dxf, unit, corner: startCorner(get(snapshot).settings) });
      if ("no_unit" in answer) {
        unitlessDxf.set({ dxf, size: answer.no_unit });
        return null;
      }
      show(answer);
      leftOut = answer.left_out;
      fitRequests.update((n) => n + 1);
      return answer;
    } catch (failure) {
      notice.set(messageOf(failure));
      return null;
    }
  };
  notice.set(null);
  await withNewLayers(read);
  if (leftOut.length > 0) {
    const name = (what: string) => (what in LEFT_OUT ? get(t)(LEFT_OUT[what]) : what);
    notice.set("A part of the drawing was left out, because it is not a line to cut.", leftOut.map(([what, count]) => `${count}× ${name(what)}`).join(", "));
  }
}

export const importImage = (bytes: Uint8Array) =>
  withNewLayers(() => editAndFit("doc.import_image", { data: toBase64(bytes), corner: startCorner(get(snapshot).settings) }));

export const undo = () => edit("doc.undo");
export const redo = () => edit("doc.redo");

/** The name, the colour and the settings of a layer; what is left out stays. */
export const updateLayer = (id: number, patch: Omit<LayerPatch, "id">) => edit("doc.update_layer", { ...patch, id });

/** Changes what a layer is for the machine that is worked with. */
export const setLayer = (layer: LayerView) => edit("doc.update_layer", patchOf(layer, get(snapshot).settings.kind));

/** Gives a layer the values that the material has for it, also in the place of its own. Without a material it only takes the layer. */
export function fillLayer(layer: LayerView): Promise<Change | null> {
  const chosen = get(stock);
  return setLayer(chosen?.found === undefined ? layer : filled(layer, get(snapshot).settings.kind, chosen, chosen.found));
}

/**
 * Another material or thickness for the job, and with it the values of all the layers that have none of their own, as one
 * step of undo. With nothing given the layers take what the material has now.
 */
export async function setStock(patch: Partial<Stock> = {}, materials = get(snapshot).materials): Promise<void> {
  const state = get(document);
  if (state === null) return;
  const { kind } = get(snapshot).settings;
  const part = partOf(kind);
  const next = { ...state, stock: { ...state.stock, [part]: { ...state.stock[part], ...patch } } };
  await edit("doc.set_stock", { stock: next.stock, layers: follow(state.layers, kind, next.stock[part], chosenMaterial(next, kind, materials)) });
}

/** Chooses a material, and a thickness that it has when it has not the one that is set. */
export function chooseMaterial(name: string | null): Promise<void> {
  const { settings: { kind }, materials } = get(snapshot);
  const material = materials.find((m) => m.name === name);
  const known = material === undefined ? [] : thicknessesOf(material, kind);
  const thickness = get(stock)?.thickness ?? 0;
  const fits = known.length === 0 || known.includes(thickness) || (material !== undefined && valuesFor(material, kind, "cut", thickness) !== null);
  return setStock({ material: name, ...(fits ? {} : { thickness: known[0] }) });
}

/** Keeps a library of materials at the server. The layers take the values of the chosen one, which may have another name now. */
export async function saveMaterials(materials: Material[], chosen?: string): Promise<void> {
  if (server === null || !get(serverUp)) return;
  server.send({ type: "SetMaterials", materials });
  await setStock(chosen === undefined ? {} : { material: chosen }, materials);
}

/** Starts a material with no values yet and chooses it. */
export const addMaterial = (name: string) => saveMaterials([...get(snapshot).materials, { name, note: "", rows: [] }], name);

/** Keeps the own values of a layer in the material that is chosen. Other layers that do the same take them too. */
export async function keepInMaterial(layer: LayerView): Promise<void> {
  const chosen = get(stock);
  if (chosen?.found === undefined || server === null || !get(serverUp)) return;
  const { settings: { kind }, materials } = get(snapshot);
  const next = kept(materials, chosen.found.name, layer, kind, chosen.thickness);
  server.send({ type: "SetMaterials", materials: next });
  const part = partOf(kind);
  const following = { ...layer, [part]: { ...layer[part], own: false } };
  const patches = follow(get(document)!.layers.filter((other) => other.id !== layer.id), kind, chosen, next.find((m) => m.name === chosen.found?.name));
  await edit("doc.set_stock", { layers: [patchOf(following, kind), ...patches] });
}

/** What is set for the nesting with the kind of machine that is worked with. */
export const nesting = writable<Nesting>(keptNesting(DEFAULT_MACHINE.settings.kind));
let nestingFor: Kind = DEFAULT_MACHINE.settings.kind;
snapshot.subscribe(({ settings }) => {
  if (settings.kind === nestingFor) return;
  nestingFor = settings.kind;
  nesting.set(keptNesting(settings.kind));
});
/** The panel is open: the material is drawn on the canvas. */
export const nestingOpen = writable(false);
/** The nesting that runs now: when it began (in ms), and how long the solver was given. */
export const nestingRun = writable<{ started: number; seconds: number } | null>(null);
/** How much of the material the last layout uses along x and y, in mm, until the drawing or the direction of the feed changes. */
const lastLayout = writable<{ size: [number, number]; revision: number; along: "x" | "y" } | null>(null);
export const usedSize = derived([lastLayout, document, snapshot], ([$last, $document, $snapshot]) =>
  $last !== null && $last.revision === $document?.revision && $last.along === feedAxis($snapshot.settings) ? $last.size : null,
);

type Laid = (Change & { length: number; width: number }) | { cancelled: true } | { refused: { text: string; detail: string | null; ids: number[] } };

/** Lays the selected objects, or all of them, out on the material. The rest of the application works meanwhile. */
export async function layOut(): Promise<void> {
  const state = get(document);
  if (state === null || get(nestingRun) !== null) return;
  const chosen = get(selection);
  const settings = get(nesting);
  const machine = get(snapshot).settings;
  const along = feedAxis(machine);
  keepNesting(nestingFor, settings);
  const run = { started: Date.now(), seconds: settings.seconds };
  nestingRun.set(run);
  notice.set(null);
  try {
    const answer = await call<Laid>("nest.lay_out", {
      ...settings, ids: chosen.length > 0 ? chosen : state.order, along, corner: startCorner(machine),
    });
    // A change is shown also after Cancel: it came too late, and the core has made it.
    if ("revision" in answer) {
      show(answer);
      const { length, width } = answer;
      lastLayout.set({ size: along === "x" ? [length, width] : [width, length], revision: answer.revision, along });
      fitRequests.update((n) => n + 1);
    } else if ("refused" in answer) {
      if (answer.refused.ids.length > 0) selection.set(answer.refused.ids);
      notice.set(answer.refused.text, answer.refused.detail);
    }
  } catch (failure) {
    notice.set(messageOf(failure));
  } finally {
    // Another one may run by now.
    nestingRun.update((current) => (current === run ? null : current));
  }
}

/** Does not wait for the solver, which may take a moment to stop. */
export function cancelNesting(): void {
  nestingRun.set(null);
  void call("nest.cancel").catch((failure) => notice.set(messageOf(failure)));
}

/** The core asks with a dialog where to and whether to throw away the work that is not saved. */
export const newProject = () => editAndFit("project.new");
export const openProject = () => editAndFit("project.open");
export const saveProject = () => edit("project.save");
export const saveProjectAs = () => edit("project.save_as");

/** What the core needs to know for a job of the mill. */
function millArgs() {
  const { safe_z } = get(millJob);
  if (!(safe_z > 0)) throw new Error("The safe height must be above 0.");
  const { settings } = get(snapshot);
  return { ...scopeArgs(), mill: { safe_z, mirrored: isMirrored(settings), tools: settings.tools } };
}

/** What of the drawing is in the job and where it lies, when that was chosen. */
function scopeArgs(): { only?: number[]; at?: Place } {
  const [only, at] = [get(onlyIds), get(jobAt)];
  return { ...(only !== null ? { only } : {}), ...(at !== null ? { at } : {}) };
}

/** The arguments of the plan for the machine that is worked with. */
function planArgs() {
  const settings = get(snapshot).settings;
  const { kind, knife_offset, overcut, panel } = settings;
  if (kind === "grbl-mill") return millArgs();
  if (kind === "grbl-laser") return scopeArgs();
  // A plotter gets the layers that are on for it, with the way of the knife made for its blade.
  const { on, margin, divide } = get(weeding);
  if (on && !(margin >= 0)) throw new Error("The margin of the frame must be 0 or more.");
  const marks = get(printMarks);
  return {
    ...scopeArgs(),
    plotter: {
      knife_offset, overcut,
      ...(on ? { frame: { margin, divide } } : {}),
      ...(marks !== null ? { sheet: { marks, found: inOrder(get(printFirst), get(foundMarks)) } } : {}),
      // A long job from a roll is done panel by panel along the feed.
      ...(panel > 0 ? { panels: { length: panel, along: feedAxis(settings), from_end: startCorner(settings)[feedAxis(settings) === "x" ? "right" : "bottom"] } } : {}),
    },
  };
}

/** How long nothing changes before the preview of the mill or of the beam is made anew, in ms. */
const PREVIEW_AFTER_MS = 300;
let previewTimer: ReturnType<typeof setTimeout> | undefined;
let previewing: Promise<void> = Promise.resolve();

/** Makes the preview of the job of the mill, if there is none of what is on the screen. One at a time: each may take a while. */
export function previewMill(): Promise<void> {
  const made = previewing.then(async () => {
    if (get(snapshot).settings.kind !== "grbl-mill" || get(shownMillPreview) !== null) return;
    // Also when nothing is selected of a drawing that could be cut: the preview says where the tabs are.
    if (!cutIsPossible(get(document), "grbl-mill", get(snapshot).settings.tools)) return;
    const key = get(jobKey);
    millPreview.set({ key, preview: await call<MillPreview>("cam.mill_preview", millArgs()) });
  });
  previewing = made.catch(() => {});
  return made;
}

/** Asks for what the beam burns, in the same row as the preview of the mill. */
function previewBeam(): Promise<void> {
  const made = previewing.then(async () => {
    const state = get(document);
    if (get(snapshot).settings.kind !== "grbl-laser" || state === null || !beamShows(state)) return;
    const key = get(jobKey);
    burned.set({ key, lines: await call<Burned[]>("cam.burned", scopeArgs()) });
  });
  previewing = made.catch(() => {});
  return made;
}

jobKey.subscribe(() => {
  clearTimeout(previewTimer);
  // What goes wrong here is said when the job is started.
  const make = { "grbl-mill": previewMill, "grbl-laser": previewBeam, "hpgl-plotter": null }[get(snapshot).settings.kind];
  if (make) previewTimer = setTimeout(() => void make().catch(() => {}), PREVIEW_AFTER_MS);
});

/**
 * Makes the job of what is on the screen and sends it to the server. False when it may not go on with it: it
 * failed, Stop was pressed or something was changed meanwhile.
 */
async function prepareJob(): Promise<boolean> {
  if (server === null || get(preparing) !== null || !get(buttons).canStart) return false;
  notice.set(null);
  const to = server;
  const turn = {};
  const key = get(jobKey);
  preparing.set(turn);
  try {
    const place = { start: get(jobStart), at: get(jobAt) ?? ([0, 0] as Place) };
    await to.upload(await callBytes("cam.plan", planArgs()));
    sentPlacement.set(place);
    // The answer to the upload comes before the state.
    await to.waitFor((state) => state.job.type === "Loaded");
    // The question about the mill says how long the job takes and what may be wrong with it.
    await previewMill();
    if (get(preparing) !== turn) return false;
    sentKey.set(key);
    if (get(prepared)) return true;
    notice.set("Something was changed while the job was prepared. Try again.");
  } catch (failure) {
    if (get(preparing) !== turn) return false;
    sentKey.set(null);
    notice.set(messageOf(failure));
  } finally {
    preparing.update((current) => (current === turn ? null : current));
  }
  return false;
}

/** The port of the settings, on which the machine answered the last time, is chosen when none is. */
function offerPort(): void {
  const remembered = get(snapshot).settings.port;
  if (get(selectedPort) === "" && remembered !== null && get(ports).includes(remembered)) selectedPort.set(remembered);
  // Only this port: what answers on another one is not known. A port that the user has chosen instead is left to them.
  if (mayConnect && remembered !== null && get(selectedPort) === remembered && get(ports).includes(remembered) && get(snapshot).settings.auto_connect) connectPort();
}

/** Looks whether the machine that may still be connected was plugged in. */
async function waitForPort(): Promise<void> {
  const { port, auto_connect } = get(snapshot).settings;
  if (server === null || !get(serverUp) || !mayConnect || !auto_connect || port === null) return;
  // It is asked again soon, so a failure is no message for the user.
  const listed = await server.listPorts().catch(() => null);
  if (listed === null || listed.join() === get(ports).join()) return;
  ports.set(listed);
  offerPort();
}

/**
 * Unlocks a machine that was locked when it was connected, as GRBL is after it is switched on. Only then: an alarm that
 * comes later has a reason that the user must see. Nothing moves, and the origin has to be set anew in any case.
 */
function unlockConnected(): void {
  if (!mayUnlock) return;
  mayUnlock = false;
  const { status, alarm, settings, homing_allowed } = get(snapshot);
  if (status?.state !== "Alarm" || alarm !== null || !settings.auto_connect || homing_allowed || get(elsewhere) !== null) return;
  unlock();
  notice.set("The machine was locked, as it is after it is switched on, and it was unlocked. Look at it before you move it.");
}

export async function refreshPorts(): Promise<void> {
  try {
    const listed = (await server?.listPorts()) ?? [];
    ports.set(listed);
    offerPort();
  } catch (failure) {
    notice.set(messageOf(failure));
  }
}

export function connectPort(): void {
  outlinedKey.set(null);
  const port = get(selectedPort);
  if (server === null || port === "" || !get(buttons).canConnect) return;
  notice.set(null);
  mayConnect = false;
  mayUnlock = true;
  server.send({ type: "Connect", port });
}

export function disconnectPort(): void {
  if (server === null || !get(buttons).canDisconnect) return;
  notice.set(null);
  server.send({ type: "Disconnect" });
}

/** Changes the settings of the machine. The server keeps them and drops a prepared job. */
export function saveSettings(settings: MachineSettings): void {
  if (server === null || !get(buttons).canSetSettings) return;
  notice.set(null);
  server.send({ type: "SetSettings", settings });
}

/** Works with another of the machines that are set up. The server drops a prepared job. */
export function selectMachine(index: number): void {
  if (server === null || !get(buttons).canChangeMachines || index === get(snapshot).selected) return;
  notice.set(null);
  choosing = index;
  server.send({ type: "SelectMachine", index });
}

/** Sets up one more machine of a kind, which becomes the one that is worked with. */
export function addMachine(kind: Kind): void {
  if (server === null || !get(buttons).canChangeMachines) return;
  notice.set(null);
  server.send({ type: "AddMachine", kind });
}

/** Forgets the machine that is worked with. The last one stays. */
export function removeMachine(): void {
  const { machines, selected } = get(snapshot);
  if (server === null || !get(buttons).canChangeMachines || machines.length < 2) return;
  notice.set(null);
  server.send({ type: "RemoveMachine", index: selected });
}

/** The version and the licence of the program, for the About window. */
export async function about(): Promise<{ version: string; licence: string } | null> {
  try {
    return await call<{ version: string; licence: string }>("app.about");
  } catch (failure) {
    notice.set(messageOf(failure));
    return null;
  }
}

/** The test pattern of the calibration guide and the ways in which it can lie. */
export const calibrationPattern = () => call<Pattern>("calibration.pattern");

/** Whether a calibration cut may start, and if not, what it waits for (a text for the user). */
export function calibrationNeeds(): string | null {
  if (server === null || !get(serverUp)) return "The server is not connected.";
  const ready = controls(get(snapshot), true);
  if (ready.canStart) return null;
  return ready.startNeeds ?? "A job is running.";
}

const STOPPED = "The cut was stopped.";

/** Makes a pattern in the core and starts it in the place of the job of the drawing. The answer is what went wrong, or null. */
async function runPattern(command: string, args: Record<string, unknown>): Promise<string | null> {
  const needs = calibrationNeeds();
  if (needs !== null) return needs;
  if (get(preparing) !== null) return "A job is running.";
  const turn = {};
  preparing.set(turn);
  try {
    const bytes = await callBytes(command, args);
    if (get(preparing) !== turn) return STOPPED;
    sentKey.set(null);
    await server!.upload(bytes);
    sentPlacement.set({ start: get(drawingStart), at: [0, 0] });
    // The answer to the upload comes before the state: wait until the state shows this job, so that
    // nobody takes the end of an earlier job for the end of this one.
    await server!.waitFor((state) => state.job.type === "Loaded");
    if (get(preparing) !== turn) return STOPPED;
    // The state may have changed while the pattern was made.
    if (calibrationNeeds() !== null) return calibrationNeeds();
    server!.send({ type: "Start" });
    return null;
  } catch (failure) {
    return messageOf(failure);
  } finally {
    preparing.update((current) => (current === turn ? null : current));
  }
}

/**
 * Cuts the test pattern of the calibration guide, with its long side `long` mm. It takes the place
 * of the job of the drawing. The answer is what went wrong, or null.
 */
export async function cutCalibrationPattern(
  power_percent: number,
  feed: number,
  long: number,
  engraving: { tool: number; depth: number } | null = null,
): Promise<string | null> {
  if (engraving === null) return runPattern("calibration.toolpath", { power_percent, feed, long });
  // A mill engraves it with one of its tools, shallow.
  const tool = get(snapshot).settings.tools.find((tool) => tool.number === engraving.tool);
  if (tool === undefined) return calibrationNeeds() ?? "Choose a tool of the mill.";
  return runPattern("calibration.mill_toolpath", { long, depth: engraving.depth, safe_z: get(millJob).safe_z, tool });
}

/**
 * Runs the test of the feed of a plotter: marks at the start, the length there and back, and marks
 * again. It takes the place of the job of the drawing. The answer is what went wrong, or null.
 */
export const runFeedTest = (length: number) => runPattern("calibration.feed_test", { length, along: feedAxis(get(snapshot).settings) });

/** Cuts the grid of squares or the square of the kerf for the test of a material, as the other patterns. */
export const runMaterialTest = (test: GridTest | KerfTest) => runPattern("what" in test ? "material.grid_toolpath" : "material.kerf_toolpath", { ...test });

/** What the grid will look like, or why there is none. */
export const materialGrid = (test: GridTest) => call<GridView>("material.grid", { ...test }).catch(messageOf);

/** Puts the values of a test into a material. The layers of the drawing stay: the panel offers them the new values. */
export function keepTested(name: string, key: string, thickness: number, values: Values): string | null {
  if (server === null || !get(serverUp)) return "The server is not connected.";
  server.send({ type: "SetMaterials", materials: keptRow(get(snapshot).materials, name, key, values, "grbl-laser", thickness) });
  return null;
}

/**
 * Computes the settings from what the user saw and measured on a pattern whose long side was cut
 * as `drawn` mm, and saves them. The answer is what went wrong, or null.
 */
export async function applyCalibration(seen: Seen, long: number, short: number, drawn: number): Promise<string | null> {
  const settings = get(snapshot).settings;
  if (server === null || !get(buttons).canSetSettings) return "A job is running.";
  try {
    const profile = await call<Profile>("calibration.solve", { profile: profileOf(settings), seen, long, short, drawn });
    saveSettings({ ...settings, ...profile });
    return null;
  } catch (failure) {
    return messageOf(failure);
  }
}

/** A question was put: its answer counts only after a while. */
export function awaitAnswer(): void {
  clearTimeout(confirmTimer);
  confirmReady.set(false);
  confirmTimer = setTimeout(() => confirmReady.set(true), CONFIRM_AFTER_MS);
}

function ask(what: keyof typeof RUNS): void {
  notice.set(null);
  confirming.set(get(buttons)[RUNS[what]] ? what : null);
  awaitAnswer();
}

/** The first step of Start: the job is made of what is on the screen, and the user is asked to confirm. */
export async function askStart(): Promise<void> {
  if (await prepareJob()) ask("Start");
}

/** The user says that the origin is where it was. It is asked for every job that was broken off anew, and when the origin may have moved. */
export const originHolds = writable(false);
/** The user has said that the origin holds and is asked as before every start. */
export function askGoOn(): void {
  goOnAt = get(snapshot).broken?.at ?? 0;
  ask("GoOn");
}

/** The place that the user saw when they were asked. */
let goOnAt = 0;

function goOn(): void {
  if (server === null || !get(buttons).canGoOn) return;
  sentPlacement.set(null);
  server.send({ type: "GoOn", at: goOnAt, holds: true });
  // The server has another job now than the one that was prepared of the drawing.
  sentKey.set(null);
}

/** Where the job goes on from: after so many mm, or null for where it ended. */
export const choosePlace = (at: number | null) => server?.send({ type: "ChoosePlace", at });
/** The place on the drawing that was clicked. */
export const choosePlaceNear = (x: number, y: number) => {
  const [dx, dy] = get(ranPlacement)?.at ?? [0, 0];
  server?.send({ type: "ChoosePlaceNear", x: x - dx, y: y - dy });
};
export const forgetBroken = () => server?.send({ type: "ForgetBroken" });

export function cancelStart(): void {
  confirming.set(null);
}

/** The second step. Nothing is sent if the question was not asked, or it is not allowed any more. */
export function confirmStart(): void {
  if (!get(confirmReady)) return;
  const asked = get(confirming);
  confirming.set(null);
  if (asked === "GoOn") goOn();
  else if (asked !== null) command(asked, RUNS[asked]);
}

function command(
  type: "Start" | "Pause" | "Resume" | "Stop" | "Unlock" | "SetOrigin" | "GoToOrigin" | "Outline" | "SetZeroZ" | "ProbeZ" | "Continue",
  allowed: keyof Controls,
): void {
  if (server !== null && get(buttons)[allowed]) server.send({ type });
}

export const pause = () => command("Pause", "canPause");
/** A machine on another computer is not seen from here, so it asks first; so does `continueJob`. */
export const resume = () => (get(elsewhere) === null ? command("Resume", "canResume") : ask("Resume"));
export function stop(): void {
  outlinedKey.set(null);
  // Nothing may move after Stop, so an outline that still waits for its job is given up.
  preparing.set(null);
  command("Stop", "canStop");
}
/** More or less than is programmed by so many %, or 0 to go back to it. */
export function adjustFeed(by: number): void {
  if (get(buttons).canAdjustFeed) server?.send({ type: "AdjustFeed", by });
}
export function adjustPower(by: number): void {
  if (get(buttons).canAdjustPower) server?.send({ type: "AdjustPower", by });
}
export const unlock = () => command("Unlock", "canUnlock");
export const goToOrigin = () => command("GoToOrigin", "canGoToOrigin");
/** The next program of a mill, after the tool was changed and its zero of Z set. */
export const continueJob = () => (get(elsewhere) === null ? command("Continue", "canContinue") : ask("Continue"));
/** Runs the head around what the job burns, with the laser off. Possible when Start is. */
export async function outline(): Promise<void> {
  if (!(await prepareJob()) || !get(buttons).canStart) return;
  outlinedKey.set(get(jobKey));
  command("Outline", "canStart");
}

const aim = ([x, y]: Place) => {
  notice.set(null);
  if (server !== null && get(buttons).canAim) server.send({ type: "Aim", x, y });
};
/** Sends the raised head to where the next mark of the printed sheet should be. */
export function aimAtMark(): void {
  const marks = get(printMarks);
  if (marks !== null) aim(expected(marks, get(printFirst), get(foundMarks)));
}
/** Moves the raised head by a step from where it was sent last. */
export function nudgeHead(direction: Direction): void {
  const at = get(headPlace);
  const { dx, dy } = jogVector(direction, get(jogStep));
  if (at !== null) aim([at[0] + dx, at[1] + dy]);
}
/** When a mark was found last. The button stays where it was, and a double click on it does not say that the next one is found too. */
let foundAt = 0;
/** The head is over the mark: that is where it lies on the sheet, and the next one is looked for. */
export function markFound(): void {
  const at = get(headPlace);
  if (at === null || get(foundMarks).length === 4 || Date.now() - foundAt < CONFIRM_AFTER_MS) return;
  foundAt = Date.now();
  setPrinting({ found: [...get(foundMarks), at], of: get(printKey) });
  if (get(foundMarks).length < 4) aimAtMark();
}
export function findMarksAgain(): void {
  setPrinting({ found: [] });
  aimAtMark();
}
/** Saves the drawing with its marks as a file for the printer; the core asks where to. */
export const savePrint = () =>
  call("doc.print_sheet", { marks: get(printMarks), first: get(printFirst) }).then(() => notice.set(null), (failure) => notice.set(messageOf(failure)));

/** The step of an arrow of the panel, in mm. */
export const jogStep = writable(1);

/** How long an arrow is held before the head goes on, and how often a step is sent then, in ms. */
const JOG_HOLD_MS = 400;
const JOG_REPEAT_MS = 150;
let jogTimers: { hold?: ReturnType<typeof setTimeout>; repeat?: ReturnType<typeof setInterval> } = {};
/** Steps were sent again because the arrow was held, so letting go must stop what is left of them. */
let jogHeld = false;

/** The timers of a held arrow end, and nothing is sent. */
function endJog(): void {
  clearTimeout(jogTimers.hold);
  clearInterval(jogTimers.repeat);
  jogTimers = {};
}

/**
 * An arrow goes down: the head moves by one step, and when the arrow stays down it goes on, a step
 * after a step. Short steps and not one long move: the laser has no limit switches, and if the
 * message that the arrow was let go were lost, a long move would run the head into its frame.
 */
export function startJog(direction: Direction): void {
  endJog();
  jogHeld = false;
  const step = () => {
    if (server === null || !get(buttons).canJog) return endJog();
    server.send({ type: "Jog", ...jogVector(direction, get(jogStep)) });
  };
  if (server === null || !get(buttons).canJog) return;
  step();
  jogTimers.hold = setTimeout(() => {
    jogHeld = true;
    step();
    jogTimers.repeat = setInterval(step, JOG_REPEAT_MS);
  }, JOG_HOLD_MS);
}

/** The arrow is let go. A single step is carried out to its end; a held arrow stops at once. */
export function stopJog(): void {
  endJog();
  if (jogHeld && server !== null) server.send({ type: "JogCancel" });
  jogHeld = false;
}

/** Homing moves the machine to its switches, so it is asked for first, like Start. */
export function askHome(): void {
  notice.set(null);
  confirmingHome.set(get(buttons).canHome);
}

export function cancelHome(): void {
  confirmingHome.set(false);
}

export function confirmHome(): void {
  const allowed = server !== null && get(confirmingHome) && get(buttons).canHome;
  confirmingHome.set(false);
  if (allowed) server!.send({ type: "Home" });
}

/** The place of the head becomes the origin of the drawing. */
export function setOrigin(): void {
  originHolds.set(false);
  outlinedKey.set(null);
  command("SetOrigin", "canSetOrigin");
}
/** The tip of the tool, found by hand on the material, becomes the zero of Z. */
export const setZeroZ = () => command("SetZeroZ", "canZ");
/** The tool goes down onto the plate of the probe, and the zero of Z is set from there. */
export const probeZ = () => command("ProbeZ", "canZ");
/** The tool moves up (1) or down (-1) by the step of the arrows. One step for a press: a tool that went on down would break. */
export function jogZ(sign: 1 | -1): void {
  if (server !== null && get(buttons).canZ) server.send({ type: "JogZ", dz: sign * get(jogStep) });
}

/** The English texts of the dialogs that the core opens. */
const DIALOG_TEXTS = [
  "Open project",
  "Save project",
  "Save the sheet for the printer",
  "Rezik project",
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

/** Selects these objects, or adds them to the selection and takes away those that were in it. */
export function select(ids: number[], additive = false): void {
  if (!additive) {
    selection.set(ids);
    return;
  }
  selection.update((now) => {
    const toggled = ids.filter((id) => !now.includes(id));
    return [...now.filter((id) => !ids.includes(id)), ...toggled];
  });
}

export function selectAll(): void {
  selection.set(get(document)?.order ?? []);
}

/** Selects the object on top under the point (mm), with `additive` like Shift. A click on nothing clears the selection. */
export async function pickAt(x: number, y: number, tolerance: number, additive: boolean): Promise<number | null> {
  try {
    const hit = await call<number | null>("doc.pick", { x, y, tolerance });
    if (hit === null) {
      if (!additive) selection.set([]);
    } else {
      select([hit], additive);
    }
    return hit;
  } catch (failure) {
    notice.set(messageOf(failure));
    return null;
  }
}

/** Selects the objects that lie wholly inside the box. */
export async function pickInside([x0, y0, x1, y1]: Box, additive: boolean): Promise<void> {
  try {
    const ids = await call<number[]>("doc.pick_inside", { x0, y0, x1, y1 });
    if (additive) selection.update((now) => [...now, ...ids.filter((id) => !now.includes(id))]);
    else selection.set(ids);
  } catch (failure) {
    notice.set(messageOf(failure));
  }
}

/** The selected objects with this matrix after the one each has, as one step of undo. */
export async function transformSelection(matrix: Matrix): Promise<void> {
  const ids = get(selection);
  if (ids.length > 0) await edit("doc.transform", { ids, matrix });
}

export const nudge = (dx: number, dy: number) => transformSelection(translate(dx, dy));

/** Mirrors the selection about its middle: `horizontal` swaps left and right. */
export async function mirror(direction: "horizontal" | "vertical"): Promise<void> {
  const box = get(selectionBox);
  if (box === null) return;
  const [cx, cy] = [(box[0] + box[2]) / 2, (box[1] + box[3]) / 2];
  await transformSelection(direction === "horizontal" ? scaleAbout(-1, 1, cx, cy) : scaleAbout(1, -1, cx, cy));
}

/** A new place or size of the selection, from the panel. A size of nothing is refused. */
export async function setFrame(patch: Partial<Frame>, keepRatio: boolean): Promise<void> {
  const box = get(selectionBox);
  const matrix = box === null ? null : reframe(box, patch, keepRatio, startCorner(get(snapshot).settings));
  if (matrix !== null) await transformSelection(matrix);
}

/** The angle of the selection: of its one object, or 0 for several. */
export const selectionAngle = derived([document, selection], ([$document, $selection]) => {
  const only = $selection.length === 1 ? $document?.objects.get($selection[0]) : undefined;
  return only === undefined ? 0 : angleOf(only.transform);
});

/** Turns the selection about its middle to this angle in degrees. */
export async function setAngle(degrees: number): Promise<void> {
  const box = get(selectionBox);
  if (box === null || !Number.isFinite(degrees)) return;
  await transformSelection(turnTo(box, get(selectionAngle), degrees));
}

export async function deleteSelection(): Promise<void> {
  const ids = get(selection);
  if (ids.length > 0) await edit("doc.remove", { ids });
}

/** Copies of the selection in the same place, which are then selected. */
export async function duplicateSelection(): Promise<void> {
  const ids = get(selection);
  if (ids.length > 0) await edit("doc.duplicate", { ids });
}

/** The selection in rows and columns with a gap, from where it is away from the corner of the head. */
export async function repeatSelection(columns: number, rows: number, gap: number): Promise<void> {
  const [ids, box] = [get(selection), get(selectionBox)];
  if (box === null) return;
  const corner = startCorner(get(snapshot).settings);
  const [dx, dy] = [(box[2] - box[0] + gap) * (corner.right ? -1 : 1), (box[3] - box[1] + gap) * (corner.bottom ? -1 : 1)];
  await edit("doc.repeat", { ids, columns, rows, dx, dy });
}

export type Alignment = "left" | "centerx" | "right" | "top" | "centery" | "bottom";

export async function alignSelection(how: Alignment): Promise<void> {
  const ids = get(selection);
  if (ids.length > 0) await edit("doc.align", { ids, how });
}

export async function distributeSelection(axis: "horizontal" | "vertical"): Promise<void> {
  const ids = get(selection);
  if (ids.length > 0) await edit("doc.distribute", { ids, axis });
}

/** A shape on the active layer, which is made first if the project has none. The new shape is selected. */
export async function addShape(shape: "rectangle" | "ellipse" | "line", x: number, y: number, width: number, height: number): Promise<void> {
  if (get(activeLayer) === null && (await addLayer(`${get(t)("Layer")} 1`)) === null) return;
  await edit("doc.add_shape", { shape, layer: get(activeLayer), x, y, width, height });
  tool.set("select");
}

/** The text that is being written, or null. */
export const textEdit = writable<TextEdit | null>(null);
/** The names of the fonts of this computer, or null until they are known. */
export const fonts = writable<string[] | null>(null);
const FONT = "rezik.font";

/** Looks for the fonts once, and gives the one for a new text. */
export async function loadFonts(): Promise<string> {
  try {
    if (get(fonts) === null) fonts.set(await call<string[]>("text.fonts"));
  } catch (failure) {
    notice.set(messageOf(failure));
  }
  return firstFont(get(fonts) ?? [], globalThis.localStorage?.getItem(FONT) ?? null);
}

/** A new text whose first line begins there, in mm. */
export function newText(x: number, y: number): void {
  const open = get(textEdit);
  // Another click only moves the text that is being written.
  textEdit.set({ form: open !== null && !("id" in open) ? open.form : NEW_TEXT, x, y });
}

/** Opens the text of an object; does nothing for another object. */
export function changeText(id: number): void {
  const text = get(document)?.objects.get(id)?.text;
  if (text) textEdit.set({ form: formOf(text), id });
}

/** The curves of a text, or why there are none. */
export const textOutline = (text: TextView) => call<TextOutline>("text.outline", text).catch(messageOf);

export async function saveText(at: TextEdit, text: TextView): Promise<void> {
  if (!("id" in at) && get(activeLayer) === null && (await addLayer(`${get(t)("Layer")} 1`)) === null) return;
  const place = "id" in at ? { id: at.id } : { layer: get(activeLayer), x: at.x, y: at.y };
  if ((await edit("doc.set_text", { text, ...place })) === null) return;
  globalThis.localStorage?.setItem(FONT, text.font);
  textEdit.set(null);
  tool.set("select");
}

/** The tabs of an object by hand, in mm of the drawing. */
export const setTabs = (id: number, points: [number, number][]) => edit("doc.set_tabs", { items: [{ id, points }] });

/** The objects of a layer lose their tabs by hand, and the layer places them again. */
export async function placeTabsAgain(layer: number): Promise<void> {
  const own = [...(get(document)?.objects.values() ?? [])].filter((object) => object.layer === layer && object.tabs);
  if (own.length > 0) await edit("doc.set_tabs", { items: own.map(({ id }) => ({ id, points: null })) });
}

export const addLayer = (name: string) => withNewLayers(() => edit("doc.add_layer", { name }));
export const moveLayer = (id: number, to: number) => edit("doc.move_layer", { id, to });
export const removeLayer = (id: number) => edit("doc.remove_layer", { id });

export async function moveSelectionToLayer(layer: number): Promise<void> {
  const ids = get(selection);
  if (ids.length > 0) await edit("doc.move_to_layer", { ids, layer });
}

/** Does what a key says; see `actionOf`. */
export async function runKey(action: Action): Promise<void> {
  if (action === "undo") await undo();
  else if (action === "redo") await redo();
  else if (action === "delete") await deleteSelection();
  else if (action === "duplicate") await duplicateSelection();
  else if (action === "select-all") selectAll();
  else if (action === "escape") {
    selection.set([]);
    textEdit.set(null);
    tool.set("select");
  } else await nudge(action.nudge[0], action.nudge[1]);
}


