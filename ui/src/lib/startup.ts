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
  }
}
