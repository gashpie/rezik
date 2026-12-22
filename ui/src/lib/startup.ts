// Connects the application to the server that the desktop shell has started.
import { attach, loadDocument, notice, refreshPorts } from "./app";
import { call } from "./core";
import { connectServer, type Server } from "./server";

/** Finds the server, connects to it and follows it. A failure is a message for the user. */
export async function connectToServer(
  open: (url: string) => Promise<Server> = connectServer,
): Promise<void> {
  await loadDocument();
  try {
    attach(await open(await call<string>("server.address")));
    await refreshPorts();
  } catch (failure) {
    notice.set(failure instanceof Error ? failure.message : String(failure));
    return;
  }
  await showConfigProblem();
}

/** Tells the user that the settings file had a mistake, if it had one. */
export async function showConfigProblem(): Promise<void> {
  const problem = await call<string | null>("app.config_problem").catch(() => null);
  if (problem !== null) {
    notice.set(CONFIG_PROBLEM, problem);
  }
}

/** The settings file had a mistake, so it was not used. */
export const CONFIG_PROBLEM =
  "The settings file has a mistake, so the default settings are used and the file is not changed. Fix it and start Rezik again.";
