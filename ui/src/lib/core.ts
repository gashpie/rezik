// The only place where the UI talks to the core. Components call `call` and never
// import Tauri. Behind it can be Tauri (the desktop shell) or WebAssembly (milestone 3).
import { invoke } from "@tauri-apps/api/core";

export type Transport = (command: string, args?: unknown) => Promise<unknown>;

let transport: Transport | null = null;

/** Replaces the transport, for tests and for the WebAssembly core. `null` restores the default. */
export function setTransport(next: Transport | null): void {
  transport = next;
}

/** Inside the Tauri window every command goes through one Rust command, `core_call`. */
const tauriTransport: Transport = (command, args) =>
  invoke("core_call", { command, args: args ?? null });

function defaultTransport(): Transport | null {
  const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
  return inTauri ? tauriTransport : null;
}

/** Sends a command to the core and returns its answer. A failure becomes an `Error`. */
export async function call<T>(command: string, args?: unknown): Promise<T> {
  const send = transport ?? defaultTransport();
  if (send === null) {
    throw new Error("no core available");
  }
  try {
    return (await send(command, args)) as T;
  } catch (failure) {
    // Tauri rejects with a plain string.
    throw failure instanceof Error ? failure : new Error(String(failure));
  }
}
