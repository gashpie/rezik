import { get } from "svelte/store";
import { afterEach, expect, test } from "vitest";
import { notice, noticeDetail } from "./app";
import { setTransport } from "./core";
import { CONFIG_PROBLEM, showConfigProblem } from "./startup";

afterEach(() => {
  setTransport(null);
  notice.set(null);
});

test("a mistake in the settings file is shown with the words of the core", async () => {
  setTransport(async () => "rezik.toml: invalid type");
  await showConfigProblem();
  expect(get(notice)).toBe(CONFIG_PROBLEM);
  expect(get(noticeDetail)).toBe("rezik.toml: invalid type");
});

test("a good settings file shows nothing", async () => {
  setTransport(async () => null);
  await showConfigProblem();
  expect(get(notice)).toBeNull();
});
