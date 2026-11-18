// The client of the protocol of the server (`crates/server`), and the only place in the UI that
// opens a WebSocket. The UI never talks to a machine in any other way.
import { PROTOCOL_VERSION, type ClientMessage, type ServerMessage, type Snapshot } from "./protocol";

/** The part of a `WebSocket` that is used, so that a test can put a fake in its place. */
export interface Socket {
  binaryType: string;
  onopen: (() => void) | null;
  onmessage: ((event: { data: unknown }) => void) | null;
  onclose: (() => void) | null;
  onerror: (() => void) | null;
  send(data: string | Uint8Array): void;
  close(): void;
}

type Waiter = {
  wanted: (snapshot: Snapshot) => boolean;
  done: (snapshot: Snapshot) => void;
  fail: (error: Error) => void;
};

export class ServerClient {
  /** The last state that the server has sent. */
  state: Snapshot;
  private waiters = new Set<Waiter>();
  private open = true;

  constructor(
    private socket: Socket,
    state: Snapshot,
  ) {
    this.state = state;
    socket.onmessage = (event) => this.onMessage(event.data);
    socket.onclose = () => this.onClose();
    socket.onerror = null;
  }

  send(message: ClientMessage): void {
    this.write(JSON.stringify(message));
  }

  /** Uploads a toolpath, the bytes of `cam.plan`. */
  upload(bytes: Uint8Array): void {
    this.write(bytes);
  }

  /**
   * Resolves with the first state that `wanted` accepts, the current one included. It rejects
   * when the server answers a command with an error, when the connection closes, and when it
   * takes longer than `ms`.
   */
  waitFor(wanted: (snapshot: Snapshot) => boolean, ms = 10_000): Promise<Snapshot> {
    if (wanted(this.state)) return Promise.resolve(this.state);
    if (!this.open) return Promise.reject(new Error("the connection is closed"));
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => finish(() => reject(new Error("the state did not come in time"))), ms);
      const waiter: Waiter = {
        wanted,
        done: (snapshot) => finish(() => resolve(snapshot)),
        fail: (error) => finish(() => reject(error)),
      };
      const finish = (action: () => void) => {
        clearTimeout(timer);
        this.waiters.delete(waiter);
        action();
      };
      this.waiters.add(waiter);
    });
  }

  close(): void {
    this.socket.close();
  }

  private write(data: string | Uint8Array): void {
    if (!this.open) throw new Error("the connection is closed");
    this.socket.send(data);
  }

  private onMessage(data: unknown): void {
    const message = parse(data);
    if (message?.type === "State") {
      this.state = message.snapshot;
      for (const waiter of [...this.waiters]) {
        if (waiter.wanted(message.snapshot)) waiter.done(message.snapshot);
      }
    } else if (message?.type === "Error") {
      for (const waiter of [...this.waiters]) waiter.fail(new Error(message.message));
    }
  }

  private onClose(): void {
    this.open = false;
    for (const waiter of [...this.waiters]) waiter.fail(new Error("the connection is closed"));
  }
}

function parse(data: unknown): ServerMessage | null {
  if (typeof data !== "string") return null;
  try {
    return JSON.parse(data) as ServerMessage;
  } catch {
    return null;
  }
}

/**
 * Opens a connection and waits for the greeting of the server and its first state. A server that
 * speaks another version of the protocol is refused.
 */
export function connectServer(
  url: string,
  open: (url: string) => Socket = (target) => new WebSocket(target),
): Promise<ServerClient> {
  const socket = open(url);
  socket.binaryType = "arraybuffer";
  return new Promise((resolve, reject) => {
    let greeted = false;
    const fail = (message: string) => {
      socket.onmessage = socket.onclose = socket.onerror = null;
      socket.close();
      reject(new Error(message));
    };
    socket.onerror = () => fail("cannot connect to the server");
    socket.onclose = () => fail("the connection was closed before the server said hello");
    socket.onmessage = (event) => {
      const message = parse(event.data);
      if (message?.type === "Hello" && !greeted) {
        if (message.protocol !== PROTOCOL_VERSION) {
          fail(`the server speaks protocol ${message.protocol}, this client ${PROTOCOL_VERSION}`);
          return;
        }
        greeted = true;
      } else if (message?.type === "State" && greeted) {
        resolve(new ServerClient(socket, message.snapshot));
      }
    };
  });
}
