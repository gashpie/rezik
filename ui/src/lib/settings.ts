// The settings of the machine as a form: numbers are typed as text, and what is typed is checked
// before it is sent. The server checks again.
import type { Abilities, Kind, MachineSettings, MachineSummary, Material, Shape, Tool } from "./protocol";

/** A machine as it comes, the same as the server has without a configuration file. */
export const DEFAULT_SETTINGS: MachineSettings = {
  name: "Laser", kind: "grbl-laser",
  port: null, auto_connect: true, baud: 115200, swap_xy: false, invert_x: false, invert_y: false,
  scale_x: 1, scale_y: 1, power_max: 1000, jog_feed: 3000, homing: false, speed: 100, speed_control: false, knife_offset: 0, overcut: 0, panel: 0, feed_axis_y: false,
  tool_time: 80, spindle_control: false, probe: true, probe_plate: 20, tools: [],
};

/** What a state says of the machines when the server has no configuration file: one laser. */
export const DEFAULT_MACHINE: { settings: MachineSettings; materials: Material[]; abilities: Abilities; machines: MachineSummary[]; selected: number } = {
  settings: DEFAULT_SETTINGS,
  materials: [],
  abilities: { jog: true, origin: true, unlock: true, z: false, feed: true, power: true },
  machines: [{ name: "Laser", kind: "grbl-laser" }],
  selected: 0,
};

/** The kinds of machines that can be added, with their names for the user. */
export const KINDS: { kind: Kind; name: string }[] = [
  { kind: "grbl-laser", name: "Laser (GRBL)" },
  { kind: "hpgl-plotter", name: "Plotter (HPGL)" },
  { kind: "grbl-mill", name: "Mill (GRBL)" },
];

export function kindName(kind: Kind): string {
  return KINDS.find((k) => k.kind === kind)?.name ?? kind;
}

/** The speeds of a serial line that GRBL machines use. */
export const BAUDS = [9600, 19200, 38400, 57600, 115200, 230400, 250000];

export type NumberField = "scale_x" | "scale_y" | "power_max" | "jog_feed" | "speed" | "knife_offset" | "overcut" | "panel" | "tool_time" | "probe_plate" | "tools";

export interface SettingsForm {
  name: string;
  kind: Kind;
  port: string;
  auto_connect: boolean;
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
  speed_control: boolean;
  knife_offset: string;
  overcut: string;
  panel: string;
  feed_axis_y: boolean;
  tool_time: string;
  spindle_control: boolean;
  probe: boolean;
  probe_plate: string;
  tools: ToolForm[];
}

/** A cutter of a mill as a row of the form. */
export interface ToolForm {
  number: string;
  name: string;
  shape: Shape;
  diameter: string;
  angle: string;
  feed: string;
  plunge: string;
  rpm: string;
  pass_depth: string;
}

export type ToolField = Exclude<keyof ToolForm, "name" | "shape">;

const TOOL_NUMBERS: ToolField[] = ["number", "diameter", "angle", "feed", "plunge", "rpm", "pass_depth"];

function toolForm(tool: Tool): ToolForm {
  const form = { ...tool } as unknown as ToolForm;
  for (const field of TOOL_NUMBERS) form[field] = String(tool[field]);
  return form;
}

/** A new row: the next free number, and the values of the last tool or of a common flat cutter. */
export function newTool(tools: ToolForm[]): ToolForm {
  const next = Math.max(0, ...tools.map((tool) => number(tool.number)).filter(Number.isFinite)) + 1;
  const like = tools.at(-1) ?? toolForm({
    number: 0, name: "", shape: "flat", diameter: 3.175, angle: 0, feed: 600, plunge: 200, rpm: 10000, pass_depth: 1,
  });
  return { ...like, number: String(next), name: "" };
}

/** The fields of a row that cannot be: the same checks as the server makes. */
export function invalidToolFields(tool: ToolForm, tools: ToolForm[], rpmMax: number): ToolField[] {
  const value = (field: ToolField) => number(tool[field]);
  const within = (field: ToolField, most: number) => value(field) > 0 && value(field) <= most;
  const bad: ToolField[] = [];
  const twice = tools.filter((other) => number(other.number) === value("number")).length > 1;
  if (!(Number.isInteger(value("number")) && value("number") >= 1) || twice) bad.push("number");
  if (!within("diameter", 50)) bad.push("diameter");
  if (tool.shape === "v" && !(value("angle") > 0 && value("angle") < 180)) bad.push("angle");
  if (!within("feed", 100000)) bad.push("feed");
  if (!within("plunge", 100000)) bad.push("plunge");
  if (!(Number.isInteger(value("rpm")) && within("rpm", rpmMax))) bad.push("rpm");
  if (!within("pass_depth", 50)) bad.push("pass_depth");
  return bad;
}

/** The axis of the drawing along which a plotter feeds its material: its own x, unless the settings say y, seen through the swap of the axes. */
export function feedAxis(settings: Pick<MachineSettings, "swap_xy" | "feed_axis_y">): "x" | "y" {
  return settings.swap_xy !== settings.feed_axis_y ? "y" : "x";
}

/** A corner of the canvas. */
export interface Corner {
  right: boolean;
  bottom: boolean;
}

/**
 * The corner of a job in which the head starts. A plotter counts from a corner of its own and moves every job into it:
 * an axis of the drawing that comes out inverted begins at its other end. The other machines have the origin at the
 * bottom left.
 */
export function startCorner(settings: Pick<MachineSettings, "kind" | "swap_xy" | "invert_x" | "invert_y">): Corner {
  const { kind, swap_xy, invert_x, invert_y } = settings;
  if (kind !== "hpgl-plotter") return { right: false, bottom: true };
  return swap_xy ? { right: invert_y, bottom: invert_x } : { right: invert_x, bottom: invert_y };
}

export function toForm(settings: MachineSettings): SettingsForm {
  const { port, scale_x, scale_y, power_max, jog_feed, speed, knife_offset, overcut, panel, tool_time, probe_plate, tools, ...rest } = settings;
  return {
    ...rest, port: port ?? "", scale_x: String(scale_x), scale_y: String(scale_y), power_max: String(power_max),
    jog_feed: String(jog_feed), speed: String(speed), knife_offset: String(knife_offset), overcut: String(overcut),
    panel: String(panel), tool_time: String(tool_time), probe_plate: String(probe_plate),
    tools: tools.map(toolForm),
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
  // `VS` of HPGL is in whole cm/s.
  if (!positive(form.speed) || (form.speed_control && number(form.speed) < 10)) bad.push("speed");
  // A blade is a fraction of a millimetre behind its axis; 0 is no compensation.
  for (const field of ["knife_offset", "overcut"] as const) {
    if (!(number(form[field]) >= 0 && number(form[field]) <= 5)) bad.push(field);
  }
  // 0 is no panels.
  if (!(number(form.panel) >= 0 && Number.isFinite(number(form.panel)))) bad.push("panel");
  if (!(number(form.tool_time) >= 0 && number(form.tool_time) <= 2000)) bad.push("tool_time");
  if (form.probe && !isPlate(number(form.probe_plate))) bad.push("probe_plate");
  if (form.tools.some((tool) => invalidToolFields(tool, form.tools, number(form.power_max)).length > 0)) bad.push("tools");
  return bad;
}

const isPlate = (mm: number) => mm >= 0 && mm <= 100;

/** The settings of a form, or null when a field is invalid. */
export function fromForm(form: SettingsForm): MachineSettings | null {
  if (invalidFields(form).length > 0) return null;
  const { name, port, scale_x, scale_y, power_max, jog_feed, speed, knife_offset, overcut, panel, tool_time, probe_plate, tools, ...rest } = form;
  return {
    ...rest, name: name.trim(), port: port === "" ? null : port,
    scale_x: number(scale_x), scale_y: number(scale_y), power_max: number(power_max), jog_feed: number(jog_feed),
    speed: number(speed), knife_offset: number(knife_offset), overcut: number(overcut), panel: number(panel),
    tool_time: number(tool_time), // Without a probe the field is hidden, and what is wrong in it does not matter.
    probe_plate: isPlate(number(probe_plate)) ? number(probe_plate) : DEFAULT_SETTINGS.probe_plate,
    tools: tools.map((tool) => {
      const read = { ...tool, name: tool.name.trim() } as unknown as Tool;
      for (const field of TOOL_NUMBERS) read[field] = number(tool[field]);
      // Only a V bit has an angle, and an empty one is no number for JSON.
      if (!Number.isFinite(read.angle)) read.angle = 0;
      return read;
    }),
  };
}

/** The axes turn the drawing over: what goes clockwise in it as numbers goes the other way on the table. */
export function isMirrored({ swap_xy, invert_x, invert_y }: Pick<MachineSettings, "swap_xy" | "invert_x" | "invert_y">): boolean {
  return (swap_xy !== invert_x) !== invert_y;
}
