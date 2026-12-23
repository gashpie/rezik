import { get } from "svelte/store";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import sk from "../locales/sk.json";
import { notice, noticeDetail, reset, serverDown, serverUp } from "./app";
import { setTransport } from "./core";
import { NEWER_SERVER, OLDER_SERVER, Refusal, type Server } from "./server";
import { chosen, servers, THIS_COMPUTER } from "./servers";
import { CONFIG_PROBLEM, connectToServer, CONNECTING, LOST, NONE_HERE, NONE_THERE } from "./startup";

/** As much of a server as connecting needs; `drop` breaks the connection. */
function fake(problem: string | null = null) {
  const closing = new Set<() => void>();
  const server = {
    state: { connection: { type: "Disconnected" }, settings: { port: null } }, problem,
    listPorts: async () => [], onState: () => () => {}, onError: () => () => {},
    onClose: (listener: () => void) => { closing.add(listener); return () => closing.delete(listener); },
    close: vi.fn(() => server.drop()),
    drop: () => [...closing].forEach((listener) => listener()),
  };
  return server as typeof server & Server;
}

let given: string | null = null;

beforeEach(() => {
  vi.useFakeTimers();
  given = null;
  setTransport(async () => given);
  chosen.set(0);
  servers.set([THIS_COMPUTER, { address: "mill.lan:7878", key: "abc" }]);
});
afterEach(() => {
  reset();
  setTransport(null);
  vi.useRealTimers();
});

it("connects to the server that is chosen, and a test to its own", async () => {
  const open = vi.fn(async (_: string) => fake());
  await connectToServer(open);
  chosen.set(1);
  await connectToServer(open);
  given = "127.0.0.1:4321";
  await connectToServer(open);

  expect(open.mock.calls.flat()).toEqual(["ws://127.0.0.1:7878/ws", "ws://mill.lan:7878/ws?key=abc", "ws://127.0.0.1:4321/ws"]);
  expect(get(serverUp)).toBe(true);
});

it("says that no server answers, here and elsewhere, and tries again until one does", async () => {
  let server: Server | null = null;
  const open = vi.fn(async (_: string) => {
    if (server === null) throw new Error("refused");
    return server;
  });
  chosen.set(1);
  await connectToServer(open);
  expect(get(serverDown)).toEqual({ text: NONE_THERE, detail: "refused" });
  chosen.set(0);
  await connectToServer(open);
  expect(get(serverDown).text).toBe(NONE_HERE);

  server = fake();
  await vi.advanceTimersByTimeAsync(3_000);
  expect(get(serverUp)).toBe(true);
  // The tries for the server that was chosen before have ended.
  expect(open).toHaveBeenCalledTimes(3);
});

it("a lost connection says that Stop does not reach the machine until it is back", async () => {
  const first = fake();
  let next: Server | null = first;
  const open = async () => {
    if (next === null) throw new Error("refused");
    return next;
  };
  await connectToServer(open);
  next = null;
  first.drop();
  expect(get(serverUp)).toBe(false);
  await vi.advanceTimersByTimeAsync(7_000);
  expect(get(serverDown).text).toBe(LOST);

  next = fake();
  await vi.advanceTimersByTimeAsync(3_000);
  expect(get(serverUp)).toBe(true);
});

it("choosing another server closes the first one and is no lost connection", async () => {
  const first = fake();
  await connectToServer(async () => first);
  await connectToServer(async () => { throw new Refusal(OLDER_SERVER, "protocol 5"); });

  expect(first.close).toHaveBeenCalled();
  expect(get(serverDown)).toEqual({ text: OLDER_SERVER, detail: "protocol 5" });
});

it("a mistake in the settings file of the server is shown with its words", async () => {
  await connectToServer(async () => fake("rezik.toml: invalid type"));
  expect(get(notice)).toBe(CONFIG_PROBLEM);
  expect(get(noticeDetail)).toBe("rezik.toml: invalid type");
});

it("every text about the connection is translated", () => {
  for (const text of [CONNECTING, NONE_HERE, NONE_THERE, LOST, CONFIG_PROBLEM, NEWER_SERVER, OLDER_SERVER]) expect(sk).toHaveProperty([text]);
  expect(sk).toHaveProperty(["Go on with the job? The machine will move."]);
});
