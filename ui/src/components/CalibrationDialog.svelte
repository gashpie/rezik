<script lang="ts">
  import { applyCalibration, calibrationNeeds, calibrationPattern, cutCalibrationPattern, runFeedTest, snapshot, stop } from "../lib/app";
  import { pictureBox, svgMatrix, type Pattern } from "../lib/calibration";
  import { t } from "../lib/i18n";
  import Elsewhere from "./Elsewhere.svelte";
  import { number } from "../lib/settings";

  type Step = "prepare" | "confirm" | "cutting" | "look" | "done" | "feeding" | "fed";

  let dialog: HTMLDialogElement;
  let step = $state<Step>("prepare");
  let pattern = $state<Pattern | null>(null);
  let power = $state("10");
  let feed = $state("600");
  let chosen = $state<number | null>(null);
  // The long side of the pattern that is cut next, and of the one that was cut last.
  let size = $state("100");
  let drawn = $state(100);
  const sizeValid = $derived(number(size) >= 50 && number(size) <= 2000);
  // The pattern and 10 mm around it.
  const room = $derived(sizeValid ? number(size) + 10 : null);
  let long = $state("");
  let short = $state("");
  let problem = $state<string | null>(null);
  let feedLength = $state("500");
  const feedValid = $derived(number(feedLength) >= 50 && number(feedLength) <= 5000);

  const job = $derived($snapshot.job);
  // A plotter has no power and no speed of the application, and its origin is set on its panel.
  const plotter = $derived($snapshot.settings.kind === "hpgl-plotter");
  // A mill engraves the pattern with one of its tools, a few tenths of a millimetre deep.
  const mill = $derived($snapshot.settings.kind === "grbl-mill");
  let millTool = $state<number | null>(null);
  let depth = $state("0.2");
  const engraveTool = $derived(millTool ?? $snapshot.settings.tools[0]?.number ?? null);
  // Follows the state of the machine: the text says what a cut still waits for.
  const needs = $derived(($snapshot, calibrationNeeds()));
  const cutValid = $derived(
    sizeValid &&
      (plotter ||
        (mill && engraveTool !== null && number(depth) > 0 && number(depth) <= 2) ||
        (!mill && number(power) > 0 && number(power) <= 100 && number(feed) > 0 && Number.isFinite(number(feed)))),
  );
  const measured = $derived(number(long) > 0 && number(short) > 0);

  // This cut was seen as loaded or running, so its end is not the end of an earlier job.
  let seenGoing = false;

  // The cut has ended: look at it, or say why it did not end well.
  $effect(() => {
    if (step !== "cutting" && step !== "feeding") {
      seenGoing = false;
      return;
    }
    if (job.type === "Loaded" || job.type === "Running") seenGoing = true;
    if (!seenGoing) return;
    if (job.type === "Finished") step = step === "feeding" ? "fed" : "look";
    else if (job.type === "Stopped" || job.type === "Failed") {
      problem = job.type === "Failed" ? job.reason : "The cut was stopped.";
      step = "prepare";
    }
  });

  /** Opens the guide at its first step. */
  export async function open() {
    step = "prepare";
    problem = null;
    chosen = null;
    dialog.showModal();
    try {
      pattern ??= await calibrationPattern();
    } catch (failure) {
      problem = failure instanceof Error ? failure.message : String(failure);
    }
  }

  async function cut() {
    drawn = number(size);
    long = String(drawn);
    short = String(drawn / 2);
    // For a plotter the power only says that the tool is down.
    problem = plotter
      ? await cutCalibrationPattern(100, 600, drawn)
      : mill
        ? await cutCalibrationPattern(100, 600, drawn, { tool: engraveTool!, depth: number(depth) })
        : await cutCalibrationPattern(number(power), number(feed), drawn);
    step = problem === null ? "cutting" : "prepare";
  }

  /** The test of the feed of a plotter: it draws marks, and the user looks at them. */
  async function testFeed() {
    problem = await runFeedTest(number(feedLength));
    step = problem === null ? "feeding" : "prepare";
  }

  async function apply() {
    if (pattern === null || chosen === null) return;
    problem = await applyCalibration(pattern.pictures[chosen].seen, number(long), number(short), drawn);
    if (problem === null) step = "done";
  }

  function again() {
    chosen = null;
    problem = null;
    step = "prepare";
  }
</script>

<dialog bind:this={dialog} data-test="calibration" data-step={step}>
  <h2>{$t("Calibration of the machine")}</h2>

  {#if step === "prepare" || step === "confirm"}
    <p>{$t("The machine cuts a test pattern: a rectangle with a letter F, twice as long as it is high. From how it lies on the table and what it measures, the directions of the axes and the scale are set.")} {$t("A larger pattern gives a finer scale: an error of the ruler counts less on a longer side.")}</p>
    <label>{$t("Long side of the pattern mm")}
      <input data-test="calibration-size" bind:value={size} inputmode="decimal" />
    </label>
    {#if room === null}
      <p class="warn" data-test="calibration-size-bad">{$t("The long side of the pattern must be from 50 to 2000 mm.")}</p>
    {:else}
      <p data-test="calibration-room">{$t("Free room needed from the origin, mm")}: <strong>{room}</strong></p>
    {/if}
    {#if plotter}
      <ol data-test="calibration-plotter">
        <li>{$t("Load a piece of material larger than the pattern, and put a pen or the knife in the holder.")}</li>
        <li><strong>{$t("Set the origin on the panel of the plotter, with that much free material in both directions from it.")}</strong></li>
        <li>{$t("Set the speed on the panel to the one in the settings of the machine.")}</li>
      </ol>
    {:else if mill}
      <ol data-test="calibration-mill">
        <li>{$t("Put on eye protection and clamp a flat piece of scrap on the table.")}</li>
        <li><strong>{$t("Move the tool to a place with that much free scrap in every direction: it is not known yet which way the machine will go.")}</strong></li>
        <li>{$t("Set the origin there, and the zero of Z on the top of the scrap.")}</li>
        <li>{$t("The pattern is only engraved: a V bit or a small tool, a few tenths of a millimetre deep.")}</li>
      </ol>
      <label>{$t("Tool")}
        <select data-test="calibration-tool" value={engraveTool} onchange={(e) => (millTool = Number(e.currentTarget.value))}>
          {#each $snapshot.settings.tools as tool (tool.number)}
            <option value={tool.number}>{tool.number} {tool.name}</option>
          {/each}
        </select>
      </label>
      <label>{$t("Depth mm")}
        <input data-test="calibration-depth" bind:value={depth} inputmode="decimal" />
      </label>
    {:else}
      <ol>
        <li>{$t("Put on eye protection and fix a piece of scrap on the table.")}</li>
        <li><strong>{$t("Move the head to a place with that much free table in every direction: it is not known yet which way the machine will go.")}</strong></li>
        <li>{$t("Set the origin there, in the panel of the machine.")}</li>
        <li>{$t("Choose a low power that only marks the scrap.")}</li>
      </ol>
      <label>{$t("Power %")}
        <input data-test="calibration-power" bind:value={power} inputmode="decimal" />
      </label>
      <label>{$t("Speed mm/min")}
        <input data-test="calibration-feed" bind:value={feed} inputmode="decimal" />
      </label>
    {/if}
    {#if needs !== null}
      <p class="warn" data-test="calibration-needs">{$t(needs)}</p>
    {/if}
    {#if step === "confirm"}
      <div class="confirm">
        <Elsewhere />
        <p>{$t(plotter ? "Start cutting? The plotter will move." : mill ? "Start milling? The spindle will start and the mill will move." : "Start cutting? The laser will move and switch on.")}</p>
        <button data-test="calibration-confirm" class="danger" onclick={cut} disabled={needs !== null || !cutValid}>{$t("Start cutting")}</button>
        <button onclick={() => (step = "prepare")}>{$t("Cancel")}</button>
      </div>
    {:else}
      <p class="buttons">
        <button data-test="calibration-cut" onclick={() => (step = "confirm")} disabled={needs !== null || !cutValid}>{$t("Cut the test pattern")}</button>
        <button data-test="calibration-close" onclick={() => dialog.close()}>{$t("Close")}</button>
      </p>
      {#if plotter}
        <h3>{$t("The feed of a long job")}</h3>
        <p class="muted">{$t("With a pen: the plotter draws a mark, feeds the material this far and back three times, and draws a mark after each run. The material must be free over the whole length, 50 mm wide.")}</p>
        <label>{$t("Length mm")}
          <input data-test="feed-length" bind:value={feedLength} inputmode="decimal" />
        </label>
        <p class="buttons">
          <button data-test="feed-test" onclick={testFeed} disabled={needs !== null || !feedValid}>{$t("Test the feed")}</button>
        </p>
      {/if}
    {/if}
  {:else if step === "fed"}
    <p data-test="feed-done">{$t("Look at the marks at the start: the first one, and one more after each run there and back. If the material did not slip, they lie in one line. How far the last one is off is the error after three runs. The mark at the far end shows the length that was fed.")}</p>
    <p class="buttons">
      <button onclick={again}>{$t("Back")}</button>
      <button data-test="calibration-finish" onclick={() => dialog.close()}>{$t("Close")}</button>
    </p>
  {:else if step === "cutting" || step === "feeding"}
    <p data-test="calibration-progress">
      {$t(step === "feeding" ? "Testing the feed" : "Cutting the test pattern")}
      {#if job.type === "Running"}: {job.acked} / {job.total}{/if}
    </p>
    <p class="buttons">
      <button data-test="calibration-stop" class="stop" onclick={stop}>{$t("Stop")}</button>
    </p>
  {:else if step === "look" && pattern !== null}
    <p>
      {$t("Stand where you stand when you work at the machine. Which picture shows the pattern as it lies on the table? The top of a picture is the far side of the table.")}
      {$t(plotter ? "Look only at how the letter F lies, not at where the plotter started: it starts every job in its own corner." : "The dot is where the head started.")}
    </p>
    <div class="pictures">
      {#each pattern.pictures as picture, i (i)}
        <button data-test="calibration-picture-{i}" class="picture" class:chosen={chosen === i} onclick={() => (chosen = i)} aria-pressed={chosen === i}>
          <svg viewBox={pictureBox(pattern.long, pattern.short)} role="img" aria-label="{$t('Picture')} {i + 1}">
            <path d={pattern.path} transform={svgMatrix(picture.matrix)} fill="none" stroke="currentColor" stroke-width="2" vector-effect="non-scaling-stroke" />
            {#if !plotter}<circle cx="0" cy="0" r="5" />{/if}
          </svg>
        </button>
      {/each}
    </div>
    <p>{$t("Measure the rectangle on the table, in mm.")}</p>
    <label>{$t("The long side")} ({$t("drawn")} {drawn} mm)
      <input data-test="calibration-long" bind:value={long} inputmode="decimal" />
    </label>
    <label>{$t("The short side")} ({$t("drawn")} {drawn / 2} mm)
      <input data-test="calibration-short" bind:value={short} inputmode="decimal" />
    </label>
    <p class="buttons">
      <button data-test="calibration-apply" onclick={apply} disabled={chosen === null || !measured}>{$t("Save the calibration")}</button>
      <button onclick={() => dialog.close()}>{$t("Cancel")}</button>
    </p>
  {:else if step === "done"}
    <p data-test="calibration-done">{$t("The calibration is saved. Cut the pattern once more to check it: now it should lie as on the screen (the first picture) and measure")} {drawn} × {drawn / 2} mm.</p>
    <p class="buttons">
      <button data-test="calibration-again" onclick={again}>{$t("Cut it once more")}</button>
      <button data-test="calibration-finish" onclick={() => dialog.close()}>{$t("Close")}</button>
    </p>
  {/if}

  {#if problem !== null}
    <p class="bad" data-test="calibration-problem">{$t(problem)}</p>
  {/if}
</dialog>

<style>
  dialog {
    width: min(40rem, 92vw);
    max-height: 92vh;
    border: 1px solid var(--edge);
    border-radius: 6px;
    padding: 1rem 1.25rem;
  }
  dialog::backdrop {
    background: var(--shade);
  }
  h2 {
    margin: 0 0 0.5rem;
  }
  ol {
    padding-left: 1.25rem;
  }
  label {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 1rem;
    margin: 0.25rem 0;
  }
  input {
    width: 10rem;
  }
  .pictures {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 0.5rem;
  }
  .picture {
    padding: 0.25rem;
    background: var(--field);
    border: 2px solid var(--line);
    border-radius: 4px;
    color: var(--ink);
    cursor: pointer;
  }
  .picture.chosen {
    border-color: var(--accent);
    background: var(--chosen);
  }
  .picture svg {
    display: block;
    width: 100%;
  }
  .picture circle {
    fill: var(--stop);
  }
  .confirm {
    border: 1px solid var(--stop);
    border-radius: 4px;
    padding: 0.5rem 0.75rem;
  }
  .danger,
  .stop {
    background: var(--stop);
    color: var(--on-accent);
  }
  .warn {
    color: var(--stop);
  }
  .bad {
    color: var(--stop);
  }
  .buttons {
    display: flex;
    justify-content: flex-end;
    gap: 0.5rem;
    margin: 1rem 0 0;
  }
</style>
