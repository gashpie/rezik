// The smoke test of the desktop application: it works the real user interface, as a user would,
// from opening a drawing to the end of a job on a fake machine. It runs only when the shell says
// `REZIK_MODE=smoke`, and any failure ends the process with a code that CI sees.

/** The drawing of the test: a square of 10 mm on the layer `outline`, like the sample of the core. */
const SVG = `<svg xmlns="http://www.w3.org/2000/svg" width="20mm" height="20mm" viewBox="0 0 20 20">
  <g id="outline"><path d="M 5 5 H 15 V 15 H 5 Z"/></g></svg>`;

/** Waits until `look` finds something, and says what was missing if it does not in time. */
async function until<T>(what: string, look: () => T | null | undefined | false, ms = 15_000): Promise<T> {
  const deadline = Date.now() + ms;
  for (;;) {
    const found = look();
    if (found) return found;
    if (Date.now() > deadline) {
      // What the application told the user, which often says why.
      const notice = find("notice")?.firstChild?.textContent?.trim();
      throw new Error(`smoke test: ${what} did not appear${notice ? ` (the application says: ${notice})` : ""}`);
    }
    await new Promise((resolve) => setTimeout(resolve, 50));
  }
}

const find = <T extends Element>(selector: string) => document.querySelector<T>(`[data-test="${selector}"]`);

/** Grows with every change of the drawing. */
const revision = () => Number(find("title")?.getAttribute("data-revision"));

/** A button that is there and not disabled. */
const button = (name: string) => () => {
  const element = find<HTMLButtonElement>(name);
  return element !== null && !element.disabled ? element : null;
};

/** Chooses a layer in the list, and gives its settings. */
async function settingsOf(layer: string): Promise<HTMLElement> {
  (await until(`the layer ${layer}`, () => find(`layer-${layer}`))).querySelector<HTMLButtonElement>('[data-test="choose"]')!.click();
  return until(`the settings of the layer ${layer}`, () => find<HTMLElement>(`kind-${layer}`));
}

/** Where the bar at the bottom says that the head is, once it counts from the origin. */
function headFromOrigin(): [number, number] | null {
  if (find("position")?.getAttribute("data-from") !== "origin") return null;
  return [Number(find("axis-x")?.getAttribute("data-value")), Number(find("axis-y")?.getAttribute("data-value"))];
}

/** A second drawing, on another layer. */
const MARKS = `<svg xmlns="http://www.w3.org/2000/svg" width="40mm" height="20mm" viewBox="0 0 40 20">
  <g id="marks"><path d="M 20 2 H 35"/></g></svg>`;

/** A plate of 30 by 20 mm with a hole, on a layer of its own. */
const PLATE = `<svg xmlns="http://www.w3.org/2000/svg" width="80mm" height="30mm" viewBox="0 0 80 30">
  <g id="plate"><path d="M 45 5 H 75 V 25 H 45 Z"/><path d="M 50 10 H 55 V 15 H 50 Z"/></g></svg>`;

/** An image of 12 by 8 pixels in shades of grey (`crates/cam/tests/images/shades-12x8.png`), as base64. */
const PNG = "iVBORw0KGgoAAAANSUhEUgAAAAwAAAAICAAAAADoj0EtAAAAIElEQVR42mNgENdziy3pXrTz4ov/DERy/v/HzUEAFBkAjog7gDQis60AAAAASUVORK5CYII=";

/** Gives the file input a file, as if the user had chosen it. */
function importFile(name: string, content: BlobPart, type = "image/svg+xml"): void {
  const input = find<HTMLInputElement>("file")!;
  const files = new DataTransfer();
  files.items.add(new File([content], name, { type }));
  input.files = files.files;
  input.dispatchEvent(new Event("change", { bubbles: true }));
}

/** The field of the settings window with this name. */
const setting = (name: string) => find<HTMLInputElement>(`settings-${name}`);

/** The settings of the machine go to the server and come back: a speed of jogging that is typed is there when the window opens again. */
async function settings(): Promise<void> {
  (await until("the Settings button", button("open-settings"))).click();
  const feed = await until("the settings window", () => (setting("jog-feed")));
  const save = find<HTMLButtonElement>("settings-save")!;
  // What is not a number cannot be saved.
  feed.value = "fast";
  feed.dispatchEvent(new Event("input", { bubbles: true }));
  await until("Save refused for a speed that is no number", () => save.disabled);
  feed.value = "2500";
  feed.dispatchEvent(new Event("input", { bubbles: true }));
  await until("Save allowed again", () => !save.disabled);
  save.click();
  await until("the settings window closed", () => find("settings") === null);
  // The window shows what the server holds, so it is asked until the server has answered.
  await settingShown("the saved speed of jogging", "jog-feed", (field) => field.value === "2500");
}

/**
 * Waits until the settings show what the server holds.
 */
async function settingShown(what: string, name: string, wanted: (field: HTMLInputElement) => boolean): Promise<void> {
  // The page reads the settings when it opens, so it is closed and opened until they are there.
  await until(what, () => {
    const field = setting(name);
    if (field !== null && wanted(field)) return true;
    find<HTMLButtonElement>(field === null ? "open-settings" : "settings-cancel")!.click();
    return false;
  });
  find<HTMLButtonElement>("settings-cancel")!.click();
  await until("the settings closed", () => find("settings") === null);
}

/**
 * Three pieces of a plate with a hole are laid out on the material; then one step of
 * undo puts the plate back, and another one takes it away.
 */
async function nestThree(): Promise<void> {
  const count = () => find("selected-count")?.getAttribute("data-count");
  importFile("plate.svg", PLATE);
  await until("the plate with its hole", () => count() === "2" && find("layer-plate"));
  find("layer-plate")!.querySelector<HTMLInputElement>('[data-test="enabled"]')!.click();
  await until("the layer of the plate switched on", () => find("layer-plate")?.querySelector<HTMLInputElement>('[data-test="enabled"]')?.checked);
  find<HTMLButtonElement>("nest-open")!.click();
  await until("the fields of the layout", () => find("nest"));
  const set = (name: string, value: string) => {
    const field = find<HTMLInputElement>(`nest-${name}`)!;
    field.value = value;
    field.dispatchEvent(new Event("change", { bubbles: true }));
  };
  // The free edge leaves nothing of so little material.
  set("width", "8");
  await until("a nesting refused for the free edge", () => find<HTMLButtonElement>("nest-start")?.disabled === true);
  set("width", "100");
  set("pieces", "3");
  set("seconds", "1");
  const before = revision();
  (await until("the button that lays out", button("nest-start"))).click();
  await until("the layout", () => revision() > before && find("nest-length"));
  if (count() !== "6") throw new Error(`smoke test: the layout has ${count()} objects and not 6`);
  // It is where the panel says: at the free edge from the origin.
  const corner = Number(find<HTMLInputElement>("frame-x")?.value);
  if (Math.abs(corner - 5) > 0.2) throw new Error(`smoke test: the layout begins at ${corner} and not at the free edge`);
  find<HTMLButtonElement>("nest-open")!.click();
  const undone = async (what: string, done: () => unknown) => {
    const laid = revision();
    (await until("the Undo button", button("undo"))).click();
    await until(what, () => revision() > laid && done());
  };
  await undone("the layout undone", () => count() === "2");
  await undone("the layer off again", () => true);
  await undone("the plate undone", () => find("layer-plate") === null);
}

/** The test of a material: a small grid is cut, a square is clicked, and the material has its values. The drawing stays. */
async function testMaterial(): Promise<void> {
  const before = revision();
  (await until("the link to the test of a material", button("material-test-open"))).click();
  for (const [name, value] of [["powers", "2"], ["feeds", "2"], ["width", "30"], ["height", "30"], ["feedFrom", "3000"], ["feedTo", "6000"]]) {
    const field = await until(`the field ${name}`, () => find<HTMLInputElement>(`test-${name}`));
    field.value = value;
    field.dispatchEvent(new Event("input", { bubbles: true }));
  }
  await until("the size of the small grid", () => find("test-size")?.textContent?.includes("30 ×"));
  (await until("the button that cuts the test", button("test-cut"))).click();
  (await until("the confirmation of the test", button("test-confirm"))).click();
  (await until("the square of the grid", button("square-100-3000"), 30_000)).click();
  (await until("the button that saves the values of the square", button("test-save"))).click();
  (await until("the end of the test", button("test-finish"))).click();
  if (revision() !== before) throw new Error("smoke test: the test of a material changed the drawing");
}

/** A text is written at a click and changed, and is taken back. A computer of the CI may have no fonts. */
async function testText(): Promise<void> {
  const start = revision();
  (await until("the tool for a text", button("tool-text"))).click();
  const canvas = await until("the canvas", () => find("preview"));
  const { left, top } = canvas.getBoundingClientRect();
  canvas.dispatchEvent(new PointerEvent("pointerdown", { clientX: left + 200, clientY: top + 200, button: 0, buttons: 1, bubbles: true }));
  const fonts = await until("the list of the fonts", () => {
    const list = find<HTMLSelectElement>("text-font");
    return list?.disabled === false ? list : null;
  });
  if (fonts.options.length === 0) {
    find<HTMLButtonElement>("text-cancel")!.click();
    find<HTMLButtonElement>("tool-select")!.click();
    return;
  }
  const write = async (content: string) => {
    const field = await until("the field of the text", () => find<HTMLInputElement>("text-content"));
    const before = revision();
    field.value = content;
    field.dispatchEvent(new Event("input", { bubbles: true }));
    (await until("the button that keeps the text", button("text-save"))).click();
    await until("the text in the drawing", () => revision() > before && find("text") === null);
  };
  await write("Rezik\n30 mm");
  (await until("the button that changes the text", button("text-change"))).click();
  await write("Rezik");
  for (let steps = revision() - start, k = 0; k < steps; k++) {
    const before = revision();
    (await until("Undo", button("undo"))).click();
    await until("the undo of the text", () => revision() > before);
  }
}

/** One run of the calibration guide on the fake machine: the pattern is cut, and the answer is that it lies upside down. */
async function calibrateUpsideDown(size: number | null = null): Promise<void> {
  const step = () => find("calibration")?.getAttribute("data-step");
  (await until("the Calibrate button", button("open-calibration"))).click();
  if (size !== null) {
    // A pattern of another size: the room that it needs is said, and a size that cannot be is refused.
    const field = await until("the size of the pattern", () => find<HTMLInputElement>("calibration-size"));
    const type = (value: string) => {
      field.value = value;
      field.dispatchEvent(new Event("input", { bubbles: true }));
    };
    type("10");
    await until("a pattern of 10 mm refused", () => find("calibration-size-bad") !== null && find<HTMLButtonElement>("calibration-cut")!.disabled);
    type(String(size));
    await until("the room for the pattern", () => find("calibration-room")?.textContent?.includes(String(size + 10)));
  }
  (await until("the button that cuts the pattern", button("calibration-cut"))).click();
  (await until("the confirmation of the pattern", button("calibration-confirm"))).click();
  await until("the pattern cut and the pictures", () => step() === "look" && find("calibration-picture-7") !== null, 30_000);
  // Nothing is saved before a picture is chosen.
  if (!find<HTMLButtonElement>("calibration-apply")!.disabled) throw new Error("smoke test: a calibration can be saved without a picture");
  // The third picture is the pattern mirrored top to bottom.
  find<HTMLButtonElement>("calibration-picture-2")!.click();
  if (size !== null && find<HTMLInputElement>("calibration-long")!.value !== String(size)) throw new Error("smoke test: the measures do not start at the size that was cut");
  (await until("the button that saves the calibration", button("calibration-apply"))).click();
  await until("the calibration saved", () => {
    const problem = find("calibration-problem")?.textContent?.trim();
    if (problem) throw new Error(`smoke test: the calibration says: ${problem}`);
    return step() === "done";
  });
  find<HTMLButtonElement>("calibration-finish")!.click();
}

/** The page of the application says the licence, which comes from the core. */
async function about(): Promise<void> {
  (await until("the About button", button("open-about"))).click();
  await until("the licence", () => /MIT OR Apache-2\.0/.test(find("about-licence")?.textContent ?? ""));
  find<HTMLButtonElement>("settings-close")!.click();
  await until("the page closed", () => find("settings") === null);
}

export async function smoke(): Promise<void> {
  await about();
  await settings();
  // Open the drawing as if the user had chosen the file.
  await until("the file input", () => find<HTMLInputElement>("file"));
  importFile("square.svg", SVG);

  // The layer is there and is off. Switch it on.
  const row = await until("the layer outline", () => find("layer-outline"));
  const imported = revision();
  row.querySelector<HTMLInputElement>('[data-test="enabled"]')!.click();
  await until("the layer switched on", () => Number(find("title")?.getAttribute("data-revision")) > imported);

  // A material is made, and the values of the layer are kept in it at the server, for the layer that comes later.
  const type = (field: HTMLInputElement, value: string, event: string) => {
    field.value = value;
    field.dispatchEvent(new Event(event, { bubbles: true }));
  };
  type((await settingsOf("outline")).querySelector<HTMLInputElement>('[data-test="power_percent"]')!, "35", "change");
  const source = (layer: string) => find(`kind-${layer}`)?.querySelector('[data-test="values"]')?.getAttribute("data-source");
  await until("the power of the layer in the core", () => find("layer-outline")?.textContent?.includes("35 %"));
  type(find<HTMLSelectElement>("material")! as unknown as HTMLInputElement, "add", "change");
  type((await until("the name of the material", () => find<HTMLInputElement>("material-name")))!, "Smoke board", "input");
  (await until("the button that adds the material", button("material-add"))).click();
  await until("the material in the list", () => find("material")?.textContent?.includes("Smoke board"));
  // The power was typed, so it stays the layer's own until it is saved.
  await until("the own values of the layer", () => source("outline") === "own");
  (await until("the button that saves into the material", button("values-keep"))).click();
  await until("the layer that follows the material", () => source("outline") === "material");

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
  const marks = await settingsOf("marks");
  await until("the values of the material in the new layer", () => marks.querySelector('[data-test="has-power_percent"]')?.textContent?.includes("35"));
  window.dispatchEvent(new KeyboardEvent("keydown", { key: "a", ctrlKey: true, bubbles: true }));
  // The import selected its own object, so the panel is there already: wait until it shows both.
  await until("both objects selected", () => find("selected-count")?.getAttribute("data-count") === "2");
  const x = find<HTMLInputElement>("frame-x")!;
  const before = x.value;
  // The value that the test types is in the field at once; the core has moved the selection only
  // when the revision of the document has grown.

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
  await nestThree();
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

  // The rectangle was drawn in pixels, which are other millimetres in a window of another size (on a
  // Wayland session it came to lie above the origin and moved the corner of the job). It is put at a
  // place in millimetres, so that what follows does not depend on the window.
  // It is drawn twice as wide as high, so 20 mm wide is 10 mm high; it lies 30 to 40 mm below the
  // origin (y counts up), out of the way of the image, which comes above the origin.
  for (const [field, value] of [["frame-width", "20"], ["frame-x", "60"], ["frame-y", "-40"]]) {
    const input = find<HTMLInputElement>(field)!;
    const drawn = revision();
    input.value = value;
    input.dispatchEvent(new Event("change", { bubbles: true }));
    await until(`the rectangle placed (${field})`, () => revision() > drawn && find<HTMLInputElement>(field)?.value === value);
  }


  // Nothing can be started before a machine is connected. Choose the fake one and connect.
  if (button("start")() !== null) throw new Error("smoke test: Start is possible without a machine");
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
  if (button("start")() !== null) throw new Error("smoke test: Start is possible before the origin is set");
  (await until("the Set origin button", button("set-origin"))).click();
  await until("the origin", () => find("origin")?.getAttribute("data-state") === "set");

  // Start asks first, then cuts.
  (await until("the Start button", button("start"))).click();
  (await until("the confirmation", button("confirm"))).click();
  await until("the end of the job", () => find("job-state")?.getAttribute("data-state") === "Finished", 30_000);
  if (find("took") === null) throw new Error("smoke test: the finished job does not say how long it took");

  // The head goes back to the origin, and from there it is moved with an arrow of the panel, by the
  // step that is chosen.
  const fromOrigin = (x: number, y: number) => () => {
    const at = headFromOrigin();
    return at !== null && Math.abs(at[0] - x) < 0.05 && Math.abs(at[1] - y) < 0.05;
  };
  (await until("the Go to origin button", button("go-to-origin"))).click();
  await until("the head at the origin", fromOrigin(0, 0));
  (await until("the steps of jogging", () => find<HTMLInputElement>("jog-step-10"))).click();
  const goRight = async () => {
    const right = await until("the arrow to the right", button("jog-right"));
    right.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true }));
    right.dispatchEvent(new PointerEvent("pointerup", { bubbles: true }));
  };
  await goRight();
  await until("the head 10 mm to the right", fromOrigin(10, 0));
  (await until("the Go to origin button", button("go-to-origin"))).click();
  await until("the head at the origin again", fromOrigin(0, 0));

  // The calibration guide: a pattern that lies upside down inverts y, and the same answer once more
  // (the machine now really cuts upside down) turns it back.
  await calibrateUpsideDown();
  await settingShown("y inverted by the calibration", "invert-y", (field) => field.checked);
  await calibrateUpsideDown();
  await settingShown("y as before after the second calibration", "invert-y", (field) => !field.checked);

  await testMaterial();
  await testText();
  await until("the new values offered to the layers", () => find("material-changed"));
  (await until("the button that takes them", button("material-take"))).click();
  await until("the values of the square in the layer", () => find("material-changed") === null);

  // An image is imported: it comes on a layer of its own that engraves, and is off.
  importFile("shades.png", Uint8Array.from(atob(PNG), (c) => c.charCodeAt(0)), "image/png");
  const image = await until("the layer of the image", () => find("layer-image"));
  const kindOf = (layer: string) => find(`kind-${layer}`)?.querySelector<HTMLSelectElement>('[data-test="kind"]');
  await settingsOf("image");
  if (kindOf("image")?.value !== "engrave") throw new Error(`smoke test: the layer of the image is "${kindOf("image")?.value}", not an engraving`);
  const off = revision();
  image.querySelector<HTMLInputElement>('[data-test="enabled"]')!.click();
  await until("the layer of the image switched on", () => revision() > off);
  // The material has no values for an engraving, so nothing starts until they are typed.
  await until("the values that are missing", () => source("image") === "missing" && button("start")() === null);
  (await until("the button that types the values", button("values-own"))).click();
  await until("the own values of the image", () => source("image") === "own");
  // Its shading is changed, and the core gives the new one back.
  const shading = await until("the shading", () => find("kind-image")?.querySelector<HTMLSelectElement>('[data-test="shading"]'));
  // A control shows what was typed at once, so the answer of the core is awaited by the revision.
  const changed = async (what: string, control: HTMLInputElement | HTMLSelectElement, value: string) => {
    const before = revision();
    control.value = value;
    control.dispatchEvent(new Event("change", { bubbles: true }));
    await until(what, () => revision() > before);
  };
  await changed("the shading of the core", shading, "grey");
  if (find("kind-image")?.querySelector<HTMLSelectElement>('[data-test="shading"]')?.value !== "grey") {
    throw new Error("smoke test: the core did not keep the shading");
  }
  // The image is made 24 mm wide, and it is drawn: the canvas gets many pixels in shades of grey,
  // which the lines of the drawing (in the colours of their layers) and the grid do not have.
  const shades = () => {
    const canvas = find<HTMLCanvasElement>("preview")!;
    if (canvas.width === 0 || canvas.height === 0) throw new Error(`smoke test: the canvas is ${canvas.width} by ${canvas.height} px, in a window of ${window.innerWidth} by ${window.innerHeight}`);
    const { data } = canvas.getContext("2d")!.getImageData(0, 0, canvas.width, canvas.height);
    let count = 0;
    for (let k = 0; k < data.length; k += 4) {
      if (data[k] === data[k + 1] && data[k] === data[k + 2] && data[k] > 20 && data[k] < 200 && data[k + 3] === 255) count += 1;
    }
    return count;
  };
  const width = await until("the width of the selected image", () => find<HTMLInputElement>("frame-width"));
  if (find("selected-count")?.getAttribute("data-count") !== "1") throw new Error("smoke test: the imported image is not selected");
  await changed("the wider image", width, "24");
  const imageHeight = Number(find<HTMLInputElement>("frame-height")!.value);
  await until("the image drawn in shades of grey", () => shades() > 500);

  // The square is filled with lines 1 mm apart and not cut.
  await settingsOf("outline");
  await changed("the layer that fills", kindOf("outline")!, "fill");
  (await until("the button that types the values of the fill", button("values-own"))).click();
  const gap = await until("the gap of the fill", () => find("kind-outline")?.querySelector<HTMLInputElement>('[data-test="gap"]'));
  await changed("the gap of the core", gap, "1");
  if (find("kind-outline")?.querySelector<HTMLInputElement>('[data-test="gap"]')?.value !== "1") {
    throw new Error("smoke test: the core did not keep the gap of the fill");
  }

  // The new job: its outline runs around the image and the square and leaves the job ready, with
  // the head at the first corner of what burns, which is the top-left corner of the image.
  // The pattern of the calibration ends in its far corner, not at the origin.
  (await until("the Go to origin button", button("go-to-origin"))).click();
  await until("the head at the origin after the calibration", fromOrigin(0, 0));
  await goRight();
  await until("the head away from the origin", fromOrigin(10, 0)).catch((failure: Error) => {
    throw new Error(`${failure.message}; the panel says "${find("position")?.textContent}"`);
  });
  // Every state of the job is noted, also one that lasts a moment: the outline is short.
  const states: string[] = [];
  const watch = new MutationObserver(() => states.push(find("job-state")?.getAttribute("data-state") ?? ""));
  watch.observe(find("job-state")!, { attributes: true, attributeFilter: ["data-state"] });
  (await until("the Outline button", button("outline"))).click();
  await until("the outline run to its end", () => states.includes("Running") && states.at(-1) === "Loaded");
  watch.disconnect();
  if (states.includes("Finished")) throw new Error("smoke test: the outline ended the job");
  // The image lies on the origin with its bottom-left corner, and its engraving starts at its top
  // edge, its height away (the fake laser has y of the drawing), half a line (0.05 mm) inside.
  await until("the head back at the corner of the job", () => {
    const at = headFromOrigin();
    return at !== null && Math.abs(at[0]) < 0.05 && Math.abs(at[1] + imageHeight) <= 0.15;
  }).catch((failure: Error) => {
    // Where the head is instead, and which states the job went through.
    throw new Error(`${failure.message}; the panel says "${find("position")?.textContent}", the job went ${states.join(" > ")}, the image is ${imageHeight} mm high`);
  });
  // The ring on the drawing is there too.
  await until("the ring at the corner of the job", () => {
    const ring = find("head");
    return ring !== null && Math.abs(Number(ring.dataset.x)) < 0.05 && Math.abs(Number(ring.dataset.y) + imageHeight) <= 0.15;
  });
  (await until("the Start button", button("start"))).click();
  (await until("the confirmation", button("confirm"))).click();
  await until("the end of the engraving", () => find("job-state")?.getAttribute("data-state") === "Finished", 30_000);

  // A machine that hangs up in the middle of a job, like a pulled cable: the panel of the machine
  // must say that it is lost, and not only the panel of the job that it failed. The fake machine
  // that closes its line after 5 replies is not in the list of ports, so it is added for the test.
  (await until("the Disconnect button", button("disconnect"))).click();
  await until("no connection", () => find("connection")?.getAttribute("data-state") === "Disconnected");
  const select = await until("the port list", () => find<HTMLSelectElement>("port"));
  const hangs = new Option("fake:laser?drop=6", "fake:laser?drop=6");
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
  // The panel says that the machine is lost, and why. The reason depends on the timing (the end of
  // the line when reading, or a failed write), so only its being there is checked.
  await until("the lost machine", () => find("connection")?.getAttribute("data-state") === "Lost");
  await until("the reason why the machine is lost", () => /\S/.test(find("lost-reason")?.textContent ?? ""));
  // The reason is explained, and what the server said is there as the detail.
  if (!/\S/.test(find("lost-detail")?.textContent ?? "")) throw new Error("smoke test: the lost machine has no detail");
  await until("the failed job", () => find("job-state")?.getAttribute("data-state") === "Failed");
  if (button("start")() !== null) throw new Error("smoke test: Start is possible with a lost machine");

  await plotter(revision);
  await mill();
}

/**
 * A third machine: a mill is added with homing off, chosen and connected to the fake mill, where it
 * is offered the origin and the jog as a laser is.
 */
async function mill(): Promise<void> {
  (await until("the Disconnect button", button("disconnect"))).click();
  await until("the plotter disconnected", () => find("connection")?.getAttribute("data-state") === "Disconnected");
  (await until("the Settings button", button("open-settings"))).click();
  await until("the settings window", () => find("settings"));
  (await until("the button that adds a mill", button("add-grbl-mill"))).click();
  await until("the settings of the mill", () => find("settings-kind")?.getAttribute("data-kind") === "grbl-mill");
  if (setting("name")?.value !== "Mill") throw new Error(`smoke test: the new machine is called "${setting("name")?.value}"`);
  if (setting("power-max")?.value !== "10000") throw new Error("smoke test: the mill does not have the speed of its spindle");
  if (setting("homing")?.checked !== false) throw new Error("smoke test: a mill may home");
  // It comes with one cutter, and a second one gets the next number.
  await until("the first tool", () => find("tool-0"));
  (await until("the button that adds a tool", button("tool-add"))).click();
  const second = await until("the second tool", () => find("tool-1")?.querySelector<HTMLInputElement>('[data-test="tool-number"]'));
  if (second.value !== "2") throw new Error(`smoke test: the second tool has the number ${second.value}`);
  (await until("Save", button("settings-save"))).click();
  await until("the settings window closed", () => find("settings") === null);
  (await until("the Settings button", button("open-settings"))).click();
  await until("the two tools kept", () => find("tool-1"));
  find<HTMLButtonElement>("settings-cancel")!.click();
  await until("the settings closed", () => find("settings") === null);
  await until("the mill chosen in the panel", () => find<HTMLSelectElement>("machine")?.value === "2");

  const port = await until("the fake mill in the list of ports", () => {
    const select = find<HTMLSelectElement>("port");
    return select !== null && [...select.options].some((o) => o.value === "fake:mill") ? select : null;
  });
  port.value = "fake:mill";
  port.dispatchEvent(new Event("change", { bubbles: true }));
  (await until("the Connect button", button("connect"))).click();
  await until("the connection", () => find("connection")?.getAttribute("data-state") === "Connected");
  await until("the state of the mill", () => find("machine-state")?.getAttribute("data-state") === "Idle");
  for (const present of ["jog", "set-origin"]) await until(`"${present}" offered for the mill`, () => find(present));
  if (find("home") !== null) throw new Error("smoke test: a mill is offered homing");

  // The tool goes down a step, and that height becomes the zero of Z; then the probe sets it again.
  await until("no zero of Z", () => find("zero-z")?.getAttribute("data-state") === "none");
  // The fake mill says no pins, so its probe does not touch.
  await until("the pin of the probe", () => find("probe-pin")?.getAttribute("data-state") === "open");
  const height = () => find("axis-z")?.textContent ?? "";
  const before = height();
  (await until("the button that lowers the tool", button("jog-z-down"))).click();
  await until("the tool lower", () => height() !== before && find("machine-state")?.getAttribute("data-state") === "Idle");
  (await until("Set Z zero", button("set-zero-z"))).click();
  await until("the zero of Z", () => find("zero-z")?.getAttribute("data-state") === "set");
  // The plate of the fake mill lies under the tool, so the tool goes down onto it.
  const above = height();
  (await until("Probe Z", button("probe-z"))).click();
  await until("the tool on the plate", () => height() !== above && find("machine-state")?.getAttribute("data-state") === "Idle");
  if (find("alarm") !== null) throw new Error("smoke test: the probe ended in an alarm");

  // A job of two tools: the square cut out with the first, the line engraved with the second.

  const millLayer = async (name: string, operation: string, tool: string) => {
    const row = find(`layer-${name}`)!;
    const settings = await settingsOf(name);
    if (settings.querySelector('[data-test="power_percent"]') !== null) throw new Error("smoke test: a mill is asked for the power of a laser");
    for (const [field, value] of [["operation", operation], ["mill-tool", tool]]) {
      const select = settings.querySelector<HTMLSelectElement>(`[data-test="${field}"]`)!;
      const before = revision();
      select.value = value;
      select.dispatchEvent(new Event("change", { bubbles: true }));
      await until(`the ${field} of ${name}`, () => revision() > before);
    }
    const enabled = row.querySelector<HTMLInputElement>('[data-test="enabled"]')!;
    if (enabled.checked) throw new Error(`smoke test: the layer ${name} is on for the mill before it was switched on`);
    const before = revision();
    enabled.click();
    await until(`the layer ${name} on for the mill`, () => revision() > before);
  };
  await millLayer("outline", "outside", "1");
  await millLayer("marks", "engrave", "2");
  // One layer has its own cutting values, which start as those of its tool.
  (await settingsOf("marks")).querySelector<HTMLInputElement>('[data-test="own-cutting"]')!.click();
  await until("the cutting values of the layer", () => Number(find<HTMLInputElement>("rpm")?.value) > 0);
  await until("the options of the job of the mill", () => find("safe-z"));
  await until("the estimate of the time", () => find("estimate"));
  // The outline comes first, so the job starts with tool 1; the change goes to tool 2.
  await until("the first tool", () => find("first-tool")?.getAttribute("data-tool") === "1").catch((failure: Error) => {
    throw new Error(`${failure.message}; the panel says "${find("first-tool")?.textContent ?? "nothing"}", "${find("job")?.textContent?.replace(/\s+/g, " ")}"`);
  });
  if (find("mill-warning") !== null) throw new Error(`smoke test: a warning about the job: ${find("mill-warning")?.textContent}`);
  // The zero of Z of the probe is set, and the origin was not set yet in this connection.
  await until("the hint about the origin", () => find("start-needs"));
  (await until("the Set origin button", button("set-origin"))).click();
  (await until("the Start button", button("start"))).click();
  await until("the question about the mill", () => /spindle|vreteno/i.test(find("confirm-box")?.textContent ?? ""));
  (await until("the confirmation", button("confirm"))).click();
  await until("the change of the tool", () => find("tool-change"), 30_000);
  if (find("tool-change")?.getAttribute("data-tool") !== "2") throw new Error(`smoke test: the change does not name tool 2: ${find("tool-change")?.textContent}`);
  await until("no zero of Z for the new tool", () => find("zero-z")?.getAttribute("data-state") === "none");
  if (button("continue")() !== null) throw new Error("smoke test: Continue without the zero of Z of the new tool");
  (await until("Set Z zero", button("set-zero-z"))).click();
  (await until("the Continue button", button("continue"))).click();
  await until("the end of the job of the mill", () => find("job-state")?.getAttribute("data-state") === "Finished", 30_000);

  // The calibration guide engraves its pattern with a tool of the mill and saves what was seen.
  (await until("the Calibrate button", button("open-calibration"))).click();
  await until("the steps for a mill", () => find("calibration-mill"));
  if (find("calibration-power") !== null) throw new Error("smoke test: the calibration of a mill asks for the power of a laser");
  find<HTMLButtonElement>("calibration-close")!.click();
  await calibrateUpsideDown();
  await settingShown("y inverted by the calibration of the mill", "invert-y", (field) => field.checked);

  // The laser has answered on its port before, so it connects on its own as soon as it is chosen.
  (await until("the Disconnect button", button("disconnect"))).click();
  const machine = await until("the list of machines", () => find<HTMLSelectElement>("machine"));
  machine.value = "0";
  machine.dispatchEvent(new Event("change", { bubbles: true }));
  await until("the laser connected on its own", () => find("connection")?.getAttribute("data-state") === "Connected" && find("zero-z") === null);
}

/**
 * A second machine of another kind: a plotter is added in the settings, chosen, connected and given a
 * job. It has no origin and no jog in the application, and its layers are switched on on their own.
 */
async function plotter(revision: () => number): Promise<void> {
  const machines = () => find<HTMLSelectElement>("machine")?.options.length ?? 0;
  if (machines() !== 1) throw new Error(`smoke test: ${machines()} machines before one was added`);
  (await until("the Settings button", button("open-settings"))).click();
  await until("the settings window", () => find("settings"));
  (await until("the button that adds a plotter", button("add-hpgl-plotter"))).click();
  // The window shows the new machine: a plotter, with the speed of its head in place of the power.
  const speed = await until("the settings of the plotter", () =>
    find("settings-kind")?.getAttribute("data-kind") === "hpgl-plotter" ? setting("speed") : null);
  if (setting("power-max") !== null) throw new Error("smoke test: a plotter is asked for the power of a laser");
  if (setting("name")?.value !== "Plotter") throw new Error(`smoke test: the new machine is called "${setting("name")?.value}"`);
  // A fast plotter, so that the test does not wait for it.
  speed.value = "20000";
  speed.dispatchEvent(new Event("input", { bubbles: true }));
  (await until("Save", button("settings-save"))).click();
  await until("the settings window closed", () => find("settings") === null);
  const machine = await until("the plotter chosen in the panel", () => {
    const select = find<HTMLSelectElement>("machine");
    return select !== null && select.options.length === 2 && select.value === "1" ? select : null;
  });
  if (!/Plotter/.test(machine.selectedOptions[0].textContent ?? "")) throw new Error("smoke test: the chosen machine is not the plotter");

  const port = await until("the fake plotter in the list of ports", () => {
    const select = find<HTMLSelectElement>("port");
    return select !== null && [...select.options].some((o) => o.value === "fake:plotter") ? select : null;
  });
  port.value = "fake:plotter";
  port.dispatchEvent(new Event("change", { bubbles: true }));
  (await until("the Connect button", button("connect"))).click();
  await until("the connection", () => find("connection")?.getAttribute("data-state") === "Connected");
  await until("the state of the plotter", () => find("machine-state")?.getAttribute("data-state") === "Idle");
  // What is done on the panel of the plotter is not offered.
  await until("the note about the panel", () => find("panel-note"));
  for (const absent of ["origin", "jog", "set-origin", "unlock", "home"]) {
    if (find(absent) !== null) throw new Error(`smoke test: a plotter is offered "${absent}"`);
  }
  if (find("machine") !== null) throw new Error("smoke test: the machine can be changed while one is connected");

  // A layer is on for the laser and for the plotter each on its own: what the laser did before is
  // nothing for the plotter, so there is nothing to start yet.
  const outline = await until("the layer of the square", () => find("layer-outline"));
  const enabled = outline.querySelector<HTMLInputElement>('[data-test="enabled"]')!;
  if (enabled.checked) throw new Error("smoke test: a layer of the laser is on for the plotter");
  if (button("start")() !== null) throw new Error("smoke test: a job for the plotter with no layer switched on");
  // The plotter has a tool in place of power and speed.
  const knife = await settingsOf("outline");
  if (knife.querySelector('[data-test="power_percent"]') !== null) throw new Error("smoke test: a plotter is asked for the power of a laser");
  if (knife.querySelector<HTMLSelectElement>('[data-test="tool"]')?.value !== "knife") throw new Error("smoke test: the layer has no knife");
  const off = revision();
  enabled.click();
  await until("the layer switched on for the plotter", () => revision() > off);
  // It starts with no origin set in the application. The question comes when the job is at the server.
  await until("no hint about an origin", () => find("start-needs") === null);
  const lines = () => Number(find("job-state")?.getAttribute("data-lines"));
  (await until("the Start button", button("start"))).click();
  await until("the question about the plotter", () => /plotter|ploter/i.test(find("confirm-box")?.textContent ?? ""));
  const plain = lines();

  // A weeding frame takes the question back, and the new job is longer by the rectangle.
  find<HTMLInputElement>("weeding")!.click();
  await until("no question after the frame was switched on", () => find("confirm-box") === null && find("weeding-margin"));
  (await until("the Start button", button("start"))).click();
  await until("the question about the job with the frame", () => find("confirm-box"));
  if (!(lines() > plain)) throw new Error(`smoke test: the job with the frame has ${lines()} lines and without it ${plain}`);
  (await until("the confirmation", button("confirm"))).click();
  await until("the end of the job on the plotter", () => find("job-state")?.getAttribute("data-state") === "Finished", 30_000);

  // The calibration guide works on the plotter too, with no power to choose, and saves what was seen.
  (await until("the Calibrate button", button("open-calibration"))).click();
  await until("the steps for a plotter", () => find("calibration-plotter"));
  if (find("calibration-power") !== null) throw new Error("smoke test: the calibration of a plotter asks for the power of a laser");
  find<HTMLButtonElement>("calibration-close")!.click();
  await calibrateUpsideDown(200);
  await settingShown("y inverted by the calibration of the plotter", "invert-y", (field) => field.checked);

  // The test of the feed runs as a job of its own and then says what to look at.
  (await until("the Calibrate button", button("open-calibration"))).click();
  (await until("the button of the feed test", button("feed-test"))).click();
  await until("the end of the feed test", () => find("feed-done"), 30_000);
  find<HTMLButtonElement>("calibration-finish")!.click();
}
