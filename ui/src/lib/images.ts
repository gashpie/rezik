// The pixels of the images of the document, which the core gives apart from the document itself,
// once for every image.
import { get, writable } from "svelte/store";
import { callBytes } from "./core";

/** Base64 of the bytes of a file, in pieces: a call takes only so many arguments. */
export function toBase64(bytes: Uint8Array): string {
  let binary = "";
  for (let at = 0; at < bytes.length; at += 0x8000) {
    binary += String.fromCharCode(...bytes.subarray(at, at + 0x8000));
  }
  return btoa(binary);
}

/** Shades of grey, a byte per pixel, as the red, green, blue and alpha that a canvas takes. */
export function rgba(grey: Uint8Array): Uint8ClampedArray {
  const out = new Uint8ClampedArray(grey.length * 4);
  grey.forEach((shade, k) => out.set([shade, shade, shade, 255], k * 4));
  return out;
}

/** What is drawn for every image that is loaded, by the id of its object. */
export const bitmaps = writable<Map<number, CanvasImageSource>>(new Map());
/** The ids that were asked for, so that none is asked for twice. */
const asked = new Set<number>();

export function forgetImages(): void {
  asked.clear();
  bitmaps.set(new Map());
}

/**
 * Keeps `bitmaps` in step with the images of the document: asks the core for the pixels of the ones
 * that are new, and drops the ones that are gone. `make` turns pixels into something to draw.
 */
export async function loadImages(
  images: { id: number; width: number; height: number }[],
  make: (pixels: Uint8ClampedArray, width: number, height: number) => CanvasImageSource,
): Promise<void> {
  const wanted = new Set(images.map((image) => image.id));
  for (const id of [...asked]) if (!wanted.has(id)) asked.delete(id);
  if ([...get(bitmaps).keys()].some((id) => !wanted.has(id))) {
    bitmaps.update((all) => new Map([...all].filter(([id]) => wanted.has(id))));
  }
  for (const image of images.filter((image) => !asked.has(image.id))) {
    asked.add(image.id);
    try {
      const pixels = await callBytes("doc.image", { id: image.id });
      const bitmap = make(rgba(pixels), image.width, image.height);
      // Still wanted: the image may have gone while its pixels were on the way.
      if (asked.has(image.id)) bitmaps.update((all) => new Map(all).set(image.id, bitmap));
    } catch {
      // Not drawn; its frame still shows where it is.
      asked.delete(image.id);
    }
  }
}
