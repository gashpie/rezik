// The smoke test of the desktop application: it works the real user interface, as a user would,
// from opening a drawing to the end of a job on a fake machine. It runs only when the shell says
// `VOJETO_MODE=smoke`, and any failure ends the process with a code that CI sees.

/** The drawing of the test: a square of 10 mm on the layer `outline`, like the sample of the core. */
const SVG = `<svg xmlns="http://www.w3.org/2000/svg" width="20mm" height="20mm" viewBox="0 0 20 20">
  <g id="outline"><path d="M 5 5 H 15 V 15 H 5 Z"/></g></svg>`;

/** Waits until `look` finds something, and says what was missing if it does not in time. */
async function until<T>(what: string, look: () => T | null | undefined | false, ms = 15_000): Promise<T> {
  const deadline = Date.now() + ms;
  for (;;) {
    const found = look();
    if (found) return found;
    if (Date.now() > deadline) throw new Error(`smoke test: ${what} did not appear`);
    await new Promise((resolve) => setTimeout(resolve, 50));
  }
}

const find = <T extends Element>(selector: string) => document.querySelector<T>(`[data-test="${selector}"]`);

/** A button that is there and not disabled. */
const button = (name: string) => () => {
  const element = find<HTMLButtonElement>(name);
  return element !== null && !element.disabled ? element : null;
};

/** A second drawing, on another layer. */
const MARKS = `<svg xmlns="http://www.w3.org/2000/svg" width="40mm" height="20mm" viewBox="0 0 40 20">
  <g id="marks"><path d="M 20 2 H 35"/></g></svg>`;

/** Gives the file input a file, as if the user had chosen it. */
function importFile(name: string, text: string): void {
  const input = find<HTMLInputElement>("file")!;
  const files = new DataTransfer();
  files.items.add(new File([text], name, { type: "image/svg+xml" }));
  input.files = files.files;
  input.dispatchEvent(new Event("change", { bubbles: true }));
}

export async function smoke(): Promise<void> {
  // Open the drawing as if the user had chosen the file.
  await until("the file input", () => find<HTMLInputElement>("file"));
  importFile("square.svg", SVG);

  // The layer is there and is off, so nothing can be prepared yet. Switch it on and prepare the job.
  const row = await until("the layer outline", () => find("layer-outline"));
  if (find<HTMLButtonElement>("prepare")?.disabled !== true) throw new Error("smoke test: a job can be prepared with all layers off");
  row.querySelector<HTMLInputElement>('[data-test="enabled"]')!.click();
  await until("the layer switched on", () => find<HTMLButtonElement>("prepare")?.disabled === false);

  // The project is saved (a test mode saves without a dialog, to a file of its own), a new one is
  // started, and the saved one is opened again with the layer still switched on.
  (await until("the Save button", button("save"))).click();
  await until("the saved project", () => find("title")?.getAttribute("data-dirty") === "false");
  (await until("the New button", button("new"))).click();
  await until("an empty project", () => find("layer-outline") === null);
  (await until("the Open button", button("open"))).click();
  const opened = await until("the opened project", () => find("layer-outline"));
  if (!opened.querySelector<HTMLInputElement>('[data-test="enabled"]')?.checked) {
    throw new Error("smoke test: the layer is off in the opened project");
  }
  // The editor: a second drawing, everything selected by its key, moved by a value of the panel
  // and the move undone, and a rectangle drawn with the mouse.
  importFile("marks.svg", MARKS);
  await until("the second drawing", () => find("layer-marks"));
  window.dispatchEvent(new KeyboardEvent("keydown", { key: "a", ctrlKey: true, bubbles: true }));
  // The import selected its own object, so the panel is there already: wait until it shows both.
  await until("both objects selected", () => find("selected-count")?.getAttribute("data-count") === "2");
  const x = find<HTMLInputElement>("frame-x")!;
  const before = x.value;
  // The value that the test types is in the field at once; the core has moved the selection only
  // when the revision of the document has grown.
  const revision = () => Number(find("title")?.getAttribute("data-revision"));
  const unmoved = revision();
  x.value = "50";
  x.dispatchEvent(new Event("change", { bubbles: true }));
  await until("the moved selection", () => revision() > unmoved && find<HTMLInputElement>("frame-x")?.value === "50");
  const moved = revision();
  (await until("the Undo button", button("undo"))).click();
  await until("the undo done", () => revision() > moved);
  await until("the move undone", () => find<HTMLInputElement>("frame-x")?.value === before).catch((failure) => {
    throw new Error(`${failure}: X is ${find<HTMLInputElement>("frame-x")?.value}, it was ${before}`);
  });
  (await until("the rectangle tool", button("tool-rectangle"))).click();
  const preview = await until("the canvas", () => find<HTMLCanvasElement>("preview"));
  const area = preview.getBoundingClientRect();
  const at = (dx: number, dy: number) => ({ clientX: area.left + dx, clientY: area.top + dy, pointerId: 1, bubbles: true });
  preview.dispatchEvent(new PointerEvent("pointerdown", { ...at(200, 200), button: 0 }));
  preview.dispatchEvent(new PointerEvent("pointermove", { ...at(320, 260), buttons: 1 }));
  preview.dispatchEvent(new PointerEvent("pointerup", at(320, 260)));
  await until("the drawn rectangle selected", () => Number(find<HTMLInputElement>("frame-width")?.value) > 1);
  await until("the select tool again", () => find("tool-select")?.classList.contains("active") === true);

  // A quick click on the rectangle (let go while the core is still asked which object it is), then
  // the mouse moves with no button: nothing may follow it.
  const placed = find<HTMLInputElement>("frame-x")!.value;
  preview.dispatchEvent(new PointerEvent("pointerdown", { ...at(260, 230), button: 0 }));
  preview.dispatchEvent(new PointerEvent("pointerup", at(260, 230)));
  await new Promise((resolve) => setTimeout(resolve, 300));
  preview.dispatchEvent(new PointerEvent("pointermove", { ...at(400, 400), buttons: 0 }));
  // A stray release, which would end a drag that was left hanging and so move the selection.
  preview.dispatchEvent(new PointerEvent("pointerup", at(400, 400)));
  await new Promise((resolve) => setTimeout(resolve, 300));
  const after = find<HTMLInputElement>("frame-x")?.value;
  if (after !== placed) throw new Error(`smoke test: a quick click dragged the selection from ${placed} to ${after}`);

  (await until("the Prepare button", button("prepare"))).click();
  await until("the prepared job", () => find("prepared"));

  // Nothing can be started before a machine is connected. Choose the fake one and connect.
  if (find<HTMLButtonElement>("start")?.disabled !== true) throw new Error("smoke test: Start is possible without a machine");
  const port = await until("the fake port", () => {
    const select = find<HTMLSelectElement>("port");
    return select !== null && [...select.options].some((o) => o.value === "fake:laser") ? select : null;
  });
  port.value = "fake:laser";
  port.dispatchEvent(new Event("change", { bubbles: true }));
  (await until("the Connect button", button("connect"))).click();
  await until("the connection", () => find("connection")?.getAttribute("data-state") === "Connected");

  // A job starts only from an origin that was set in this connection.
  await until("the state of the machine", () => find("machine-state")?.getAttribute("data-state") === "Idle");
  if (find<HTMLButtonElement>("start")?.disabled !== true) throw new Error("smoke test: Start is possible before the origin is set");
  (await until("the Set origin button", button("set-origin"))).click();
  await until("the origin", () => find("origin")?.getAttribute("data-state") === "set");

  // Start asks first, then cuts.
  (await until("the Start button", button("start"))).click();
  (await until("the confirmation", button("confirm"))).click();
  await until("the end of the job", () => find("job-state")?.getAttribute("data-state") === "Finished", 30_000);

  // A machine that hangs up in the middle of a job, like a pulled cable: the panel of the machine
  // must say that it is lost, and not only the panel of the job that it failed. The fake machine
  // that closes its line after 3 replies is not in the list of ports, so it is added for the test.
  (await until("the Disconnect button", button("disconnect"))).click();
  await until("no connection", () => find("connection")?.getAttribute("data-state") === "Disconnected");
  const select = await until("the port list", () => find<HTMLSelectElement>("port"));
  const hangs = new Option("fake:laser?drop=3", "fake:laser?drop=3");
  select.add(hangs);
  select.value = hangs.value;
  select.dispatchEvent(new Event("change", { bubbles: true }));
  (await until("the Connect button", button("connect"))).click();
  await until("the connection", () => find("connection")?.getAttribute("data-state") === "Connected");
  // The new connection does not know the origin of the old one.
  await until("no origin", () => find("origin")?.getAttribute("data-state") === "none");
  (await until("the Set origin button", button("set-origin"))).click();
  await until("the origin", () => find("origin")?.getAttribute("data-state") === "set");
  (await until("the Start button", button("start"))).click();
  (await until("the confirmation", button("confirm"))).click();
  const lost = await until("the lost machine", () => {
    const connection = find("connection");
    return connection?.getAttribute("data-state") === "Lost" ? connection : null;
  });
  // The panel says that the machine is lost, and why. The reason depends on the timing (the end of
  // the line when reading, or a failed write), so only its being there is checked.
  const said = lost.textContent?.trim() ?? "";
  if (!/: \S/.test(said)) throw new Error(`smoke test: the panel of the machine says "${said}" with no reason`);
  await until("the failed job", () => find("job-state")?.getAttribute("data-state") === "Failed");
  if (find<HTMLButtonElement>("start")?.disabled !== true) throw new Error("smoke test: Start is possible with a lost machine");
}
