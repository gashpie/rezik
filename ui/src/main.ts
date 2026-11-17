import { mount } from "svelte";
import App from "./App.svelte";
import { formatReport, runBenchFullWindow } from "./bench/run";
import { call } from "./lib/core";

mount(App, { target: document.getElementById("app")! });

/** Smoke test of the desktop shell: ask the core, check the answer, report the result. */
async function smoke(): Promise<number> {
  return call<{ ops: number; bytes: number }>("toolpath.roundtrip", { ops: 1000 })
    .then((answer) => (answer.ops === 1000 && answer.bytes > 0 ? 0 : 1))
    .catch(() => 1);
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
    if (mode === null) return;
    // `bench:N` or `bench:N:flush`, N seconds per phase.
    const [, seconds, flush] = mode.split(":");
    const code = mode === "smoke" ? await smoke() : await bench(Number(seconds) || 5, flush === "flush");
    await call("app.exit", { code });
  });
