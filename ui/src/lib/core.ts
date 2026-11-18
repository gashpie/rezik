// The only place where the UI talks to the core. Components call `call` and never
// import Tauri. Behind it can be Tauri (the desktop shell) or WebAssembly (milestone 3).
import { invoke } from "@tauri-apps/api/core";

/** `binary` asks for an answer in bytes (an `ArrayBuffer`) and not in JSON. */
export type Transport = (command: string, args?: unknown, binary?: boolean) => Promise<unknown>;

let transport: Transport | null = null;

/** Replaces the transport, for tests and for the WebAssembly core. `null` restores the default. */
export function setTransport(next: Transport | null): void {
  transport = next;
}

/** Inside the Tauri window every command goes through `core_call`, or `core_call_bytes` for bytes. */
const tauriTransport: Transport = (command, args, binary) =>
  invoke(binary ? "core_call_bytes" : "core_call", { command, args: args ?? null });

function defaultTransport(): Transport | null {
  const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
  return inTauri ? tauriTransport : null;
}

function transportOrFail(): Transport {
  const send = transport ?? defaultTransport();
  if (send === null) {
    throw new Error("no core available");
  }
  return send;
}

/** Tauri rejects with a plain string. */
function asError(failure: unknown): Error {
  return failure instanceof Error ? failure : new Error(String(failure));
}

/** Sends a command to the core and returns its answer. A failure becomes an `Error`. */
export async function call<T>(command: string, args?: unknown): Promise<T> {
  const send = transportOrFail();
  try {
    return (await send(command, args, false)) as T;
  } catch (failure) {
    throw asError(failure);
  }
}

/** Like `call`, for a command whose answer is bytes, such as a toolpath for the server. */
export async function callBytes(command: string, args?: unknown): Promise<Uint8Array<ArrayBuffer>> {
  const send = transportOrFail();
  try {
    return new Uint8Array((await send(command, args, true)) as ArrayBuffer);
  } catch (failure) {
    throw asError(failure);
  }
}
