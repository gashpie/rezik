import { afterEach, describe, expect, it, vi } from "vitest";
import { DEFAULT_MACHINE } from "./settings";
import { PROTOCOL_VERSION, type ServerMessage, type Snapshot } from "./protocol";
import { connectServer, NEWER_SERVER, OLDER_SERVER, type Socket } from "./server";

/** A WebSocket that the test drives by hand. */
class FakeSocket implements Socket {
  sent: (string | Uint8Array<ArrayBuffer>)[] = [];
  closed = false;
  binaryType: string = "blob";
  onopen: (() => void) | null = null;
  onmessage: ((event: { data: unknown }) => void) | null = null;
  onclose: (() => void) | null = null;
  onerror: (() => void) | null = null;

  send(data: string | Uint8Array<ArrayBuffer>): void {
    this.sent.push(data);
  }
  close(): void {
    this.closed = true;
    this.onclose?.();
  }
  open(): void {
    this.onopen?.();
  }
  receive(message: ServerMessage): void {
    this.onmessage?.({ data: JSON.stringify(message) });
  }
}

const idle: Snapshot = { connection: { type: "Disconnected" }, status: null, job: { type: "None" }, origin_set: false, z_set: false, alarm: null, feed_percent: 100, power_percent: 100, time: null, broken: null, laid: null, homing_allowed: false, ...DEFAULT_MACHINE };
const hello = (protocol = PROTOCOL_VERSION): ServerMessage => ({ type: "Hello", protocol, server: "rezik test", problem: null });
const state = (snapshot: Snapshot): ServerMessage => ({ type: "State", snapshot });

/** A client that has got `Hello` and the first state. */
async function connected() {
  const socket = new FakeSocket();
  const pending = connectServer("ws://127.0.0.1:1/ws", () => socket);
  socket.open();
  socket.receive(hello());
  socket.receive(state(idle));
  return { socket, client: await pending };
}

afterEach(() => vi.useRealTimers());

describe("silence", () => {
  it("of more than three seconds is a lost connection, told once, and any message ends it", async () => {
    vi.useFakeTimers();
    const { client, socket } = await connected();
    let closed = 0;
    client.onClose(() => closed++);

    for (let second = 0; second < 10; second++) {
      vi.advanceTimersByTime(1_000);
      socket.receive(state(idle));
    }
    expect(closed).toBe(0);
    vi.advanceTimersByTime(4_000);
    expect(closed).toBe(1);
    expect(() => client.send({ type: "Stop" })).toThrow("closed");
    socket.close();
    vi.advanceTimersByTime(10_000);
    expect(closed).toBe(1);
  });
});

describe("connectServer", () => {
  it("is ready after Hello and the first state, and knows the state", async () => {
    const { client, socket } = await connected();

    expect(client.state).toEqual(idle);
    expect(socket.binaryType).toBe("arraybuffer");
  });

  it("refuses a server that speaks another version of the protocol", async () => {
    const socket = new FakeSocket();
    const pending = connectServer("ws://x", () => socket);
    socket.open();
    socket.receive(hello(PROTOCOL_VERSION + 1));

    await expect(pending).rejects.toMatchObject({ text: NEWER_SERVER, message: expect.stringContaining("protocol") });
    expect(socket.closed).toBe(true);

    const old = new FakeSocket();
    const second = connectServer("ws://x", () => old);
    old.receive(hello(PROTOCOL_VERSION - 1));
    await expect(second).rejects.toMatchObject({ text: OLDER_SERVER });
  });

  it("says that the key is wrong, and gives up on a server that is silent", async () => {
    const socket = new FakeSocket();
    const pending = connectServer("ws://x", () => socket);
    socket.receive(hello());
    socket.receive({ type: "Error", message: "wrong", fault: "WrongKey" });
    await expect(pending).rejects.toMatchObject({ text: expect.stringContaining("rezik-server key") });

    vi.useFakeTimers();
    const silent = expect(connectServer("ws://x", () => new FakeSocket())).rejects.toThrow("in time");
    await vi.advanceTimersByTimeAsync(5_000);
    await silent;
  });

  it("fails when the connection closes before the server has said hello", async () => {
    const socket = new FakeSocket();
    const pending = connectServer("ws://x", () => socket);
    socket.close();

    await expect(pending).rejects.toThrow("closed");
  });
});

describe("a connected client", () => {
  it("sends a message as JSON text and a toolpath as a binary frame", async () => {
    const { client, socket } = await connected();
    const bytes = new Uint8Array([1, 2, 3]);

    client.send({ type: "Connect", port: "fake:laser" });
    void client.upload(bytes);

    expect(socket.sent).toEqual(['{"type":"Connect","port":"fake:laser"}', bytes]);
  });

  it("waits for the state that is wanted, and answers at once if it is there already", async () => {
    const { client, socket } = await connected();
    const loaded: Snapshot = { ...idle, job: { type: "Loaded", lines: 5 } };

    const waiting = client.waitFor((s) => s.job.type === "Loaded");
    socket.receive(state({ ...idle, job: { type: "Finished" } }));
    socket.receive(state(loaded));

    expect(await waiting).toEqual(loaded);
    expect(await client.waitFor((s) => s.job.type === "Loaded")).toEqual(loaded);
  });

  it("rejects the wait when the server says it cannot do something", async () => {
    const { client, socket } = await connected();

    const waiting = client.waitFor((s) => s.job.type === "Finished");
    socket.receive({ type: "Error", message: "no job is uploaded" });

    await expect(waiting).rejects.toThrow("no job is uploaded");
  });

  it("rejects the wait when the connection closes, and when the time runs out", async () => {
    const first = await connected();
    const closing = first.client.waitFor(() => false, 1000);
    first.socket.close();
    await expect(closing).rejects.toThrow("closed");

    const second = await connected();
    await expect(second.client.waitFor(() => false, 20)).rejects.toThrow("did not come");
  });

  it("refuses to send after the connection has closed", async () => {
    const { client, socket } = await connected();
    socket.close();

    expect(() => client.send({ type: "Stop" })).toThrow("closed");
  });

  it("ignores a message that it does not understand", async () => {
    const { client, socket } = await connected();

    socket.onmessage?.({ data: "not json" });
    socket.onmessage?.({ data: new ArrayBuffer(2) });

    expect(client.state).toEqual(idle);
  });
});

describe("upload", () => {
  it("is done when the server says so, with the number of lines, also for the same job again", async () => {
    const { client, socket } = await connected();

    for (let i = 0; i < 2; i++) {
      const pending = client.upload(new Uint8Array([1]));
      socket.receive({ type: "Uploaded", lines: 7 });
      expect(await pending).toBe(7);
    }
  });

  it("fails with the error of the server when the toolpath is refused", async () => {
    const { client, socket } = await connected();

    const pending = client.upload(new Uint8Array([1]));
    socket.receive({ type: "Error", message: "not a toolpath: bad version" });

    await expect(pending).rejects.toThrow("not a toolpath");
  });

  it("fails when the connection closes before the answer", async () => {
    const { client, socket } = await connected();

    const pending = client.upload(new Uint8Array([1]));
    socket.close();

    await expect(pending).rejects.toThrow("closed");
  });
});

describe("listeners", () => {
  it("tells a listener about every state, until it is removed", async () => {
    const { client, socket } = await connected();
    const seen: string[] = [];
    const remove = client.onState((s) => seen.push(s.job.type));

    socket.receive(state({ ...idle, job: { type: "Loaded", lines: 1 } }));
    remove();
    socket.receive(state({ ...idle, job: { type: "Finished" } }));

    expect(seen).toEqual(["Loaded"]);
  });

  it("tells a listener about an error of the server even when nobody waits for anything", async () => {
    const { client, socket } = await connected();
    const errors: string[] = [];
    client.onError((message) => errors.push(message));

    socket.receive({ type: "Error", message: "a job is running" });

    expect(errors).toEqual(["a job is running"]);
  });

  it("tells a listener once that the connection has closed", async () => {
    const { client, socket } = await connected();
    let closed = 0;
    client.onClose(() => closed++);

    socket.close();

    expect(closed).toBe(1);
  });
});

describe("listPorts", () => {
  it("asks the server and gives back the list that it answers with", async () => {
    const { client, socket } = await connected();

    const pending = client.listPorts();
    expect(socket.sent).toEqual(['{"type":"ListPorts"}']);
    socket.receive({ type: "Ports", ports: ["/dev/ttyUSB0", "fake:laser"] });

    expect(await pending).toEqual(["/dev/ttyUSB0", "fake:laser"]);
  });

  it("fails when the connection closes before the answer", async () => {
    const { client, socket } = await connected();

    const pending = client.listPorts();
    socket.close();

    await expect(pending).rejects.toThrow("closed");
  });
});
