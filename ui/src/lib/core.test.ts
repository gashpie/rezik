import { afterEach, describe, expect, it } from "vitest";
import { call, callBytes, setTransport } from "./core";

afterEach(() => setTransport(null));

describe("call", () => {
  it("passes the command and its arguments to the transport and returns the answer", async () => {
    const seen: unknown[] = [];
    setTransport(async (command, args, binary) => {
      seen.push(command, args, binary);
      return { ops: 3 };
    });

    const answer = await call<{ ops: number }>("svg.import", { ops: 3 });

    expect(answer).toEqual({ ops: 3 });
    expect(seen).toEqual(["svg.import", { ops: 3 }, false]);
  });

  it("turns a failure of the core into an Error with its message", async () => {
    setTransport(async () => {
      throw "unknown command";
    });

    await expect(call("nothing")).rejects.toThrow("unknown command");
  });

  it("refuses with a clear message when there is no core", async () => {
    await expect(call("svg.import")).rejects.toThrow("no core available");
  });
});

describe("callBytes", () => {
  it("asks the transport for bytes and gives them back as a Uint8Array", async () => {
    const seen: unknown[] = [];
    setTransport(async (command, args, binary) => {
      seen.push(command, args, binary);
      return new Uint8Array([1, 2, 3]).buffer;
    });

    const bytes = await callBytes("cam.plan", { svg: "x" });

    expect(bytes).toBeInstanceOf(Uint8Array);
    expect([...bytes]).toEqual([1, 2, 3]);
    expect(seen).toEqual(["cam.plan", { svg: "x" }, true]);
  });

  it("turns a failure into an Error and refuses without a core", async () => {
    setTransport(async () => {
      throw "bad arguments";
    });
    await expect(callBytes("cam.plan")).rejects.toThrow("bad arguments");

    setTransport(null);
    await expect(callBytes("cam.plan")).rejects.toThrow("no core available");
  });
});
