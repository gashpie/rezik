// Generated from crates/server/src/protocol.rs by `UPDATE_SNAPSHOTS=1 cargo test -p server --test protocol`.
// Do not edit by hand.

export const PROTOCOL_VERSION = 8;

export type ClientMessage = { "type": "ListPorts" } | { "type": "Connect", port: string, } | { "type": "Disconnect" } | { "type": "Laid", x: number, y: number, } | { "type": "Start" } | { "type": "Pause" } | { "type": "Resume" } | { "type": "Stop" } | { "type": "Unlock" } | { "type": "SetOrigin" } | { "type": "Continue" } | { "type": "SetZeroZ" } | { "type": "ProbeZ" } | { "type": "Jog", dx: number, dy: number, } | { "type": "Aim", x: number, y: number, } | { "type": "JogZ", dz: number, } | { "type": "JogCancel" } | { "type": "GoOn", at: number, holds: boolean, } | { "type": "ChoosePlace", at: number | null, } | { "type": "ChoosePlaceNear", x: number, y: number, } | { "type": "ForgetBroken" } | { "type": "AdjustFeed", by: number, } | { "type": "AdjustPower", by: number, } | { "type": "Outline" } | { "type": "GoToOrigin" } | { "type": "Home" } | { "type": "SetSettings", settings: MachineSettings, } | { "type": "SelectMachine", index: number, } | { "type": "AddMachine", kind: Kind, } | { "type": "RemoveMachine", index: number, } | { "type": "SetMaterials", materials: Array<Material>, };

export type Kind = "grbl-laser" | "hpgl-plotter" | "grbl-mill";

export type MachineSettings = { 
/**
 * What the user calls the machine.
 */
name: string, 
/**
 * It cannot be changed: a machine of another kind is added as a new one.
 */
kind: Kind, 
/**
 * The port that is offered first.
 */
port: string | null, 
/**
 * The application connects to that port on its own, and unlocks a machine that is locked then.
 */
auto_connect: boolean, baud: number, 
/**
 * The drawing is turned for the machine: the axes swapped, then inverted, then scaled.
 */
swap_xy: boolean, invert_x: boolean, invert_y: boolean, 
/**
 * 1.01 makes the machine go 1 % further.
 */
scale_x: number, scale_y: number, 
/**
 * The value of `S` for the full power, for GRBL the setting `$30`.
 */
power_max: number, 
/**
 * The speed of jogging, in mm/min.
 */
jog_feed: number, 
/**
 * The machine has limit switches that work and may home.
 */
homing: boolean, 
/**
 * For a plotter: the speed of its head in mm/s, as it is set on its panel.
 */
speed: number, 
/**
 * For a plotter: it takes that speed from the program, so it is not set on its panel.
 */
speed_control: boolean, 
/**
 * For a drag knife: from the axis of the holder to the tip of the blade, in mm. A client
 * that makes the job of a plotter compensates the way of the holder by it.
 */
knife_offset: number, 
/**
 * For a drag knife: how far a closed shape is cut past its start, in mm.
 */
overcut: number, 
/**
 * For a plotter fed from a roll: the length of a panel of a long job, in mm. 0 is no panels.
 */
panel: number, 
/**
 * For a plotter: the material is fed along the y axis of the machine and not along x.
 */
feed_axis_y: boolean, 
/**
 * For a plotter: how long it takes to lift or lower its tool, in ms.
 */
tool_time: number, 
/**
 * For a mill: the speed of its spindle follows the program, so it can be changed while a job runs.
 */
spindle_control: boolean, 
/**
 * For a mill: it has a probe for the zero of Z. Without one `ProbeZ` is refused.
 */
probe: boolean, 
/**
 * For a mill: the thickness of the plate of the probe, in mm.
 */
probe_plate: number, 
/**
 * For a mill: its cutters.
 */
tools: Array<Tool>, };

export type Tool = { 
/**
 * The number by which a layer names it, from 1. Each number once.
 */
number: number, name: string, shape: Shape, 
/**
 * In mm; for a V bit the width at the top of its point.
 */
diameter: number, 
/**
 * For a V bit: the whole angle of the point, in degrees. Ignored for other shapes.
 */
angle: number, 
/**
 * Along the material and down into it, in mm/min.
 */
feed: number, plunge: number, 
/**
 * The speed of the spindle, the `S` of G-code.
 */
rpm: number, 
/**
 * How deep it cuts in one pass, in mm.
 */
pass_depth: number, };

export type Material = { 
/**
 * Such as "Plywood". Each name once on a machine.
 */
name: string, 
/**
 * What the program cannot set, such as the force on the panel of a plotter.
 */
note: string, 
/**
 * For a mill: the thicknesses that are offered, in mm.
 */
thicknesses?: Array<number>, 
/**
 * The values for each operation (of a laser also for a thickness) or for each tool of a mill, as the application
 * has them. The server only keeps them: a layer that they are copied into is checked like any other when
 * its job is made.
 */
rows: Record<string, unknown>[], };

export type Shape = "flat" | "ball" | "v";

export type MachineSummary = { name: string, kind: Kind, };

export type Abilities = { 
/**
 * The head can be moved from the application, and the machine says where it is.
 */
jog: boolean, 
/**
 * The origin is set from the application, and a job starts only after it was. Without it
 * the origin is set on the machine itself.
 */
origin: boolean, 
/**
 * The machine has alarms that are cleared from the application.
 */
unlock: boolean, 
/**
 * The tool moves in Z, and its zero is set by hand or with the probe.
 */
z: boolean, 
/**
 * The feed of a job can be changed while it runs.
 */
feed: boolean, 
/**
 * So can the power of the laser or the speed of the spindle.
 */
power: boolean, };

export type ServerMessage = { "type": "Hello", protocol: number, server: string, 
/**
 * The configuration file has this mistake, so the server works with the defaults and
 * does not write the file.
 */
problem: string | null, } | { "type": "Ports", ports: Array<string>, } | { "type": "State", snapshot: Snapshot, } | { "type": "Uploaded", lines: number, } | { "type": "Error", message: string, fault: Fault, };

export type Fault = "Other" | "PortNotFound" | "PortDenied" | "PortBusy" | "NoAnswer" | "LineBroken" | "WrongKey";

export type Connection = { "type": "Disconnected" } | { "type": "Connected", port: string, version: string | null, } | { "type": "Lost", reason: string, 
/**
 * `NoAnswer` or `LineBroken`.
 */
fault: Fault, };

export type MachineStatus = { state: string, 
/**
 * In millimetres, as the machine reports it.
 */
position: [number, number, number] | null, 
/**
 * In millimetres of the machine from the origin (the work zero), once the machine has said
 * where that is.
 */
work_position: [number, number, number] | null, 
/**
 * The circuit of the probe is closed: the clip on the tool touches the plate.
 */
probe: boolean, };

export type Job = { "type": "None" } | { "type": "Loaded", lines: number, } | { "type": "Running", acked: number, total: number, paused: boolean, } | { "type": "ToolChange", tool: number, next: number, parts: number, } | { "type": "Finished" } | { "type": "Stopped" } | { "type": "Failed", reason: string, };

export type JobTime = { 
/**
 * How long the machine should work, counted from the moves and from what the machine says of its speeds.
 */
estimate: number, 
/**
 * How long it still works, corrected by how fast it was so far. 0 after the job.
 */
left: number, 
/**
 * How long it has worked, and how long it stood in between: paused, or for a change of the tool.
 */
worked: number, waited: number, };

export type BrokenJob = { 
/**
 * The place: after so many mm of the `length` of what the job works.
 */
at: number, 
/**
 * Where the job ended. For a plotter only about there.
 */
ended: number, length: number, 
/**
 * The place in the drawing, in mm from its origin.
 */
x: number, y: number, 
/**
 * False until a place is chosen on a machine that does not say where it is. The job does not go on before.
 */
chosen: boolean, 
/**
 * The tool that a mill needs there, and whether it is the one that was in when the job ended.
 */
tool: number | null, same_tool: boolean, };

export type Snapshot = { connection: Connection, status: MachineStatus | null, job: Job, 
/**
 * Known for as long as the job is, also after its end.
 */
time: JobTime | null, 
/**
 * The last job of this machine, when it was broken off. It is kept also over the end of the server.
 */
broken: BrokenJob | null, 
/**
 * The place of the drawing that lies at the origin of the machine in the job that is uploaded or runs, if it was moved.
 */
laid: [number, number] | null, 
/**
 * The origin was set in this connection to the machine, so a job may start.
 */
origin_set: boolean, 
/**
 * The zero of Z was set in this connection to the machine, by hand or with the probe.
 */
z_set: boolean, 
/**
 * The number of the alarm that the machine went into (`ALARM:9`), until it leaves the alarm.
 */
alarm: number | null, 
/**
 * The feed, and the power of the laser or the speed of the spindle, in % of what is programmed.
 */
feed_percent: number, power_percent: number, 
/**
 * The configuration says that this machine may home (`homing = true`). The same as
 * `settings.homing`.
 */
homing_allowed: boolean, 
/**
 * The settings of the machine that is worked with.
 */
settings: MachineSettings, 
/**
 * The library of materials of this machine.
 */
materials: Array<Material>, abilities: Abilities, 
/**
 * Every machine that is set up, and which of them is worked with.
 */
machines: Array<MachineSummary>, selected: number, };
