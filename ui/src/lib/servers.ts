// The servers that the application knows: the one of this computer, and those that the user added.
import { derived, get, writable } from "svelte/store";

export interface ServerEntry {
  /** The name or number of the computer with the port, `freza.lan:7878`. */
  address: string;
  /** What `rezik-server key` prints there. The server of this computer needs none. */
  key: string;
  /** What the user calls the computer. */
  name?: string;
  /** What the network calls it, as it was found the last time. Only for an address of numbers. */
  found?: string;
}

const PORT = 7878;
export const THIS_COMPUTER: ServerEntry = { address: `127.0.0.1:${PORT}`, key: "" };
const STORED = "rezik.servers";

/** What was kept the last time. Anything that is not a list of servers counts as nothing. */
export function read(text: string | null): { added: ServerEntry[]; chosen: number } {
  try {
    const { added, chosen } = JSON.parse(text ?? "");
    const good = added.filter((s: ServerEntry) => typeof s.address === "string" && typeof s.key === "string"
      && [s.name, s.found].every((name) => name === undefined || typeof name === "string"));
    return { added: good, chosen: good.length === added.length && chosen in [THIS_COMPUTER, ...good] ? chosen : 0 };
  } catch {
    return { added: [], chosen: 0 };
  }
}

const kept = read(globalThis.localStorage?.getItem(STORED) ?? null);
/** The first is always this computer. */
export const servers = writable<ServerEntry[]>([THIS_COMPUTER, ...kept.added]);
/** The place in `servers` of the one that is worked with. */
export const chosen = writable(kept.chosen);

/** What a computer is called: by the user, by the network, or else by its address. */
export const nameOf = ({ address, name, found }: ServerEntry) => name ?? found ?? address.replace(/:\d+$/, "");

/** The computer of the machine when it is not this one, or null. */
export const elsewhere = derived([servers, chosen], ([$servers, $chosen]) =>
  $chosen === 0 ? null : nameOf($servers[$chosen]),
);

function keep(list: ServerEntry[], index: number): void {
  // The list first and the choice after it when it grows, the other way when it shrinks, so that
  // the choice is always in the list.
  if (index < get(servers).length) chosen.set(index);
  servers.set(list);
  chosen.set(index);
  globalThis.localStorage?.setItem(STORED, JSON.stringify({ added: list.slice(1), chosen: index }));
}

export const choose = (index: number) => keep(get(servers), index);

/** Forgets the server that is worked with, and goes back to this computer. */
export function removeChosen(): void {
  const index = get(chosen);
  if (index > 0) keep(get(servers).filter((_, i) => i !== index), 0);
}

/** Adds a server and chooses it. One with the same address gets the new key. False when the address cannot be one. */
export function add(address: string, key: string): boolean {
  const full = normalize(address);
  if (full === null) return false;
  const list = get(servers);
  const known = list.findIndex((server, i) => i > 0 && server.address === full);
  const entry = { ...(known > 0 ? list[known] : {}), address: full, key: key.trim() };
  if (known > 0) keep(list.map((server, i) => (i === known ? entry : server)), known);
  else keep([...list, entry], list.length);
  return true;
}

const change = (address: string, patch: Partial<ServerEntry>) =>
  keep(get(servers).map((server, i) => (i > 0 && server.address === address ? { ...server, ...patch } : server)), get(chosen));

/** Calls the computer that is worked with by another name. An empty one gives it back the name of the network. */
export function renameChosen(name: string): void {
  if (get(chosen) > 0) change(get(servers)[get(chosen)].address, { name: name.trim() || undefined });
}

/** Asks the network for the names of the computers that are known by numbers. One that is not found keeps the name it had. */
export async function findNames(find: (ip: string) => Promise<string | null>): Promise<void> {
  await Promise.all(get(servers).slice(1).map(async ({ address, found }) => {
    const ip = /^([\d.]+|\[.+\]):\d+$/.exec(address)?.[1];
    if (ip === undefined) return;
    const name = await find(ip).catch(() => null);
    if (name !== null && name !== found) change(address, { found: name });
  }));
}

/** `freza.lan`, `freza.lan:9000` or `http://freza.lan/` as a computer and a port, or null. */
export function normalize(text: string): string | null {
  const bare = text.trim().replace(/^\w+:\/\//, "").replace(/\/.*$/, "");
  const match = /^([\w.-]+|\[[0-9a-f:]+\])(?::(\d{1,5}))?$/i.exec(bare);
  if (match === null || Number(match[2] ?? PORT) > 65_535) return null;
  return `${match[1].toLowerCase()}:${match[2] ?? PORT}`;
}

export const urlOf = ({ address, key }: ServerEntry) => `ws://${address}/ws${key === "" ? "" : `?key=${encodeURIComponent(key)}`}`;
