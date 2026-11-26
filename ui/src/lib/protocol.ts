// Generated from crates/server/src/protocol.rs by `UPDATE_SNAPSHOTS=1 cargo test -p server --test protocol`.
// Do not edit by hand.

export const PROTOCOL_VERSION = 3;

export type ClientMessage = { "type": "ListPorts" } | { "type": "Connect", port: string, } | { "type": "Disconnect" } | { "type": "Start" } | { "type": "Pause" } | { "type": "Resume" } | { "type": "Stop" } | { "type": "Unlock" } | { "type": "SetOrigin" } | { "type": "Jog", dx: number, dy: number, } | { "type": "JogCancel" } | { "type": "Outline" } | { "type": "GoToOrigin" } | { "type": "Home" } | { "type": "SetSettings", settings: MachineSettings, };

export type MachineSettings = { 
/**
 * The port that is offered first.
 */
port: string | null, baud: number, 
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
homing: boolean, };

export type ServerMessage = { "type": "Hello", protocol: number, server: string, } | { "type": "Ports", ports: Array<string>, } | { "type": "State", snapshot: Snapshot, } | { "type": "Uploaded", lines: number, } | { "type": "Error", message: string, fault: Fault, };

export type Fault = "Other" | "PortNotFound" | "PortDenied" | "PortBusy" | "NoAnswer" | "LineBroken";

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
work_position: [number, number, number] | null, };

export type Job = { "type": "None" } | { "type": "Loaded", lines: number, } | { "type": "Running", acked: number, total: number, paused: boolean, } | { "type": "Finished" } | { "type": "Stopped" } | { "type": "Failed", reason: string, };

export type Snapshot = { connection: Connection, status: MachineStatus | null, job: Job, 
/**
 * The origin was set in this connection to the machine, so a job may start.
 */
origin_set: boolean, 
/**
 * The number of the alarm that the machine went into (`ALARM:9`), until it leaves the alarm.
 */
alarm: number | null, 
/**
 * The configuration says that this machine may home (`homing = true`). The same as
 * `settings.homing`.
 */
homing_allowed: boolean, settings: MachineSettings, };
