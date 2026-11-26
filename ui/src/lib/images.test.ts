import { afterEach, describe, expect, it } from "vitest";
import { get } from "svelte/store";
import { setTransport } from "./core";
import { bitmaps, forgetImages, loadImages, rgba, toBase64 } from "./images";

afterEach(() => {
  setTransport(null);
  forgetImages();
});

describe("toBase64", () => {
  it("is the base64 of the bytes, with padding", () => {
    const bytes = (text: string) => new TextEncoder().encode(text);
    expect(toBase64(bytes(""))).toBe("");
    expect(toBase64(bytes("f"))).toBe("Zg==");
    expect(toBase64(bytes("foobar"))).toBe("Zm9vYmFy");
    expect(toBase64(new Uint8Array([0xfb, 0xff]))).toBe("+/8=");
  });

  it("takes a file that is larger than what one call can take as arguments", () => {
    const large = new Uint8Array(300_000).fill(65);
    expect(toBase64(large)).toBe("QUFB".repeat(100_000));
  });
});

describe("rgba", () => {
  it("makes every shade of grey an opaque pixel", () => {
    expect([...rgba(new Uint8Array([0, 128, 255]))]).toEqual([0, 0, 0, 255, 128, 128, 128, 255, 255, 255, 255, 255]);
  });
});

describe("loadImages", () => {
  const picture = (id: number) => ({ id, width: 2, height: 1 });

  function core() {
    const asked: number[] = [];
    setTransport(async (command, args, binary) => {
      expect(command).toBe("doc.image");
      expect(binary).toBe(true);
      const { id } = args as { id: number };
      asked.push(id);
      if (id === 13) throw new Error("no such image");
      return new Uint8Array([0, 255]).buffer;
    });
    return asked;
  }
  const make = (pixels: Uint8ClampedArray, width: number, height: number) => `${width}x${height}:${pixels.length}` as unknown as CanvasImageSource;

  it("asks the core for the pixels of every image once and keeps what was made of them", async () => {
    const asked = core();

    await loadImages([picture(7), picture(8)], make);
    await loadImages([picture(7), picture(8)], make);

    expect(asked).toEqual([7, 8]);
    expect([...get(bitmaps)]).toEqual([[7, "2x1:8"], [8, "2x1:8"]]);
  });

  it("forgets the images that are not in the document any more", async () => {
    const asked = core();
    await loadImages([picture(7), picture(8)], make);

    await loadImages([picture(8)], make);
    expect([...get(bitmaps).keys()]).toEqual([8]);

    // Back after an undo: asked for again.
    await loadImages([picture(7), picture(8)], make);
    expect(asked).toEqual([7, 8, 7]);
  });

  it("leaves out an image that the core cannot give, and has the others", async () => {
    core();

    await loadImages([picture(13), picture(7)], make);

    expect([...get(bitmaps).keys()]).toEqual([7]);
  });
});
