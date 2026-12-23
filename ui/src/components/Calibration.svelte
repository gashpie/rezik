<!-- The guide of the calibration: the machine makes a pattern, and the user says how it lies and what it measures. -->
<script lang="ts">
  import { applyCalibration, awaitAnswer, calibrationNeeds, calibrationPattern, confirmReady, cutCalibrationPattern, runFeedTest, snapshot } from "../lib/app";
  import { pictureBox, svgMatrix, type Pattern } from "../lib/calibration";
  import { t } from "../lib/i18n";
  import { DANGERS } from "../lib/next";
  import { number } from "../lib/settings";
  import Elsewhere from "./Elsewhere.svelte";
  import Field from "./Field.svelte";
  import Icon from "./Icon.svelte";
  import JogPad from "./JogPad.svelte";
  import Steps from "./Steps.svelte";
  import View from "./View.svelte";

  type Step = "prepare" | "confirm" | "cutting" | "look" | "done" | "feeding" | "fed";

  const { onclose }: { onclose: () => void } = $props();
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
  const needs = $derived.by(() => {
    void $snapshot;
    return calibrationNeeds();
  });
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

  calibrationPattern().then((got) => (pattern = got), (failure) => (problem = failure instanceof Error ? failure.message : String(failure)));

  function ask() {
    awaitAnswer();
    step = "confirm";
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

  const STAGES: [string, Step[]][] = [
    ["Preparation", ["prepare", "confirm"]], ["Test pattern", ["cutting", "feeding"]], ["How it lies", ["look", "fed"]], ["Check", ["done"]],
  ];
  const stage = $derived(STAGES.findIndex(([, steps]) => steps.includes(step)));
  const going = $derived(step === "cutting" || step === "feeding");
</script>

{#snippet text(test: string, label: string, value: string, set: (value: string) => void, bad = false)}
  <Field {label}><input data-test={test} class:bad {value} oninput={(e) => set(e.currentTarget.value)} inputmode="decimal" /></Field>
{/snippet}

<View title="{$t('Calibration of the machine')}, {$snapshot.settings.name}" back={$t("Close")} onback={going ? undefined : onclose} test="calibration" {step}>
  {#snippet nav()}
    <ol class="stages">
      {#each STAGES as [name], index (name)}
        <li class:on={index === stage} class:past={index < stage} aria-current={index === stage ? "step" : undefined}>
          <span class="mark">{#if index < stage}<Icon name="check" size={14} />{/if}</span>{$t(name)}
        </li>
      {/each}
    </ol>
  {/snippet}

  <div class="page">
    {#if problem !== null}<p class="wrong" role="alert" data-test="calibration-problem">{$t(problem)}</p>{/if}

    {#if step === "prepare" || step === "confirm"}
      <h2>{$t("The machine makes a test pattern")}</h2>
      <p>{$t("It is a rectangle with a letter F, twice as long as it is high. From how it lies on the table and what it measures, the directions of the axes and the scale are set.")} {$t("A larger pattern gives a finer scale: an error of the ruler counts less on a longer side.")}</p>
      <div class="columns">
        <div class="column">
          {#if plotter}
            <ol data-test="calibration-plotter">
              <li>{$t("Load a piece of material larger than the pattern, and put a pen or the knife in the holder.")}</li>
              <li><strong>{$t("Set the origin on the panel of the plotter, with that much free material in both directions from it.")}</strong></li>
              {#if !$snapshot.settings.speed_control}<li>{$t("Set the speed on the panel to the one in the settings of the machine.")}</li>{/if}
            </ol>
          {:else if mill}
            <ol data-test="calibration-mill">
              <li>{$t("Put on eye protection and clamp a flat piece of scrap on the table.")}</li>
              <li><strong>{$t("Move the tool to a place with that much free scrap in every direction: it is not known yet which way the machine will go.")}</strong></li>
              <li>{$t("Set the origin there, and the zero of Z on the top of the scrap.")}</li>
              <li>{$t("The pattern is only engraved: a V bit or a small tool, a few tenths of a millimetre deep.")}</li>
            </ol>
          {:else}
            <ol>
              <li>{$t("Put on eye protection and fix a piece of scrap on the table.")}</li>
              <li><strong>{$t("Move the head to a place with that much free table in every direction: it is not known yet which way the machine will go.")}</strong></li>
              <li>{$t("Set the origin there.")}</li>
              <li>{$t("Choose a low power that only marks the scrap.")}</li>
            </ol>
          {/if}
          <div class="row">
            {@render text("calibration-size", $t("Long side of the pattern mm"), size, (v) => (size = v), room === null)}
            {#if mill}
              <Field label={$t("Tool")}>
                <select data-test="calibration-tool" value={engraveTool} onchange={(e) => (millTool = Number(e.currentTarget.value))}>
                  {#each $snapshot.settings.tools as tool (tool.number)}<option value={tool.number}>{tool.number}: {tool.name}</option>{/each}
                </select>
              </Field>
              {@render text("calibration-depth", $t("Depth mm"), depth, (v) => (depth = v))}
            {:else if !plotter}
              {@render text("calibration-power", $t("Power %"), power, (v) => (power = v))}
              {@render text("calibration-feed", $t("Speed mm/min"), feed, (v) => (feed = v))}
            {/if}
          </div>
          {#if room === null}
            <p class="problem" data-test="calibration-size-bad">{$t("The long side of the pattern must be from 50 to 2000 mm.")}</p>
          {:else}
            <p data-test="calibration-room">{$t("Free room needed from the origin, mm")}: <strong>{room}</strong></p>
          {/if}
          {#if step === "confirm"}
            <div class="confirm" role="alertdialog" aria-labelledby="pattern-question">
              <h2 id="pattern-question">{$t(mill ? "Start milling?" : "Start cutting?")}</h2>
              <p>{$t(DANGERS[$snapshot.settings.kind])}</p>
              <Elsewhere />
              <div class="buttons">
                <!-- svelte-ignore a11y_autofocus -->
                <button autofocus onclick={() => (step = "prepare")}>{$t("Cancel")}</button>
                <button data-test="calibration-confirm" class="go" onclick={cut} disabled={!$confirmReady || needs !== null || !cutValid}>{$t(mill ? "Start milling" : "Start cutting")}</button>
              </div>
            </div>
          {:else}
            <div class="buttons">
              {#if needs !== null}<p class="muted" data-test="calibration-needs">{$t(needs)}</p>{/if}
              <button class="primary" data-test="calibration-cut" onclick={ask} disabled={needs !== null || !cutValid}>{$t("Cut the test pattern")}</button>
            </div>
          {/if}
          {#if plotter && step === "prepare"}
            <div class="feed">
              <h2>{$t("The feed of a long job")}</h2>
              <p>{$t("With a pen: the plotter draws a mark, feeds the material this far and back three times, and draws a mark after each run. The material must be free over the whole length, 50 mm wide.")}</p>
              <div class="row">
                {@render text("feed-length", $t("Length mm"), feedLength, (v) => (feedLength = v), !feedValid)}
                <button data-test="feed-test" onclick={testFeed} disabled={needs !== null || !feedValid}>{$t("Test the feed")}</button>
              </div>
            </div>
          {/if}
        </div>
        {#if $snapshot.connection.type === "Connected" && !plotter}
          <div class="column machine"><JogPad /><Steps calibrating /></div>
        {/if}
      </div>
    {:else if going}
      <h2>{$t(step === "feeding" ? "Testing the feed" : "Cutting the test pattern")}</h2>
      {#if job.type === "Running"}<progress max={job.total} value={job.acked} data-test="calibration-progress" aria-label={$t("Progress")}></progress>{/if}
      <p class="muted">{$t("Stop in the bar at the bottom ends it.")}</p>
    {:else if step === "fed"}
      <h2>{$t("Do the marks lie in one line?")}</h2>
      <p data-test="feed-done">{$t("Look at the marks at the start: the first one, and one more after each run there and back. If the material did not slip, they lie in one line. How far the last one is off is the error after three runs. The mark at the far end shows the length that was fed.")}</p>
      <div class="buttons">
        <button onclick={again}>{$t("Back")}</button>
        <button class="primary" data-test="calibration-finish" onclick={onclose}>{$t("Close")}</button>
      </div>
    {:else if step === "look" && pattern !== null}
      <h2>{$t("Which picture shows the pattern as it lies on the table?")}</h2>
      <p>
        {$t("Stand where you stand when you work at the machine. The top of a picture is the far side of the table.")}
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
      <h2>{$t("Measure the rectangle on the table")}</h2>
      <div class="row measures">
        {@render text("calibration-long", `${$t("The long side")} (${$t("drawn")} ${drawn}) mm`, long, (v) => (long = v))}
        {@render text("calibration-short", `${$t("The short side")} (${$t("drawn")} ${drawn / 2}) mm`, short, (v) => (short = v))}
      </div>
      <div class="buttons">
        <button onclick={again}>{$t("Back")}</button>
        <button class="primary" data-test="calibration-apply" onclick={apply} disabled={chosen === null || !measured}>{$t("Save the calibration")}</button>
      </div>
    {:else if step === "done"}
      <h2>{$t("The calibration is saved")}</h2>
      <p data-test="calibration-done">{$t("Cut the pattern once more to check it: now it should lie as on the screen (the first picture) and measure")} {drawn} × {drawn / 2} mm.</p>
      <div class="buttons">
        <button data-test="calibration-again" onclick={again}>{$t("Cut it once more")}</button>
        <button class="primary" data-test="calibration-finish" onclick={onclose}>{$t("Close")}</button>
      </div>
    {/if}
  </div>
</View>

<style>
  .page,
  .column,
  .feed {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .page {
    max-width: 940px;
    font-size: 15px;
  }
  .page > h2 {
    font-size: 22px;
  }
  .page > h2:not(:first-child) {
    margin-top: 8px;
    font-size: 18px;
  }
  p {
    max-width: 70ch;
    margin: 0;
  }
  .columns {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: 32px;
  }
  .column {
    flex: 1 1 400px;
    max-width: 580px;
    min-width: 0;
  }
  .machine {
    flex: 0 0 300px;
    padding: 16px;
    border: 1px solid var(--line);
    border-radius: 6px;
    font-size: 14px;
  }
  .column > ol {
    margin: 0;
    padding-left: 20px;
  }
  .column > ol li {
    margin-bottom: 6px;
  }
  .stages {
    margin: 0;
    padding: 6px 10px;
    list-style: none;
  }
  .stages li {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-bottom: 18px;
    color: var(--muted);
  }
  .stages .past {
    color: var(--ink);
  }
  .stages .on {
    color: var(--ink);
    font-weight: 600;
  }
  .mark {
    display: flex;
    align-items: center;
    justify-content: center;
    box-sizing: border-box;
    width: 22px;
    height: 22px;
    border: 2px solid var(--muted);
    border-radius: 50%;
  }
  .past .mark {
    border-color: var(--go);
    background: var(--go);
    color: var(--on-strong);
  }
  .on .mark {
    border-color: var(--accent);
    background: var(--accent);
  }
  .pictures {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 12px;
  }
  .picture {
    height: auto;
    padding: 6px;
    border-width: 2px;
    border-color: var(--line);
  }
  .picture.chosen {
    border-color: var(--accent);
    background: var(--chosen);
  }
  .picture svg {
    display: block;
    width: 100%;
    max-height: 150px;
  }
  .picture circle {
    fill: var(--bad);
  }
  .measures {
    max-width: 520px;
  }
  .wrong {
    padding: 10px 12px;
    border-radius: 6px;
    background: var(--error);
  }
  .confirm {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 14px 16px;
    border-radius: 6px;
    background: var(--notice);
  }
  .feed {
    margin-top: 10px;
    padding-top: 20px;
    border-top: 1px solid var(--line);
  }
  progress {
    width: 100%;
    accent-color: var(--accent);
  }
  .buttons {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 10px;
  }
  .buttons button {
    min-height: 44px;
    padding: 0 18px;
    font-weight: 600;
  }
  .buttons .muted {
    flex: 1;
  }
</style>
