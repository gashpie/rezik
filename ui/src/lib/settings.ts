// The settings of the machine as a form: numbers are typed as text, and what is typed is checked
// before it is sent. The server checks again.
import type { Abilities, Kind, MachineSettings, MachineSummary } from "./protocol";

/** A machine as it comes, the same as the server has without a configuration file. */
export const DEFAULT_SETTINGS: MachineSettings = {
  name: "Laser", kind: "grbl-laser",
  port: null, baud: 115200, swap_xy: false, invert_x: false, invert_y: false,
  scale_x: 1, scale_y: 1, power_max: 1000, jog_feed: 3000, homing: false, speed: 100, knife_offset: 0, overcut: 0, panel: 0, feed_axis_y: false,
  tool_time: 80, play_x: 0, play_y: 0,
};

/** What a state says of the machines when the server has no configuration file: one laser. */
export const DEFAULT_MACHINE: { settings: MachineSettings; abilities: Abilities; machines: MachineSummary[]; selected: number } = {
  settings: DEFAULT_SETTINGS,
  abilities: { jog: true, origin: true, unlock: true },
  machines: [{ name: "Laser", kind: "grbl-laser" }],
  selected: 0,
};

/** The kinds of machines that can be added, with their names for the user. */
export const KINDS: { kind: Kind; name: string }[] = [
  { kind: "grbl-laser", name: "Laser (GRBL)" },
  { kind: "hpgl-plotter", name: "Plotter (HPGL)" },
];

export function kindName(kind: Kind): string {
  return KINDS.find((k) => k.kind === kind)?.name ?? kind;
}

/** The speeds of a serial line that GRBL machines use. */
export const BAUDS = [9600, 19200, 38400, 57600, 115200, 230400, 250000];

export type NumberField = "scale_x" | "scale_y" | "power_max" | "jog_feed" | "speed" | "knife_offset" | "overcut" | "panel" | "tool_time" | "play_x" | "play_y";

export interface SettingsForm {
  name: string;
  kind: Kind;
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
  speed: string;
  knife_offset: string;
  overcut: string;
  panel: string;
  feed_axis_y: boolean;
  tool_time: string;
  play_x: string;
  play_y: string;
}

/** The axis of the drawing along which a plotter feeds its material: its own x, unless the settings say y, seen through the swap of the axes. */
export function feedAxis(settings: Pick<MachineSettings, "swap_xy" | "feed_axis_y">): "x" | "y" {
  return settings.swap_xy !== settings.feed_axis_y ? "y" : "x";
}

export function toForm(settings: MachineSettings): SettingsForm {
  const { port, scale_x, scale_y, power_max, jog_feed, speed, knife_offset, overcut, panel, tool_time, play_x, play_y, ...rest } = settings;
  return {
    ...rest, port: port ?? "", scale_x: String(scale_x), scale_y: String(scale_y), power_max: String(power_max),
    jog_feed: String(jog_feed), speed: String(speed), knife_offset: String(knife_offset), overcut: String(overcut),
    panel: String(panel), tool_time: String(tool_time), play_x: String(play_x), play_y: String(play_y),
  };
}

/** A decimal comma is accepted, as people of many countries type it. */
export function number(text: string): number {
  const trimmed = text.trim().replace(",", ".");
  return trimmed === "" ? NaN : Number(trimmed);
}

/** The fields that do not hold a usable number. A machine also needs a name. */
export function invalidFields(form: SettingsForm): (NumberField | "name")[] {
  const positive = (text: string) => Number.isFinite(number(text)) && number(text) > 0;
  const bad: (NumberField | "name")[] = [];
  if (form.name.trim() === "") bad.push("name");
  // A scale far from 1 is a slip of the finger, not a calibration.
  for (const field of ["scale_x", "scale_y"] as const) {
    if (!(number(form[field]) >= 0.5 && number(form[field]) <= 2)) bad.push(field);
  }
  if (!positive(form.power_max) || !Number.isInteger(number(form.power_max))) bad.push("power_max");
  if (!positive(form.jog_feed)) bad.push("jog_feed");
  if (!positive(form.speed)) bad.push("speed");
  // A blade is a fraction of a millimetre behind its axis; 0 is no compensation.
  for (const field of ["knife_offset", "overcut"] as const) {
    if (!(number(form[field]) >= 0 && number(form[field]) <= 5)) bad.push(field);
  }
  // 0 is no panels.
  if (!(number(form.panel) >= 0 && Number.isFinite(number(form.panel)))) bad.push("panel");
  if (!(number(form.tool_time) >= 0 && number(form.tool_time) <= 2000)) bad.push("tool_time");
  // The play of an axis that works is a fraction of a millimetre.
  for (const field of ["play_x", "play_y"] as const) {
    if (!(number(form[field]) >= 0 && number(form[field]) <= 2)) bad.push(field);
  }
  return bad;
}

/** The settings of a form, or null when a field is invalid. */
export function fromForm(form: SettingsForm): MachineSettings | null {
  if (invalidFields(form).length > 0) return null;
  const { name, port, scale_x, scale_y, power_max, jog_feed, speed, knife_offset, overcut, panel, tool_time, play_x, play_y, ...rest } = form;
  return {
    ...rest, name: name.trim(), port: port === "" ? null : port,
    scale_x: number(scale_x), scale_y: number(scale_y), power_max: number(power_max), jog_feed: number(jog_feed),
    speed: number(speed), knife_offset: number(knife_offset), overcut: number(overcut), panel: number(panel),
    tool_time: number(tool_time), play_x: number(play_x), play_y: number(play_y),
  };
}
