<script lang="ts">
  import { renderers } from "./bench/renderers";
  import { formatReport, runBenchFullWindow } from "./bench/run";
  import { makeScene } from "./bench/scene";
  import type { View } from "./bench/view";
  import { t } from "./lib/i18n";

  let running = $state(false);
  let progress = $state("");
  let report = $state("");
  let interactive = $state(false);
  let rendererName = $state("path2d");
  let fps = $state(0);
  let canvas = $state<HTMLCanvasElement>();

  async function run() {
    // The interactive view would take frames away from the measurement.
    interactive = false;
    running = true;
    report = "";
    try {
      report = formatReport(await runBenchFullWindow(5, true, (label) => (progress = label)));
    } catch (e) {
      report = String(e);
    }
    running = false;
    progress = "";
  }

  // The interactive view: the same scene, dragged with the mouse and zoomed with the wheel.
  $effect(() => {
    if (!interactive || canvas === undefined) return;
    const element = canvas;
    const dpr = window.devicePixelRatio;
    const size = { width: element.clientWidth, height: element.clientHeight, dpr };
    element.width = Math.round(size.width * dpr);
    element.height = Math.round(size.height * dpr);
    const ctx = element.getContext("2d")!;
    const scene = makeScene({ paths: 10_000, points: 20, layers: 5, seed: 1 });
    const renderer = renderers.find((r) => r.name === rendererName)!;
    renderer.prepare(scene);
    const view: View = {
      scale: 1,
      x: (size.width - scene.width) / 2,
      y: (size.height - scene.height) / 2,
    };

    let dragging = false;
    const down = () => (dragging = true);
    const up = () => (dragging = false);
    const move = (event: PointerEvent) => {
      if (!dragging) return;
      view.x += event.movementX;
      view.y += event.movementY;
    };
    const wheel = (event: WheelEvent) => {
      event.preventDefault();
      const rect = element.getBoundingClientRect();
      const mx = event.clientX - rect.left;
      const my = event.clientY - rect.top;
      const scale = Math.min(20, Math.max(0.2, view.scale * Math.exp(-event.deltaY * 0.002)));
      // Keep the point under the cursor where it is.
      view.x = mx - ((mx - view.x) / view.scale) * scale;
      view.y = my - ((my - view.y) / view.scale) * scale;
      view.scale = scale;
    };
    element.addEventListener("pointerdown", down);
    window.addEventListener("pointerup", up);
    element.addEventListener("pointermove", move);
    element.addEventListener("wheel", wheel, { passive: false });

    let frame = 0;
    let last = performance.now();
    let smooth = 60;
    const step = (now: number) => {
      renderer.draw(ctx, scene, view, size);
      smooth = smooth * 0.9 + (1000 / Math.max(1, now - last)) * 0.1;
      last = now;
      fps = Math.round(smooth);
      frame = requestAnimationFrame(step);
    };
    frame = requestAnimationFrame(step);

    return () => {
      cancelAnimationFrame(frame);
      element.removeEventListener("pointerdown", down);
      window.removeEventListener("pointerup", up);
      element.removeEventListener("pointermove", move);
      element.removeEventListener("wheel", wheel);
    };
  });
</script>

<section>
  <h2>{$t("Canvas benchmark")}</h2>
  <button onclick={run} disabled={running}>{$t("Run benchmark")}</button>
  {#if running}
    <span>{$t("Running")}: {progress}</span>
  {/if}
  {#if report !== ""}
    <pre>{report}</pre>
  {/if}

  <h2>{$t("Interactive view")}</h2>
  <label><input type="checkbox" bind:checked={interactive} /> {$t("Interactive view")}</label>
  {#if interactive}
    <label>
      {$t("Renderer")}:
      <select bind:value={rendererName}>
        {#each renderers as renderer (renderer.name)}
          <option value={renderer.name}>{renderer.name}</option>
        {/each}
      </select>
    </label>
    <span>{fps} fps</span>
    <p>{$t("Drag to pan, scroll to zoom")}</p>
    <canvas
      bind:this={canvas}
      style="width: 100%; height: 480px; border: 1px solid #888; touch-action: none"
    ></canvas>
  {/if}
</section>
