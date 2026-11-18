import { mount } from "svelte";
import App from "./App.svelte";
import { formatReport, runBenchFullWindow } from "./bench/run";
import { call, callBytes } from "./lib/core";
import { connectServer } from "./lib/server";

mount(App, { target: document.getElementById("app")! });

/** The drawing of the smoke test: a square of 10 mm on the layer `outline`, like the sample of the core. */
const SMOKE_SVG = `<svg xmlns="http://www.w3.org/2000/svg" width="20mm" height="20mm" viewBox="0 0 20 20">
  <g id="outline"><path d="M 5 5 H 15 V 15 H 5 Z"/></g></svg>`;
const SMOKE_OPERATIONS = [{ layer: "outline", operation: "cut", power_percent: 80, feed: 600, passes: 1 }];

/**
 * Smoke test of the desktop shell, along the whole way of a job: read the drawing, plan the cut,
 * connect to the server of the application, send the toolpath to a fake machine, and wait until
 * it has been cut.
 */
async function smoke(): Promise<number> {
  try {
    const imported = await call<{ layers: { id: string; paths: unknown[] }[] }>("svg.import", { svg: SMOKE_SVG });
    if (imported.layers.length !== 1 || imported.layers[0].id !== "outline" || imported.layers[0].paths.length !== 1) {
      throw new Error(`unexpected drawing: ${JSON.stringify(imported)}`);
    }
    const toolpath = await callBytes("cam.plan", { svg: SMOKE_SVG, operations: SMOKE_OPERATIONS });

    const server = await connectServer(await call<string>("server.address"));
    server.send({ type: "Connect", port: "fake:laser" });
    await server.waitFor((s) => s.connection.type === "Connected");
    server.upload(toolpath);
    await server.waitFor((s) => s.job.type === "Loaded");
    server.send({ type: "Start" });
    await server.waitFor((s) => s.job.type === "Finished");
    server.close();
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
    if (mode === null) return;
    // `bench:N` or `bench:N:flush`, N seconds per phase.
    const [, seconds, flush] = mode.split(":");
    const code = mode === "smoke" ? await smoke() : await bench(Number(seconds) || 5, flush === "flush");
    await call("app.exit", { code });
  });
