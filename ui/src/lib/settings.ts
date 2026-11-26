// The settings of the machine as a form: numbers are typed as text, and what is typed is checked
// before it is sent. The server checks again.
import type { MachineSettings } from "./protocol";

/** A machine as it comes, the same as the server has without a configuration file. */
export const DEFAULT_SETTINGS: MachineSettings = {
  port: null, baud: 115200, swap_xy: false, invert_x: false, invert_y: false,
  scale_x: 1, scale_y: 1, power_max: 1000, jog_feed: 3000, homing: false,
};

/** The speeds of a serial line that GRBL machines use. */
export const BAUDS = [9600, 19200, 38400, 57600, 115200, 230400, 250000];

export type NumberField = "scale_x" | "scale_y" | "power_max" | "jog_feed";

export interface SettingsForm {
  port: string;
  baud: number;
  swap_xy: boolean;
  invert_x: boolean;
  invert_y: boolean;
  homing: boolean;
  scale_x: string;
  scale_y: string;
  power_max: string;
  jog_feed: string;
}

export function toForm(settings: MachineSettings): SettingsForm {
  const { port, scale_x, scale_y, power_max, jog_feed, ...rest } = settings;
  return { ...rest, port: port ?? "", scale_x: String(scale_x), scale_y: String(scale_y), power_max: String(power_max), jog_feed: String(jog_feed) };
}

/** A decimal comma is accepted, as people of many countries type it. */
export function number(text: string): number {
  const trimmed = text.trim().replace(",", ".");
  return trimmed === "" ? NaN : Number(trimmed);
}

/** The fields that do not hold a usable number. */
export function invalidFields(form: SettingsForm): NumberField[] {
  const positive = (text: string) => Number.isFinite(number(text)) && number(text) > 0;
  const bad: NumberField[] = [];
  // A scale far from 1 is a slip of the finger, not a calibration.
  for (const field of ["scale_x", "scale_y"] as const) {
    if (!(number(form[field]) >= 0.5 && number(form[field]) <= 2)) bad.push(field);
  }
  if (!positive(form.power_max) || !Number.isInteger(number(form.power_max))) bad.push("power_max");
  if (!positive(form.jog_feed)) bad.push("jog_feed");
  return bad;
}

/** The settings of a form, or null when a field is invalid. */
export function fromForm(form: SettingsForm): MachineSettings | null {
  if (invalidFields(form).length > 0) return null;
  const { port, scale_x, scale_y, power_max, jog_feed, ...rest } = form;
  return {
    ...rest, port: port === "" ? null : port,
    scale_x: number(scale_x), scale_y: number(scale_y), power_max: number(power_max), jog_feed: number(jog_feed),
  };
}
