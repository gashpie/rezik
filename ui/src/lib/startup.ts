// Connects the application to the server that is chosen, and again whenever the connection is lost.
import { get } from "svelte/store";
import { attach, leave, notice, refreshPorts, serverDown } from "./app";
import { call } from "./core";
import { connectServer, Refusal, type Server } from "./server";
import { chosen, findNames, servers, THIS_COMPUTER, urlOf } from "./servers";

export const CONNECTING = "Connecting to the server.";
export const NONE_HERE = "No server answers on this computer. Is rezik-server installed and running?";
export const NONE_THERE = "The server does not answer. Is its computer switched on and in the same network?";
export const LOST = "The connection to the server is lost, and Stop does not reach the machine: use its own switch. A job that runs goes on.";
/** The settings file of the server had a mistake, so it was not used. */
export const CONFIG_PROBLEM =
  "The settings file of the server has a mistake, so the default settings are used and the file is not changed. Fix it on that computer and restart the server.";

/** How long to wait before another try, in ms. */
const AGAIN_MS = 3_000;

/** Grows with every new choice of a server, so that an older try that ends late changes nothing. */
let attempt = 0;
let again: ReturnType<typeof setTimeout> | undefined;

/** Connects to the server that is chosen, and tries until it answers. */
export async function connectToServer(open: (url: string) => Promise<Server> = connectServer): Promise<void> {
  const mine = ++attempt;
  leave();
  serverDown.set({ text: CONNECTING, detail: null });
  // It may take seconds, and nothing waits for it.
  void findNames((ip) => call<string | null>("app.computer_name", { ip }));
  await tryToConnect(mine, open);
}

async function tryToConnect(mine: number, open: (url: string) => Promise<Server>): Promise<void> {
  clearTimeout(again);
  const retry = () => {
    if (mine === attempt) again = setTimeout(() => void tryToConnect(mine, open), AGAIN_MS);
  };
  try {
    // A test has a server of its own.
    const given = await call<string | null>("app.server");
    if (given !== null) chosen.set(0);
    const entry = given === null ? get(servers)[get(chosen)] : { address: given, key: "" };
    const server = await open(urlOf(entry));
    if (mine !== attempt) return server.close();
    attach(server);
    server.onClose(() => {
      if (mine !== attempt) return;
      serverDown.set({ text: LOST, detail: null });
      retry();
    });
    if (server.problem !== null) notice.set(CONFIG_PROBLEM, server.problem);
    await refreshPorts();
  } catch (failure) {
    if (mine !== attempt) return;
    const detail = failure instanceof Error ? failure.message : String(failure);
    if (failure instanceof Refusal) serverDown.set({ text: failure.text, detail });
    // While a lost machine may still run, that is what the user has to know.
    else if (get(serverDown).text !== LOST) {
      const here = get(servers)[get(chosen)] === THIS_COMPUTER;
      serverDown.set({ text: here ? NONE_HERE : NONE_THERE, detail });
    }
    retry();
  }
}
