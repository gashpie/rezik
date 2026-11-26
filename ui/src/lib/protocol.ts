// Generated from crates/server/src/protocol.rs by `UPDATE_SNAPSHOTS=1 cargo test -p server --test protocol`.
// Do not edit by hand.

export const PROTOCOL_VERSION = 2;

export type ClientMessage = { "type": "ListPorts" } | { "type": "Connect", port: string, } | { "type": "Disconnect" } | { "type": "Start" } | { "type": "Pause" } | { "type": "Resume" } | { "type": "Stop" } | { "type": "Unlock" } | { "type": "SetOrigin" } | { "type": "Jog", dx: number, dy: number, } | { "type": "JogCancel" } | { "type": "Outline" } | { "type": "GoToOrigin" } | { "type": "Home" };

export type ServerMessage = { "type": "Hello", protocol: number, server: string, } | { "type": "Ports", ports: Array<string>, } | { "type": "State", snapshot: Snapshot, } | { "type": "Uploaded", lines: number, } | { "type": "Error", message: string, };

export type Connection = { "type": "Disconnected" } | { "type": "Connected", port: string, version: string | null, } | { "type": "Lost", reason: string, };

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
 * The configuration says that this machine may home (`homing = true`).
 */
homing_allowed: boolean, };
