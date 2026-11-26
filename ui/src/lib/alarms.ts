// What the alarms of GRBL mean, in words for the person at the machine. The texts are English
// source strings, translated like every other text of the interface.

const TEXTS: Record<number, string> = {
  1: "A limit switch was hit while the machine moved. It stopped at once and has probably lost its position.",
  2: "The move would have left the working area of the machine. Nothing moved and the position is kept.",
  3: "The machine was reset while it moved. It has probably lost its position.",
  4: "The probe was already touching before the probing move started.",
  5: "The probe did not touch anything within the distance of the probing move.",
  6: "The machine was reset during homing.",
  7: "The safety door was opened during homing.",
  8: "Homing could not move off a limit switch. Check the switch and its wiring.",
  9: "Homing found no limit switch within its search distance. A machine with no limit switches cannot home.",
  10: "Homing found only one of the two limit switches of an axis with two motors.",
};

const UNKNOWN = "The machine reported an alarm that this program does not know.";

/** The English text for the number of an alarm (`ALARM:9` is 9). */
export function alarmText(code: number): string {
  return TEXTS[code] ?? UNKNOWN;
}
