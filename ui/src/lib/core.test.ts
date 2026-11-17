import { afterEach, describe, expect, it } from "vitest";
import { call, setTransport } from "./core";

afterEach(() => setTransport(null));

describe("call", () => {
  it("passes the command and its arguments to the transport and returns the answer", async () => {
    const seen: unknown[] = [];
    setTransport(async (command, args) => {
      seen.push(command, args);
      return { ops: 3 };
    });

    const answer = await call<{ ops: number }>("toolpath.roundtrip", { ops: 3 });

    expect(answer).toEqual({ ops: 3 });
    expect(seen).toEqual(["toolpath.roundtrip", { ops: 3 }]);
  });

  it("turns a failure of the core into an Error with its message", async () => {
    setTransport(async () => {
      throw "unknown command";
    });

    await expect(call("nothing")).rejects.toThrow("unknown command");
  });

  it("refuses with a clear message when there is no core", async () => {
    await expect(call("toolpath.roundtrip")).rejects.toThrow("no core available");
  });
});
