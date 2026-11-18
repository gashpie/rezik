import { mount } from "svelte";
import App from "./App.svelte";
import { formatReport, runBenchFullWindow } from "./bench/run";
import { call } from "./lib/core";
import { connectToServer } from "./lib/startup";
import { smoke } from "./smoke";

mount(App, { target: document.getElementById("app")! });

/** The smoke test of the desktop shell: the whole way of a job through the real interface. */
async function runSmoke(): Promise<number> {
  try {
    await smoke();
    return 0;
  } catch (failure) {
    await call("app.report", { text: `smoke test failed: ${failure}` }).catch(() => {});
    return 1;
  }
}

/** The canvas experiment (E1): measure, print the report through the shell. */
async function bench(secondsPerPhase: number, flush: boolean): Promise<number> {
  try {
    const result = await runBenchFullWindow(secondsPerPhase, flush);
    await call("app.report", { text: formatReport(result) });
    return 0;
  } catch (failure) {
    await call("app.report", { text: `benchmark failed: ${failure}` }).catch(() => {});
    return 1;
  }
}

// The shell says in which mode it runs (`VOJETO_MODE`). Without a mode nothing happens here.
call<string | null>("app.mode")
  .catch(() => null)
  .then(async (mode) => {
    // The canvas experiment draws over the whole window and has no use for the server.
    if (!mode?.startsWith("bench")) await connectToServer();
    if (mode === null) return;
    // `bench:N` or `bench:N:flush`, N seconds per phase.
    const [, seconds, flush] = mode.split(":");
    const code = mode === "smoke" ? await runSmoke() : await bench(Number(seconds) || 5, flush === "flush");
    await call("app.exit", { code });
  });
