// The client of the protocol of the server (`crates/server`), and the only place in the UI that
// opens a WebSocket. The UI never talks to a machine in any other way.
import { faultText } from "./faults";
import { PROTOCOL_VERSION, type ClientMessage, type Fault, type ServerMessage, type Snapshot } from "./protocol";

/** The part of a `WebSocket` that is used, so that a test can put a fake in its place. */
export interface Socket {
  binaryType: string;
  onopen: ((event: Event) => void) | null;
  onmessage: ((event: MessageEvent) => void) | null;
  onclose: ((event: CloseEvent) => void) | null;
  onerror: ((event: Event) => void) | null;
  send(data: string | Uint8Array<ArrayBuffer>): void;
  close(): void;
}

/** What the rest of the UI needs of a server, so that a test can use a fake one. */
export interface Server {
  readonly state: Snapshot;
  /** What was wrong with the configuration file of the server, which it then does not use. */
  readonly problem: string | null;
  send(message: ClientMessage): void;
  upload(bytes: Uint8Array<ArrayBuffer>): Promise<number>;
  waitFor(wanted: (snapshot: Snapshot) => boolean, ms?: number): Promise<Snapshot>;
  listPorts(): Promise<string[]>;
  onState(listener: (snapshot: Snapshot) => void): () => void;
  onError(listener: (message: string, fault: Fault) => void): () => void;
  onClose(listener: () => void): () => void;
  close(): void;
}

type Waiter = {
  wanted: (snapshot: Snapshot) => boolean;
  done: (snapshot: Snapshot) => void;
  fail: (error: Error) => void;
};

/** The server answered and will not work with this client. The `text` says what to do about it. */
export class Refusal extends Error {
  constructor(
    readonly text: string,
    detail: string,
  ) {
    super(detail);
  }
}

export const NEWER_SERVER = "The server is newer than this application. Update Rezik on this computer.";
export const OLDER_SERVER = "The server is older than this application. Update rezik-server on its computer.";

/** A server that does not answer at all is given up after this time, in ms. */
const CONNECT_MS = 5_000;
/** The server says something every second; after this many silent ones it is lost. */
const SILENT_SECONDS = 3;

export class ServerClient implements Server {
  /** The last state that the server has sent. */
  state: Snapshot;
  private waiters = new Set<Waiter>();
  private uploadWaiters = new Set<{ done: (lines: number) => void; fail: (error: Error) => void }>();
  private portWaiters = new Set<{ done: (ports: string[]) => void; fail: (error: Error) => void }>();
  private stateListeners = new Set<(snapshot: Snapshot) => void>();
  private errorListeners = new Set<(message: string, fault: Fault) => void>();
  private closeListeners = new Set<() => void>();
  private open = true;
  private silent = 0;
  // Counted, and not measured by the clock: when the window was busy, the messages that wait are
  // read before the next count.
  private watch = setInterval(() => {
    if (++this.silent > SILENT_SECONDS) {
      this.socket.close();
      this.handleClose();
    }
  }, 1_000);

  constructor(
    private socket: Socket,
    state: Snapshot,
    readonly problem: string | null = null,
  ) {
    this.state = state;
    socket.onmessage = (event) => this.onMessage(event.data);
    socket.onclose = () => this.handleClose();
    socket.onerror = null;
  }

  send(message: ClientMessage): void {
    this.write(JSON.stringify(message));
  }

  /** Uploads a toolpath, the bytes of `cam.plan`, and gives the number of lines of the job that the server made. */
  upload(bytes: Uint8Array<ArrayBuffer>): Promise<number> {
    return new Promise((resolve, reject) => {
      this.uploadWaiters.add({ done: resolve, fail: reject });
      try {
        this.write(bytes);
      } catch (failure) {
        this.uploadWaiters.clear();
        reject(failure);
      }
    });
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

  /** Asks for the serial ports of the computer of the server, and the fake ones if it offers them. */
  listPorts(): Promise<string[]> {
    if (!this.open) return Promise.reject(new Error("the connection is closed"));
    return new Promise((resolve, reject) => {
      this.portWaiters.add({ done: resolve, fail: reject });
      this.send({ type: "ListPorts" });
    });
  }

  /** Calls `listener` with every state the server sends. Returns the function that stops it. */
  onState(listener: (snapshot: Snapshot) => void): () => void {
    this.stateListeners.add(listener);
    return () => this.stateListeners.delete(listener);
  }

  /** Calls `listener` with every error of the server, whether anybody waits or not. */
  onError(listener: (message: string, fault: Fault) => void): () => void {
    this.errorListeners.add(listener);
    return () => this.errorListeners.delete(listener);
  }

  onClose(listener: () => void): () => void {
    this.closeListeners.add(listener);
    return () => this.closeListeners.delete(listener);
  }

  close(): void {
    this.socket.close();
  }

  private write(data: string | Uint8Array<ArrayBuffer>): void {
    if (!this.open) throw new Error("the connection is closed");
    this.socket.send(data);
  }

  private onMessage(data: unknown): void {
    this.silent = 0;
    const message = parse(data);
    if (message?.type === "State") {
      this.state = message.snapshot;
      for (const listener of [...this.stateListeners]) listener(message.snapshot);
      for (const waiter of [...this.waiters]) {
        if (waiter.wanted(message.snapshot)) waiter.done(message.snapshot);
      }
    } else if (message?.type === "Uploaded") {
      for (const waiter of [...this.uploadWaiters]) {
        this.uploadWaiters.delete(waiter);
        waiter.done(message.lines);
      }
    } else if (message?.type === "Ports") {
      for (const waiter of [...this.portWaiters]) {
        this.portWaiters.delete(waiter);
        waiter.done(message.ports);
      }
    } else if (message?.type === "Error") {
      for (const listener of [...this.errorListeners]) listener(message.message, message.fault);
      for (const waiter of [...this.waiters]) waiter.fail(new Error(message.message));
      // Only an upload has a pending answer that an error can be the answer to.
      for (const waiter of [...this.uploadWaiters]) {
        this.uploadWaiters.delete(waiter);
        waiter.fail(new Error(message.message));
      }
    }
  }

  private handleClose(): void {
    // A socket whose network is gone says only much later that it has closed.
    if (!this.open) return;
    this.open = false;
    clearInterval(this.watch);
    for (const waiter of [...this.waiters]) waiter.fail(new Error("the connection is closed"));
    for (const waiter of [...this.portWaiters]) waiter.fail(new Error("the connection is closed"));
    this.portWaiters.clear();
    for (const waiter of [...this.uploadWaiters]) waiter.fail(new Error("the connection is closed"));
    this.uploadWaiters.clear();
    for (const listener of [...this.closeListeners]) listener();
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
    let greeting: { problem: string | null } | null = null;
    const fail = (reason: string | Refusal) => {
      clearTimeout(timer);
      socket.onmessage = socket.onclose = socket.onerror = null;
      socket.close();
      reject(typeof reason === "string" ? new Error(reason) : reason);
    };
    const timer = setTimeout(() => fail("the server did not answer in time"), CONNECT_MS);
    socket.onerror = () => fail("cannot connect to the server");
    socket.onclose = () => fail("the connection was closed before the server said hello");
    socket.onmessage = (event) => {
      const message = parse(event.data);
      if (message?.type === "Hello" && greeting === null) {
        if (message.protocol !== PROTOCOL_VERSION) {
          fail(new Refusal(
            message.protocol > PROTOCOL_VERSION ? NEWER_SERVER : OLDER_SERVER,
            `the server speaks protocol ${message.protocol}, this client ${PROTOCOL_VERSION}`,
          ));
          return;
        }
        greeting = message;
      } else if (message?.type === "Error") {
        fail(new Refusal(faultText(message.fault) ?? message.message, message.message));
      } else if (message?.type === "State" && greeting !== null) {
        clearTimeout(timer);
        resolve(new ServerClient(socket, message.snapshot, greeting.problem));
      }
    };
  });
}
