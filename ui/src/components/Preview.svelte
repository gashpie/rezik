<script lang="ts">
  import { untrack } from "svelte";
  import { document } from "../lib/app";
  import { objectsInOrder } from "../lib/document";
  import { t } from "../lib/i18n";
  import { buildPaths, draw, drawingBounds, fit, pan, zoomAt, type View } from "../lib/preview";

  let canvas = $state<HTMLCanvasElement>();
  let box = $state<HTMLDivElement>();
  let size = $state({ width: 0, height: 0 });
  let view = $state<View>({ scale: 1, x: 0, y: 0 });
  let drag: { x: number; y: number } | null = null;

  const objects = $derived($document === null ? [] : objectsInOrder($document));
  const empty = $derived(objects.length === 0);
  /** One `Path2D` per layer, made again when the document changes. */
  const paths = $derived($document === null ? [] : buildPaths($document.layers, objects, () => new Path2D()));

  function fitView() {
    if (size.width > 0) view = fit(drawingBounds(objects), size);
  }

  // The first objects, or the first size of the window: show all of it.
  $effect(() => {
    const something = !empty;
    const ready = size.width > 0;
    if (something && ready) untrack(fitView);
  });

  $effect(() => {
    if (box === undefined) return;
    const observer = new ResizeObserver(([entry]) => {
      size = { width: entry.contentRect.width, height: entry.contentRect.height };
    });
    observer.observe(box);
    return () => observer.disconnect();
  });

  // The canvas has the size of the window in device pixels. This runs before the drawing below.
  $effect(() => {
    if (canvas === undefined) return;
    const dpr = window.devicePixelRatio || 1;
    canvas.width = Math.round(size.width * dpr);
    canvas.height = Math.round(size.height * dpr);
  });

  $effect(() => {
    if (canvas === undefined || $document === null) return;
    const ctx = canvas.getContext("2d");
    if (ctx === null) return;
    const dpr = window.devicePixelRatio || 1;
    draw(ctx, $document.layers, paths, view, {
      width: size.width,
      height: size.height,
      dpr,
    });
  });

  // The wheel zooms. The listener cannot be passive, because it has to stop the page from scrolling.
  $effect(() => {
    if (canvas === undefined) return;
    const element = canvas;
    const onWheel = (event: WheelEvent) => {
      event.preventDefault();
      const rectangle = element.getBoundingClientRect();
      view = zoomAt(view, Math.exp(-event.deltaY * 0.0015), event.clientX - rectangle.left, event.clientY - rectangle.top);
    };
    element.addEventListener("wheel", onWheel, { passive: false });
    return () => element.removeEventListener("wheel", onWheel);
  });

  function down(event: PointerEvent) {
    drag = { x: event.clientX, y: event.clientY };
    canvas?.setPointerCapture(event.pointerId);
  }

  function move(event: PointerEvent) {
    if (drag === null) return;
    view = pan(view, event.clientX - drag.x, event.clientY - drag.y);
    drag = { x: event.clientX, y: event.clientY };
  }
</script>

<section class="preview" bind:this={box}>
  {#if empty}
    <p class="empty">{$t("Import an SVG file to start.")}</p>
  {:else}
    <canvas
      bind:this={canvas}
      data-test="preview"
      style:width="{size.width}px"
      style:height="{size.height}px"
      onpointerdown={down}
      onpointermove={move}
      onpointerup={() => (drag = null)}
      onpointercancel={() => (drag = null)}
    ></canvas>
    <button class="fit" onclick={fitView}>{$t("Fit")}</button>
    <p class="hint">{$t("The cross is where the head stands: the job starts there.")}</p>
  {/if}
</section>

<style>
  .preview {
    position: relative;
    min-height: 0;
    background: #fafafa;
    border: 1px solid #ccc;
    overflow: hidden;
  }
  canvas {
    display: block;
    cursor: grab;
    touch-action: none;
  }
  .empty {
    margin: 2rem;
    color: #666;
  }
  .fit {
    position: absolute;
    top: 0.5rem;
    right: 0.5rem;
  }
  .hint {
    position: absolute;
    left: 0.5rem;
    bottom: 0.25rem;
    margin: 0;
    font-size: 0.8rem;
    color: #666;
  }
</style>
