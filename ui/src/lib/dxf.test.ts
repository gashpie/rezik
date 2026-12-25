import { expect, it } from "vitest";
import { textOfDxf } from "./dxf";

const bytes = (text: string, ...more: number[]) => new Uint8Array([...new TextEncoder().encode(text), ...more]);

it("reads the letters of new and of old files", () => {
  expect(textOfDxf(bytes("8\nDrážka\n"))).toBe("8\nDrážka\n");
  // ž is 0x9E and č 0xE8 in the code page of Central Europe.
  expect(textOfDxf(bytes("3\nANSI_1250\n8\n", 0x9e, 0xe8))).toBe("3\nANSI_1250\n8\nžč");
  expect(textOfDxf(bytes("8\n", 0xe9))).toBe("8\né");
  expect(textOfDxf(bytes("3\nANSI_99999\n", 0xe9))).toBe("3\nANSI_99999\né");
});
