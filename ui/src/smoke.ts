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

export async function smoke(): Promise<void> {
  // Open the drawing as if the user had chosen the file.
  const input = await until("the file input", () => find<HTMLInputElement>("file"));
  const files = new DataTransfer();
  files.items.add(new File([SVG], "square.svg", { type: "image/svg+xml" }));
  input.files = files.files;
  input.dispatchEvent(new Event("change", { bubbles: true }));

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
