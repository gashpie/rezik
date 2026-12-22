// The failures that the server names by their kind, said so that a user knows what to do. The
// message of the server, in English, is shown beside the text as the detail.
import type { Fault } from "./protocol";

const TEXTS: Record<Exclude<Fault, "Other">, string> = {
  PortNotFound: "There is no such port. Is the machine plugged in and switched on? Press Refresh and choose the port again.",
  PortDenied: "You have no right to use this port. On Linux add your user to the group of the port (dialout or uucp) and log in again.",
  PortBusy: "Another program uses this port. Close that program and connect again.",
  NoAnswer: "Nothing answers on this port like a GRBL machine. Check the port and the speed of the line in the settings, and that the machine is switched on.",
  LineBroken: "The line to the machine broke: the cable was pulled out or the machine was switched off.",
  WrongKey: "The server on that computer needs its key. Run there: rezik-server key",
};

/** The text for a kind of failure, or null for one that only its message describes. */
export function faultText(fault: Fault | undefined): string | null {
  return fault === undefined || fault === "Other" ? null : TEXTS[fault];
}

/** Every text, for the test that each one is translated. */
export const FAULT_TEXTS: readonly string[] = Object.values(TEXTS);
