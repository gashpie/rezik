// The texts of a drawing. The core makes their curves of a font of this computer.
import { number } from "./settings";

/** What a text is made of, in the core and in a project. */
export interface TextView {
  content: string;
  font: string;
  /** Of a capital letter as it is on the drawing, in mm. */
  height: number;
  /** Between two letters, added to what the font has, in percent of the height. */
  spacing: number;
  /** In percent of the distance that the font has. */
  line_spacing: number;
  align: "left" | "center" | "right";
}

/** The curves of a text as the `d` of a path in mm, and the letters that the font does not have. */
export interface TextOutline {
  d: string;
  bounds: [number, number, number, number];
  missing: string;
}

/** A text as its fields have it. */
export type TextForm = Omit<TextView, "height" | "spacing" | "line_spacing"> & { height: string; spacing: string; line_spacing: string };

/** A new text at a place of the drawing, or the text of an object. */
export type TextEdit = { form: TextForm } & ({ id: number } | { x: number; y: number });

export const NEW_TEXT: TextForm = { content: "", font: "", height: "10", spacing: "0", line_spacing: "100", align: "left" };

const round = (value: number) => String(Math.round(value * 1000) / 1000);

export const formOf = (text: TextView): TextForm => ({
  ...text, height: round(text.height), spacing: round(text.spacing), line_spacing: round(text.line_spacing),
});

/** The text of the fields. An accent typed apart from its letter (as macOS copies them) becomes one letter, which a font has. */
export const textOf = (form: TextForm): TextView => ({
  ...form, content: form.content.normalize("NFC"), height: number(form.height), spacing: number(form.spacing), line_spacing: number(form.line_spacing),
});

/** The fields that are not valid. The core refuses the same. */
export function invalidText(text: TextView): (keyof TextView)[] {
  const within = (value: number, from: number, to: number) => value >= from && value <= to;
  const bad: (keyof TextView)[] = [];
  if (text.content.trim() === "") bad.push("content");
  if (!within(text.height, 0.1, 10_000)) bad.push("height");
  if (!within(text.spacing, -100, 1000)) bad.push("spacing");
  if (!within(text.line_spacing, 10, 1000)) bad.push("line_spacing");
  return bad;
}

/** The font for the first text: the last one that was used, or a plain one that most computers have. */
export function firstFont(fonts: string[], last: string | null): string {
  return [last, "Liberation Sans", "Arial", "Noto Sans", "DejaVu Sans"].find((font) => font !== null && fonts.includes(font)) ?? fonts[0] ?? "";
}
