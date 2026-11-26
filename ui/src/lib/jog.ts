// Moving the head from the panel of the machine.

export type Direction = "left" | "right" | "up" | "down";

/** The steps that the panel offers, in mm. */
export const JOG_STEPS = [0.1, 1, 10, 50];

/** A step in mm of the drawing, where x points right and y down, as on the screen. The server turns it for the machine. */
export function jogVector(direction: Direction, step: number): { dx: number; dy: number } {
  switch (direction) {
    case "left":
      return { dx: -step, dy: 0 };
    case "right":
      return { dx: step, dy: 0 };
    case "up":
      return { dx: 0, dy: -step };
    case "down":
      return { dx: 0, dy: step };
  }
}
