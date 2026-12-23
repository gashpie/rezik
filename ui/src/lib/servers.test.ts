import { get } from "svelte/store";
import { beforeEach, expect, it } from "vitest";
import { add, choose, chosen, elsewhere, findNames, nameOf, normalize, read, removeChosen, renameChosen, servers, THIS_COMPUTER, urlOf } from "./servers";

beforeEach(() => {
  chosen.set(0);
  servers.set([THIS_COMPUTER]);
});

it("an address is taken as people write it, and what is none is refused", () => {
  expect(normalize(" Mill.lan ")).toBe("mill.lan:7878");
  expect(normalize("192.168.2.132:9000")).toBe("192.168.2.132:9000");
  expect(normalize("http://mill.lan:7878/ws")).toBe("mill.lan:7878");
  expect(normalize("[fe80::1]")).toBe("[fe80::1]:7878");
  for (const wrong of ["", "two words", "mill:port", "mill:70000", "a@b", "mill?key=x"]) expect(normalize(wrong), wrong).toBeNull();
});

it("a server is added and chosen, gets a new key, and is forgotten", () => {
  expect(add("mill.lan", " abc ")).toBe(true);
  add("laser.lan", "def");
  add("mill.lan:7878", "new");

  expect(get(servers).map((s) => `${s.address} ${s.key}`)).toEqual(["127.0.0.1:7878 ", "mill.lan:7878 new", "laser.lan:7878 def"]);
  expect(get(chosen)).toBe(1);
  expect(get(elsewhere)).toBe("mill.lan");
  expect(urlOf(get(servers)[1])).toBe("ws://mill.lan:7878/ws?key=new");
  removeChosen();
  expect(get(servers)).toHaveLength(2);
  expect(get(elsewhere)).toBeNull();
  // This computer is always there.
  removeChosen();
  expect(get(servers)).toHaveLength(2);
  choose(1);
  expect(get(elsewhere)).toBe("laser.lan");
});

it("a computer is called as the user says, then as the network does, then by its address", async () => {
  add("192.168.1.20", "k");
  add("192.168.1.30:9000", "k");
  add("mill.lan", "k");
  const names = () => get(servers).slice(1).map(nameOf);
  expect(names()).toEqual(["192.168.1.20", "192.168.1.30", "mill.lan"]);

  const asked: string[] = [];
  await findNames(async (ip) => { asked.push(ip); return ip === "192.168.1.20" ? "laser.lan" : null; });
  expect(asked).toEqual(["192.168.1.20", "192.168.1.30"]);
  expect(names()).toEqual(["laser.lan", "192.168.1.30", "mill.lan"]);

  choose(1);
  renameChosen(" Workshop ");
  expect(get(elsewhere)).toBe("Workshop");
  // A new key and a network that does not answer leave the names.
  add("192.168.1.20", "new");
  await findNames(async () => { throw new Error("no network"); });
  expect([get(elsewhere), get(servers)[1].key]).toEqual(["Workshop", "new"]);
  expect(get(servers)[1].address).toBe("192.168.1.20:7878");
  renameChosen("  ");
  expect(get(elsewhere)).toBe("laser.lan");
  choose(0);
  renameChosen("Mine");
  expect(get(servers)[0]).toBe(THIS_COMPUTER);
});

it("what was kept is read back, and anything broken counts as nothing", () => {
  const added = [{ address: "mill.lan:7878", key: "k" }];
  expect(read(JSON.stringify({ added, chosen: 1 }))).toEqual({ added, chosen: 1 });
  expect(read(JSON.stringify({ added, chosen: 5 })).chosen).toBe(0);
  for (const broken of [null, "", "{", "[]", '{"added":[{}],"chosen":1}']) {
    expect(read(broken)).toEqual({ added: [], chosen: 0 });
  }
});
