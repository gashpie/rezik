// DXF drawings: their letters, and the units for a file that does not say its own.

/** The units that a drawing may be in, with how many mm each is; the first one is chosen. */
export const UNITS: [string, number][] = [["mm", 1], ["cm", 10], ["m", 1000], ["in", 25.4]];

/** The types of entities that the user knows by another name than DXF has. */
export const LEFT_OUT: Record<string, string> = {
  hidden: "on hidden layers",
  paper: "on a page for the printer",
  damaged: "damaged or not flat",
};

/** The text of a file. A newer DXF is in UTF-8, an older one in the code page of Windows that it names. */
export function textOfDxf(bytes: Uint8Array): string {
  try {
    return new TextDecoder("utf-8", { fatal: true }).decode(bytes);
  } catch {
    // The numbers and the name of the code page are the same in all of them.
    const page = /ANSI_(\d+)/.exec(new TextDecoder("windows-1252").decode(bytes))?.[1] ?? "1252";
    try {
      return new TextDecoder(`windows-${page}`).decode(bytes);
    } catch {
      return new TextDecoder("windows-1252").decode(bytes);
    }
  }
}
