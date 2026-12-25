import { expect, it } from "vitest";
import { firstFont, formOf, invalidText, NEW_TEXT, textOf } from "./text";

it("reads the fields and says what is not valid", () => {
  const text = textOf({ ...NEW_TEXT, content: "z\u030c", height: "7,5" });
  expect(text).toMatchObject({ content: "\u017e", height: 7.5, spacing: 0, line_spacing: 100 });
  expect(invalidText(text)).toEqual([]);
  expect(invalidText(textOf({ ...NEW_TEXT, content: " \n", height: "", spacing: "-101", line_spacing: "0" }))).toEqual(["content", "height", "spacing", "line_spacing"]);
  expect(formOf({ ...text, height: 19.999999999 }).height).toBe("20");
});

it("begins with the font that was used last", () => {
  const fonts = ["Abc", "Noto Sans", "Zapf"];
  expect(firstFont(fonts, "Zapf")).toBe("Zapf");
  expect(firstFont(fonts, "Gone")).toBe("Noto Sans");
  expect(firstFont(["Abc"], null)).toBe("Abc");
  expect(firstFont([], null)).toBe("");
});
