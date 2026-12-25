<script lang="ts">
  import { untrack } from "svelte";
  import {
    addShape, changeText, choosePlaceNear, document, fitRequests, grid, nesting, newText, nestingOpen, pickAt, pickInside, selection, selectionBox, shownBurned, shownMillPreview, tool,
    previewMill, printFirst, printMarks, printOrigin, setTabs, snapshot, tabs, textEdit, transformSelection, weeding,
  } from "../lib/app";
  import { depthColor } from "../lib/layers";
  import { baseCache, buildScene, drawObjects, gridStep, rulerTicks } from "../lib/canvas";
  import { bitmaps, loadImages } from "../lib/images";
  import { objectsInOrder, type ObjectView } from "../lib/document";
  import { t } from "../lib/i18n";
  import { IDENTITY, apply, boundsAfter, translate, type Box, type Matrix } from "../lib/matrix";
  import { invalidNesting, materialBox } from "../lib/nest";
  import { drawingBounds, fit, headAt, headStart, pan, zoomAt, type View } from "../lib/preview";
  import { feedAxis, startCorner } from "../lib/settings";
  import Icon from "./Icon.svelte";
  import { handleAt, handlePoints, resize, rotate, type Handle } from "../lib/selection";
  import { dark, themeColor } from "../lib/theme";
  import { snapMove, snapPoint, snapResize } from "../lib/snap";
  import { canHaveTabs, onOutline, tabAt, type Tab } from "../lib/tabs";

  /** The width of the rulers in px. */
  const RULER = 24;
  /** px between the origin and the edges of the view of an empty canvas. */
  const EMPTY_MARGIN = 40;
  /** How far from a line a click still hits it, and how near snapping pulls, in px. */
  const NEAR_PX = 6;
  /** The radius of a tab on the drawing while the tabs are edited, and how far from one a click still hits it, in px. */
  const TAB_PX = 6;
  const NEAR_TAB_PX = 10;

  let canvas = $state<HTMLCanvasElement>();
  let box = $state<HTMLElement>();
  let size = $state({ width: 0, height: 0 });
  let view = $state<View>({ scale: 1, x: RULER, y: RULER });

  /** What the mouse is doing while it is down. */
  type Gesture =
    | { kind: "move"; from: [number, number]; box: Box }
    | { kind: "resize"; handle: Handle; box: Box }
    | { kind: "rotate"; from: [number, number]; box: Box }
    | { kind: "band"; from: [number, number]; to: [number, number]; additive: boolean }
    | { kind: "draw"; from: [number, number]; to: [number, number] }
    /** A new tab, or one that is there: until it is moved, letting it go takes it away. */
    | { kind: "tab"; tab: Tab; others: [number, number][]; from: [number, number]; remove: boolean }
    | { kind: "pan"; at: [number, number] };
  let gesture = $state<Gesture | null>(null);
  /** The matrix of a move, resize or turn while the mouse is down. It is sent when the mouse is let go. */
  let live = $state<Matrix>(IDENTITY);
  let guides = $state<{ x: number[]; y: number[] }>({ x: [], y: [] });
  /** The button is down. A gesture that waits for the core starts only if it still is. */
  let pressed = false;

  const objects = $derived($document === null ? [] : objectsInOrder($document));
  const empty = $derived(objects.length === 0);
  const forTabs = $derived($document === null ? [] : canHaveTabs($document, $snapshot.settings.kind));
  /** All the tabs are known, also those that a mill places on its own, which come with its preview. */
  const tabsKnown = $derived($snapshot.settings.kind !== "grbl-mill" || $shownMillPreview !== null);
  const corner = $derived(startCorner($snapshot.settings));
  /** Where the head starts: for a plotter it follows what is cut, with the weeding frame around it. */
  const start = $derived.by(() => {
    if ($printOrigin !== null) return $printOrigin;
    const layers = new Map($document?.layers.map(({ id, plot }) => [id, plot]));
    const job = drawingBounds(objects.flatMap((o) => {
      const plot = layers.get(o.layer);
      if (!plot?.enabled || o.bounds === null) return [];
      const m = $weeding.on && plot.tool === "knife" ? $weeding.margin : 0;
      const [x0, y0, x1, y1] = o.bounds;
      return [{ ...o, bounds: [x0 - m, y0 - m, x1 + m, y1 + m] as Box }];
    }));
    return headStart(job, corner, $snapshot.settings.kind === "hpgl-plotter");
  });
  const head = $derived(headAt($snapshot, start));
  /** The paths, made again only when the document or the selection changes, not while dragging. */
  const scene = $derived($document === null ? null : buildScene($document, $selection, () => new Path2D(), $snapshot.settings.kind, $dark));

  /** The pixels of an image as a small canvas, which is drawn with the matrix of its object. */
  function bitmapOf(pixels: Uint8ClampedArray, width: number, height: number): CanvasImageSource {
    const bitmap = window.document.createElement("canvas");
    bitmap.width = width;
    bitmap.height = height;
    bitmap.getContext("2d")?.putImageData(new ImageData(pixels as Uint8ClampedArray<ArrayBuffer>, width, height), 0, 0);
    return bitmap;
  }

  // The pixels of the images are asked for once, when an image comes into the document.
  $effect(() => {
    const images = objects.filter((o) => o.image).map((o) => ({ id: o.id, width: o.image!.width, height: o.image!.height }));
    void loadImages(images, bitmapOf);
  });
  /** The bounds of the objects that are not selected, which a move snaps to. */
  const others = $derived(
    objects.filter((o) => !$selection.includes(o.id) && o.bounds !== null).map((o) => o.bounds as Box),
  );

  const world = (px: number, py: number): [number, number] => [(px - view.x) / view.scale, (py - view.y) / view.scale];

  /** Shows all the objects in the room beside the rulers. */
  let bar = $state<HTMLElement>();

  function fitView() {
    if (size.width === 0) return;
    // What lies under the bar in the corner could not be seen.
    const height = size.height - (bar?.offsetHeight ?? 0);
    if (empty) {
      // The origin in the corner where the head starts, and the room beside it for the drawing.
      view = {
        scale: 1,
        x: corner.right ? size.width - EMPTY_MARGIN : RULER + EMPTY_MARGIN,
        y: corner.bottom ? height - EMPTY_MARGIN : RULER + EMPTY_MARGIN,
      };
      return;
    }
    const [low, , , high] = $printMarks ?? [];
    const marks = low && high ? [{ bounds: [low[0] - 4, low[1] - 4, high[0] + 4, high[1] + 4] } as ObjectView] : [];
    const fitted = fit(drawingBounds([...objects, ...marks]), { width: size.width - RULER, height: height - RULER });
    view = { ...fitted, x: fitted.x + RULER, y: fitted.y + RULER };
  }

  const ready = $derived(size.width > 0);
  // The first size of the window, also with nothing drawn yet, the first objects, another machine for an empty
  // canvas: show all of it.
  const emptyCorner = $derived(empty ? `${corner.right} ${corner.bottom}` : "");
  $effect(() => {
    void emptyCorner;
    if (ready) untrack(fitView);
  });

  // An import, an open or a new project: show all of it.
  $effect(() => {
    void $fitRequests;
    untrack(fitView);
  });

  $effect(() => {
    if (box === undefined) return;
    // The size of now: the observer speaks only with the first picture, which may come late, and the
    // view must not jump under a drawing that has already begun.
    size = { width: box.clientWidth, height: box.clientHeight };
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
    if (canvas === undefined || scene === null) return;
    const ctx = canvas.getContext("2d");
    if (ctx === null) return;
    paint(ctx, window.devicePixelRatio || 1);
  });

  const base = baseCache();

  function paint(ctx: CanvasRenderingContext2D, dpr: number) {
    const { scale } = view;
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(0, 0, size.width * dpr, size.height * dpr);
    const toScreen: DOMMatrix2DInit = { a: scale * dpr, b: 0, c: 0, d: scale * dpr, e: view.x * dpr, f: view.y * dpr };
    ctx.setTransform(toScreen);
    ctx.lineWidth = 1 / scale;

    if ($grid.show) {
      const step = gridStep($grid.size, scale);
      const [x0, y0] = world(0, 0);
      const [x1, y1] = world(size.width, size.height);
      ctx.strokeStyle = themeColor("grid");
      ctx.beginPath();
      for (let x = Math.ceil(x0 / step) * step; x <= x1; x += step) {
        ctx.moveTo(x, y0);
        ctx.lineTo(x, y1);
      }
      for (let y = Math.ceil(y0 / step) * step; y <= y1; y += step) {
        ctx.moveTo(x0, y);
        ctx.lineTo(x1, y);
      }
      ctx.stroke();
    }

    // The material of the nesting, and dashed what is left of it inside the free edge.
    if ($nestingOpen && invalidNesting($nesting).length === 0) {
      const [mx0, my0, mx1, my1] = materialBox($nesting, feedAxis($snapshot.settings), corner, start);
      const { edge } = $nesting;
      ctx.fillStyle = themeColor("material");
      ctx.strokeStyle = themeColor("material-edge");
      ctx.fillRect(mx0, my0, mx1 - mx0, my1 - my0);
      ctx.strokeRect(mx0, my0, mx1 - mx0, my1 - my0);
      ctx.setLineDash([4 / scale, 3 / scale]);
      ctx.strokeRect(mx0 + edge, my0 + edge, mx1 - mx0 - 2 * edge, my1 - my0 - 2 * edge);
      ctx.setLineDash([]);
    }

    // The selected objects with the matrix of the gesture on top of the view.
    drawObjects(ctx, scene!, live, scale, $bitmaps, base(ctx, scene!));

    // The cuts of a prepared job of the mill, shallow ones first, so that the deepest are on top.
    if ($shownMillPreview !== null) {
      const cuts = [...$shownMillPreview.cuts].sort((a, b) => a.depth - b.depth);
      ctx.lineWidth = 2 / scale;
      for (const cut of cuts) {
        ctx.strokeStyle = depthColor(cut.depth, ($document?.stock.mill.thickness ?? 0), $dark);
        ctx.beginPath();
        cut.points.forEach(([x, y], k) => (k === 0 ? ctx.moveTo(x, y) : ctx.lineTo(x, y)));
        ctx.stroke();
      }
      ctx.lineWidth = 1 / scale;
    }

    // What the beam burns: a strip as wide as it is, and its middle. It waits for the end of a move of the shapes.
    if ($shownBurned.length > 0 && live.every((v, i) => v === IDENTITY[i])) {
      const strokeAll = (width: (kerf: number) => number) => {
        for (const { kerf, points } of $shownBurned) {
          ctx.lineWidth = width(kerf);
          ctx.beginPath();
          points.forEach(([x, y], k) => (k === 0 ? ctx.moveTo(x, y) : ctx.lineTo(x, y)));
          ctx.stroke();
        }
      };
      ctx.save();
      ctx.strokeStyle = themeColor("beam");
      ctx.lineCap = ctx.lineJoin = "round";
      strokeAll(() => 1 / scale);
      ctx.globalAlpha = 0.35;
      strokeAll((kerf) => kerf);
      ctx.restore();
    }

    // Where the head stands when the job starts.
    const arm = 8 / scale;
    ctx.strokeStyle = themeColor("bad");
    ctx.beginPath();
    ctx.moveTo(start[0] - arm, start[1]);
    ctx.lineTo(start[0] + arm, start[1]);
    ctx.moveTo(start[0], start[1] - arm);
    ctx.lineTo(start[0], start[1] + arm);
    ctx.stroke();

    // The marks of a sheet that is printed, as they are printed.
    ctx.strokeStyle = themeColor("ink");
    ctx.beginPath();
    for (const [x, y] of $printMarks ?? []) {
      ctx.moveTo(x - 4, y);
      ctx.lineTo(x + 4, y);
      ctx.moveTo(x, y - 4);
      ctx.lineTo(x, y + 4);
    }
    ctx.stroke();
    const first = $printMarks?.[$printFirst];
    if (first !== undefined) {
      ctx.beginPath();
      ctx.arc(first[0], first[1], 3, 0, Math.PI * 2);
      ctx.stroke();
    }

    ctx.strokeStyle = themeColor("guide");
    ctx.beginPath();
    const [gx0, gy0] = world(0, 0);
    const [gx1, gy1] = world(size.width, size.height);
    for (const x of guides.x) {
      ctx.moveTo(x, gy0);
      ctx.lineTo(x, gy1);
    }
    for (const y of guides.y) {
      ctx.moveTo(gx0, y);
      ctx.lineTo(gx1, y);
    }
    ctx.stroke();

    if (gesture?.kind === "draw") {
      const [ax, ay] = gesture.from;
      const [bx, by] = gesture.to;
      ctx.strokeStyle = themeColor("accent");
      ctx.beginPath();
      if ($tool === "line") {
        ctx.moveTo(ax, ay);
        ctx.lineTo(bx, by);
      } else if ($tool === "ellipse") {
        ctx.ellipse((ax + bx) / 2, (ay + by) / 2, Math.abs(bx - ax) / 2, Math.abs(by - ay) / 2, 0, 0, Math.PI * 2);
      } else {
        ctx.rect(ax, ay, bx - ax, by - ay);
      }
      ctx.stroke();
    }

    // In px of the screen from here on.
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.lineWidth = 1;
    if ($selectionBox !== null) {
      const frame = boundsAfter($selectionBox, live);
      // 4 px outside the objects, so that an outline on the edge of the frame still shows.
      const [fx0, fy0] = [frame[0] * scale + view.x - 4, frame[1] * scale + view.y - 4];
      const [fx1, fy1] = [frame[2] * scale + view.x + 4, frame[3] * scale + view.y + 4];
      ctx.strokeStyle = themeColor("accent");
      ctx.setLineDash([4, 3]);
      ctx.strokeRect(fx0, fy0, fx1 - fx0, fy1 - fy0);
      ctx.setLineDash([]);
      if (gesture === null && $tool === "select") {
        ctx.fillStyle = themeColor("field");
        for (const h of handlePoints($selectionBox, view)) {
          if (h.handle === "rotate") {
            ctx.beginPath();
            ctx.arc(h.x, h.y, 4, 0, Math.PI * 2);
            ctx.fill();
            ctx.stroke();
          } else {
            ctx.fillRect(h.x - 3.5, h.y - 3.5, 7, 7);
            ctx.strokeRect(h.x - 3.5, h.y - 3.5, 7, 7);
          }
        }
      }
    }
    // The tabs, with the one that is dragged in its new place.
    let shown = $tabs;
    if (gesture?.kind === "tab") {
      const { tab, others } = gesture;
      shown = [...shown.filter(({ object }) => object !== tab.object), ...others.map((at) => ({ object: tab.object, at })), tab];
    }
    ctx.fillStyle = themeColor("accent");
    ctx.strokeStyle = themeColor("field");
    ctx.lineWidth = 2;
    for (const { object, at } of shown) {
      const [x, y] = $selection.includes(object) ? apply(live, at) : at;
      ctx.beginPath();
      ctx.arc(x * scale + view.x, y * scale + view.y, $tool === "tabs" ? TAB_PX : TAB_PX - 2, 0, Math.PI * 2);
      ctx.fill();
      ctx.stroke();
    }
    ctx.lineWidth = 1;
    if (gesture?.kind === "band") {
      const [ax, ay] = gesture.from;
      const [bx, by] = gesture.to;
      ctx.strokeStyle = themeColor("accent");
      ctx.fillStyle = themeColor("band");
      const [px, py] = [ax * scale + view.x, ay * scale + view.y];
      ctx.fillRect(px, py, (bx - ax) * scale, (by - ay) * scale);
      ctx.strokeRect(px, py, (bx - ax) * scale, (by - ay) * scale);
    }

    // The rulers, over the drawing.
    ctx.fillStyle = themeColor("panel");
    ctx.fillRect(0, 0, size.width, RULER);
    ctx.fillRect(0, 0, RULER, size.height);
    ctx.fillStyle = themeColor("muted");
    ctx.strokeStyle = themeColor("edge");
    ctx.font = '11px "IBM Plex Sans", sans-serif';
    ctx.beginPath();
    for (const tick of rulerTicks(scale, view.x, size.width)) {
      if (tick.px < RULER) continue;
      ctx.moveTo(tick.px, RULER - 6);
      ctx.lineTo(tick.px, RULER);
      ctx.fillText(String((corner.right ? -tick.mm : tick.mm) || 0), tick.px + 2, 10);
    }
    for (const tick of rulerTicks(scale, view.y, size.height)) {
      if (tick.px < RULER) continue;
      ctx.moveTo(RULER - 6, tick.px);
      ctx.lineTo(RULER, tick.px);
      ctx.save();
      ctx.translate(10, tick.px - 2);
      ctx.rotate(-Math.PI / 2);
      // Both rulers count from the corner of the head onto the material: y up, the other way than the screen.
      ctx.fillText(String((corner.bottom ? -tick.mm : tick.mm) || 0), 0, 0);
      ctx.restore();
    }
    ctx.stroke();
  }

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

  function local(event: PointerEvent): [number, number] {
    const rectangle = canvas!.getBoundingClientRect();
    return [event.clientX - rectangle.left, event.clientY - rectangle.top];
  }

  async function down(event: PointerEvent) {
    pressed = true;
    // A pointer that the browser does not know (a test, or one already gone) cannot be captured.
    try {
      canvas?.setPointerCapture(event.pointerId);
    } catch {
      // The gesture still works while the pointer stays over the canvas.
    }
    const [px, py] = local(event);
    const at = world(px, py);
    // The middle button pans, with any tool.
    if (event.button === 1) {
      gesture = { kind: "pan", at: [event.clientX, event.clientY] };
      return;
    }
    if ($tool === "tabs") {
      await downOnTabs(at);
      return;
    }
    if ($tool === "place") {
      choosePlaceNear(at[0], at[1]);
      return;
    }
    if ($tool === "text") {
      const [x, y] = $grid.snap ? snapPoint(at, others, $grid, NEAR_PX / view.scale) : at;
      newText(x, y);
      return;
    }
    if ($tool !== "select") {
      const start = $grid.snap ? snapPoint(at, others, $grid, NEAR_PX / view.scale) : at;
      gesture = { kind: "draw", from: start, to: start };
      return;
    }
    const current = $selectionBox;
    const handle = current === null ? null : handleAt(current, view, px, py);
    if (current !== null && handle !== null) {
      gesture = handle === "rotate" ? { kind: "rotate", from: at, box: current } : { kind: "resize", handle, box: current };
      return;
    }
    const additive = event.shiftKey;
    const hit = $selection.length > 0 && !additive ? await keepIfSelected(at) : await pickAt(at[0], at[1], NEAR_PX / view.scale, additive);
    // A quick click: the button was let go while the core was asked, so nothing is dragged.
    if (!pressed) return;
    if (hit !== null && !additive && $selectionBox !== null) {
      gesture = { kind: "move", from: at, box: $selectionBox };
    } else if (hit === null) {
      gesture = { kind: "band", from: at, to: at, additive };
    }
  }

  /** Takes the tab under the mouse, or starts a new one on the outline there. */
  async function downOnTabs(at: [number, number]) {
    // The automatic tabs of the shape become its own, so they have to be known. A job that cannot be made says why elsewhere.
    await previewMill().catch(() => {});
    if (!tabsKnown) return;
    const reach = NEAR_TAB_PX / view.scale;
    const hit = tabAt($tabs, at, reach);
    const tab = hit ?? onOutline(forTabs, at, reach);
    if (tab === null) return;
    const others = $tabs.filter((other) => other !== hit && other.object === tab.object).map((other) => other.at);
    gesture = { kind: "tab", tab, others, from: at, remove: hit !== null };
    // A quick click: the button was let go in the meantime.
    if (!pressed) await up();
  }

  /** A click on an object that is already selected keeps the whole selection, so that it can be dragged together. */
  async function keepIfSelected(at: [number, number]): Promise<number | null> {
    const before = $selection;
    const hit = await pickAt(at[0], at[1], NEAR_PX / view.scale, false);
    if (hit !== null && before.includes(hit)) selection.set(before);
    return hit;
  }

  function move(event: PointerEvent) {
    if (gesture === null) return;
    // No button is down any more (it was let go outside the canvas): the gesture is over.
    if (event.buttons === 0) {
      void up();
      return;
    }
    const [px, py] = local(event);
    const at = world(px, py);
    switch (gesture.kind) {
      case "pan":
        view = pan(view, event.clientX - gesture.at[0], event.clientY - gesture.at[1]);
        gesture = { kind: "pan", at: [event.clientX, event.clientY] };
        break;
      case "move": {
        const snapped = snapMove(
          gesture.box, at[0] - gesture.from[0], at[1] - gesture.from[1], others, $grid.snap ? $grid : null, NEAR_PX / view.scale,
        );
        live = translate(snapped.dx, snapped.dy);
        guides = snapped.guides;
        break;
      }
      case "resize": {
        // With Shift the proportion is kept, and a snap in one direction would break it.
        const snapped = event.shiftKey
          ? { to: at, guides: { x: [], y: [] } }
          : snapResize(gesture.handle, at, others, $grid.snap ? $grid : null, NEAR_PX / view.scale);
        live = resize(gesture.box, gesture.handle, snapped.to, event.shiftKey);
        guides = snapped.guides;
        break;
      }
      case "rotate":
        live = rotate(gesture.box, gesture.from, at, event.shiftKey);
        break;
      case "tab": {
        const { tab, from, remove } = gesture;
        if (remove && Math.hypot(at[0] - from[0], at[1] - from[1]) * view.scale < 3) break;
        const place = onOutline(objects.filter(({ id }) => id === tab.object), at);
        if (place !== null) gesture = { ...gesture, tab: place, remove: false };
        break;
      }
      case "band":
        gesture = { ...gesture, to: at };
        break;
      case "draw":
        gesture = { ...gesture, to: $grid.snap ? snapPoint(at, others, $grid, NEAR_PX / view.scale) : at };
        break;
    }
  }

  async function up() {
    pressed = false;
    const done = gesture;
    gesture = null;
    guides = { x: [], y: [] };
    if (done === null) return;
    if (done.kind === "move" || done.kind === "resize" || done.kind === "rotate") {
      const matrix = live;
      if (matrix.some((v, i) => v !== IDENTITY[i])) await transformSelection(matrix);
      live = IDENTITY;
    } else if (done.kind === "band") {
      const [ax, ay] = done.from;
      const [bx, by] = done.to;
      if (Math.abs(bx - ax) * view.scale > 2 || Math.abs(by - ay) * view.scale > 2) {
        await pickInside([Math.min(ax, bx), Math.min(ay, by), Math.max(ax, bx), Math.max(ay, by)], done.additive);
      }
    } else if (done.kind === "tab") {
      await setTabs(done.tab.object, done.remove ? done.others : [...done.others, done.tab.at]);
    } else if (done.kind === "draw" && $tool !== "select" && $tool !== "tabs" && $tool !== "text" && $tool !== "place") {
      const [ax, ay] = done.from;
      const [bx, by] = done.to;
      if ($tool === "line") {
        if (Math.hypot(bx - ax, by - ay) > 0.1) await addShape("line", ax, ay, bx - ax, by - ay);
      } else if (Math.abs(bx - ax) > 0.1 && Math.abs(by - ay) > 0.1) {
        await addShape($tool, Math.min(ax, bx), Math.min(ay, by), Math.abs(bx - ax), Math.abs(by - ay));
      }
    }
  }
</script>

<section class="preview" bind:this={box}>
  {#if empty && $tool === "select"}
    <p class="empty">{$t("Import a drawing (SVG, DXF) or an image to start, or draw a shape.")}</p>
  {/if}
  <canvas
    bind:this={canvas}
    data-test="preview"
    class:drawing={$tool !== "select"}
    style:width="{size.width}px"
    style:height="{size.height}px"
    onpointerdown={down}
    onpointermove={move}
    onpointerup={up}
    onpointercancel={up}
    ondblclick={() => $tool === "select" && $selection.length === 1 && changeText($selection[0])}
  ></canvas>
  <!-- Over the canvas, which is then not drawn again for every step of the head. -->
  {#if head !== null}
    <div class="heads" style:top="{RULER}px" style:left="{RULER}px">
      <div class="head" data-test="head" data-x={head[0]} data-y={head[1]}
        style:transform="translate({head[0] * view.scale + view.x - RULER}px, {head[1] * view.scale + view.y - RULER}px)"></div>
    </div>
  {/if}
  {#if $snapshot.broken !== null}
    <div class="heads" style:top="{RULER}px" style:left="{RULER}px">
      <div class="place" data-test="place-mark" data-x={$snapshot.broken.x} data-y={$snapshot.broken.y}
        style:transform="translate({$snapshot.broken.x * view.scale + view.x - RULER}px, {$snapshot.broken.y * view.scale + view.y - RULER}px)"></div>
    </div>
  {/if}
  {#if $tool === "place"}
    <p class="how" data-test="place-how" style:top="{RULER + 8}px">{$t("Click where the job goes on.")}</p>
  {/if}
  {#if $tool === "tabs"}
    <p class="how" data-test="tabs-how" style:top="{RULER + 8}px">
      {$t(!tabsKnown || forTabs.length === 0
        ? "Tabs go on closed shapes that are cut out. Switch such a layer on and set its values."
        : "Click an outline to add a tab. Drag a tab to move it, click it to remove it.")}
    </p>
  {/if}
  {#if $tool === "text" && $textEdit === null}
    <p class="how" data-test="text-how" style:top="{RULER + 8}px">{$t("Click where the text begins.")}</p>
  {/if}
  <p class="hint">{$t(head === null ? "The cross is where the head stands: the job starts there." : "The job starts at the cross. The ring is where the head is now.")}</p>
  <div class="view" bind:this={bar}>
    <label class="check"><input type="checkbox" data-test="grid-show" bind:checked={$grid.show} />{$t("Grid")}</label>
    <label class="check"><input type="checkbox" data-test="grid-snap" bind:checked={$grid.snap} />{$t("Snap")}</label>
    <label class="check"><input type="number" class="step" min="0.1" step="1" data-test="grid-size" aria-label={$t("Size of the grid in mm")} bind:value={$grid.size} />mm</label>
    <button class="quiet" onclick={fitView}><Icon name="fit" size={18} />{$t("Fit")}</button>
  </div>
</section>

<style>
  .preview {
    position: relative;
    flex: 1;
    min-width: 0;
    overflow: hidden;
  }
  canvas {
    display: block;
    cursor: default;
    touch-action: none;
  }
  canvas.drawing {
    cursor: crosshair;
  }
  .heads {
    position: absolute;
    right: 0;
    bottom: 0;
    overflow: hidden;
    pointer-events: none;
  }
  /* The machine says where it is five times a second: between that the ring goes on evenly. */
  .head {
    position: absolute;
    top: -10px;
    left: -10px;
    box-sizing: border-box;
    width: 20px;
    height: 20px;
    border: 3px solid var(--bad);
    border-radius: 50%;
    background: radial-gradient(circle, var(--bad) 2px, transparent 2.5px);
    box-shadow: 0 0 0 2px var(--field), inset 0 0 0 1px var(--field);
    transition: transform 0.25s linear;
  }
  /* Where a job that was broken off goes on. */
  .place {
    position: absolute;
    top: -13px;
    left: -13px;
    width: 26px;
    height: 26px;
    background:
      linear-gradient(var(--accent), var(--accent)) center / 3px 100% no-repeat,
      linear-gradient(var(--accent), var(--accent)) center / 100% 3px no-repeat,
      linear-gradient(var(--field), var(--field)) center / 7px 100% no-repeat,
      linear-gradient(var(--field), var(--field)) center / 100% 7px no-repeat;
  }
  .empty {
    position: absolute;
    top: 40%;
    right: 40px;
    left: 64px;
    margin: 0;
    text-align: center;
    color: var(--muted);
    font-size: 16px;
    pointer-events: none;
  }
  .how {
    position: absolute;
    left: 50%;
    box-sizing: border-box;
    width: max-content;
    max-width: calc(100% - 72px);
    margin: 0;
    padding: 6px 12px;
    border: 1px solid var(--line);
    border-radius: 6px;
    transform: translateX(-50%);
    background: var(--panel);
    pointer-events: none;
  }
  .hint {
    position: absolute;
    bottom: 58px;
    right: 12px;
    margin: 0;
    color: var(--muted);
    font-size: 12px;
    pointer-events: none;
  }
  .view {
    position: absolute;
    right: 12px;
    bottom: 12px;
    display: flex;
    flex-wrap: wrap;
    max-width: calc(100% - 48px);
    box-sizing: border-box;
    align-items: center;
    gap: 4px 14px;
    padding: 4px 4px 4px 12px;
    border: 1px solid var(--line);
    border-radius: 6px;
    background: var(--panel);
  }
  /* The narrow window has no room for the hint above two rows. */
  @media (max-width: 1240px) {
    .hint {
      display: none;
    }
  }
  .step {
    width: 56px;
    height: 28px;
  }
</style>
