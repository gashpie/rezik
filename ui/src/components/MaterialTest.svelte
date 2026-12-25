<!-- The test of a material on a laser: a grid of squares, of which the best one is clicked, and a square to measure the kerf. -->
<script lang="ts">
  import { awaitAnswer, calibrationNeeds, keepTested, materialGrid, runMaterialTest, serverUp, snapshot, stock } from "../lib/app";
  import { locale, t } from "../lib/i18n";
  import { KINDS } from "../lib/layers";
  import { GRID_FORM, gridTest, kerfOf, valuesOfSquare, type GridForm, type GridView, type What } from "../lib/material-test";
  import { byThickness, valuesFor } from "../lib/materials";
  import { number } from "../lib/settings";
  import Field from "./Field.svelte";
  import JogPad from "./JogPad.svelte";
  import StartQuestion from "./StartQuestion.svelte";
  import Steps from "./Steps.svelte";
  import View from "./View.svelte";

  const { onclose }: { onclose: () => void } = $props();
  let test = $state<"grid" | "kerf">("grid");
  let step = $state<"prepare" | "confirm" | "cutting" | "look" | "saved">("prepare");
  let problem = $state<string | null>(null);

  let name = $state($stock?.found?.name ?? $snapshot.materials[0]?.name ?? "");
  let thickness = $state(String($stock?.thickness ?? 3));
  const material = $derived($snapshot.materials.find((each) => each.name === name));
  const known = $derived(material === undefined ? null : valuesFor(material, "grbl-laser", "cut", number(thickness)));

  let what = $state<What>("cut");
  let form = $state({ ...GRID_FORM });
  const grid = $derived(gridTest(what, form));
  /** The grid as the core makes it, or why it does not. */
  let view = $state.raw<GridView | string | null>(null);
  $effect(() => {
    const wanted = grid;
    void materialGrid(wanted).then((got) => {
      if (wanted === grid) view = got;
    });
  });
  let chosen = $state<{ power: number; feed: number } | null>(null);

  // The square is cut with what the material has for the thickness, if anything.
  let square = $state(squareForm());
  function squareForm() {
    const { power_percent = 80, feed = 400, passes = 1 } = known ?? {};
    return { side: "30", power: String(power_percent), feed: String(feed), passes: String(passes) };
  }
  const cut = $derived({ side: number(square.side), power_percent: number(square.power), feed: number(square.feed), passes: number(square.passes) });
  let measured = $state("");
  const kerf = $derived(kerfOf(cut.side, number(measured)));

  const job = $derived($snapshot.job);
  const needs = $derived.by(() => {
    void $snapshot;
    return calibrationNeeds();
  });
  const valid = $derived(
    test === "grid"
      ? typeof view === "object" && view !== null
      : cut.side >= 10 && cut.side <= 500 && cut.power_percent > 0 && cut.power_percent <= 100 && cut.feed > 0 && cut.passes >= 1 && Number.isInteger(cut.passes),
  );
  const savable = $derived(material !== undefined && (!byThickness("grbl-laser", test === "grid" ? what : "cut") || number(thickness) > 0));

  // The cut has ended: look at it, or say why it did not end well.
  $effect(() => {
    if (step !== "cutting") return;
    if (job.type === "Finished") step = "look";
    else if (job.type === "Stopped" || job.type === "Failed" || job.type === "None") {
      problem = job.type === "Failed" ? job.reason : "The cut was stopped.";
      step = "prepare";
    }
  });

  function choose(next: typeof test) {
    test = next;
    step = "prepare";
    problem = null;
    chosen = null;
    if (next === "kerf") square = squareForm();
  }

  function ask() {
    awaitAnswer();
    problem = null;
    step = "confirm";
  }

  async function start() {
    chosen = null;
    measured = "";
    problem = await runMaterialTest(test === "grid" ? grid : cut);
    // The job is loaded by now, so its end is not the end of an earlier one.
    step = problem === null ? "cutting" : "prepare";
  }

  function save() {
    const values =
      test === "grid" ? valuesOfSquare(grid, chosen!.power, chosen!.feed, known?.kerf) : { power_percent: cut.power_percent, feed: cut.feed, passes: cut.passes, kerf: kerf! };
    problem = keepTested(name, test === "grid" ? what : "cut", number(thickness), values);
    if (problem === null) step = "saved";
  }
</script>

{#snippet text(test: string, label: string, value: string, set: (value: string) => void)}
  <Field label={$t(label)}><input data-test="test-{test}" {value} oninput={(e) => set(e.currentTarget.value)} inputmode="decimal" /></Field>
{/snippet}
{#snippet of(name: keyof GridForm, label: string)}
  {@render text(name, label, form[name], (value) => (form[name] = value))}
{/snippet}
{#snippet where()}
  <div class="row">
    <Field label={$t("Material")}>
      <select data-test="test-material" bind:value={name}>
        {#each $snapshot.materials as each (each.name)}<option>{each.name}</option>{/each}
      </select>
    </Field>
    {@render text("thickness", "Thickness mm", thickness, (value) => (thickness = value))}
  </div>
  {#if material === undefined}<p class="problem">{$t("There is no material to save into yet. Add one above the layers first.")}</p>{/if}
{/snippet}

<View title={$t("Test of a material")} back={$t("Close")} onback={step === "cutting" && $serverUp && job.type === "Running" ? undefined : onclose} test="material-test" {step}>
  {#snippet nav()}
    {#each [["grid", "Power and speed"], ["kerf", "Width of the cut"]] as const as [key, label] (key)}
      <button class="quiet item" class:on={test === key} aria-current={test === key} data-test="test-{key}" disabled={step === "cutting"} onclick={() => choose(key)}>{$t(label)}</button>
    {/each}
  {/snippet}

  <div class="page">
    {#if problem !== null}<p class="wrong" role="alert" data-test="test-problem">{$t(problem)}</p>{/if}

    {#if step === "prepare" || step === "confirm"}
      {#if test === "grid"}
        <h2>{$t("Squares with other values each")}</h2>
        <p>{$t("The power grows from the left to the right and the speed from the bottom to the top, and the numbers are engraved beside them. Then you click the best square and its values go into the material.")}</p>
      {:else}
        <h2>{$t("A square to measure")}</h2>
        <p>{$t("It is cut along its lines, so it comes out smaller by the width of the beam. You type what it measures, and the kerf goes into the material.")}</p>
      {/if}
      <div class="columns">
        <div class="column">
          {@render where()}
          {#if test === "grid"}
            <Field label={$t("What it does")}>
              <select data-test="test-what" bind:value={what}>{#each KINDS as [key, label] (key)}<option value={key}>{$t(label)}</option>{/each}</select>
            </Field>
            <div class="row">{@render of("powerFrom", "Power from %")}{@render of("powerTo", "Power to %")}{@render of("powers", "Columns")}</div>
            <div class="row">{@render of("feedFrom", "Speed from mm/min")}{@render of("feedTo", "Speed to mm/min")}{@render of("feeds", "Rows")}</div>
            <div class="row">
              {@render of("width", "Room, width mm")}{@render of("height", "Room, height mm")}{@render of("passes", "Passes")}
              {#if what === "fill"}{@render of("gap", "Gap mm")}{:else if what === "engrave"}{@render of("lines", "Lines per mm")}{/if}
            </div>
            <div class="row">{@render of("markPower", "Power of the numbers %")}{@render of("markFeed", "Speed of the numbers mm/min")}</div>
            {#if typeof view === "string"}
              <p class="problem" data-test="test-refused">{$t("Such a grid cannot be made")}: {$t(view)}</p>
            {:else if view !== null}
              <p data-test="test-size">{$t("Squares of")} {view.size.toLocaleString($locale, { maximumFractionDigits: 1 })} mm, {$t("together")} {view.width.toFixed(0)} × {view.height.toFixed(0)} mm</p>
            {/if}
          {:else}
            <div class="row">
              {@render text("side", "Side of the square mm", square.side, (v) => (square.side = v))}
              {@render text("power", "Power %", square.power, (v) => (square.power = v))}
              {@render text("feed", "Speed mm/min", square.feed, (v) => (square.feed = v))}
              {@render text("passes", "Passes", square.passes, (v) => (square.passes = v))}
            </div>
          {/if}
          {#if step === "confirm"}
            <StartQuestion test="test-confirm" disabled={needs !== null || !valid} onstart={start} oncancel={() => (step = "prepare")} />
          {:else}
            <div class="buttons">
              {#if needs !== null}<p class="muted" data-test="test-needs">{$t(needs)}</p>{/if}
              <button class="primary" data-test="test-cut" onclick={ask} disabled={needs !== null || !valid}>{$t("Cut the test")}</button>
            </div>
          {/if}
        </div>
        {#if $snapshot.connection.type === "Connected"}<div class="column machine"><JogPad /><Steps pattern /></div>{/if}
      </div>
    {:else if step === "cutting"}
      <h2>{$t("Cutting the test")}</h2>
      {#if job.type === "Running"}<progress max={job.total} value={job.acked} aria-label={$t("Progress")}></progress>{/if}
      <p class="muted">{$t("Stop in the bar at the bottom ends it.")}</p>
    {:else if step === "look" && test === "grid" && typeof view === "object" && view !== null}
      <h2>{$t("Which square is the best?")}</h2>
      <p>{$t(what === "cut" ? "The best cut goes through everywhere with the least burned edges." : "They lie here as on the table, with the origin at the bottom left.")}</p>
      <div class="grid" style:grid-template-columns="max-content repeat({view.powers.length}, min(72px, 7vw))">
        {#each [...view.feeds].reverse() as feed (feed)}
          <span class="feed">{feed}</span>
          {#each view.powers as power (power)}
            {@const on = chosen?.power === power && chosen.feed === feed}
            <button class="square" class:on aria-pressed={on} data-test="square-{power}-{feed}" aria-label="{power} %, {feed} mm/min" title="{power} %, {feed} mm/min" onclick={() => (chosen = { power, feed })}></button>
          {/each}
        {/each}
        <span></span>
        {#each view.powers as power (power)}<span class="power">{power}</span>{/each}
      </div>
      <p>{#if chosen !== null}<strong>{chosen.power} %, {chosen.feed} mm/min</strong>{:else}<span class="muted">{$t("The numbers are % from the left and mm/min from the bottom.")}</span>{/if}</p>
      {@render where()}
      <div class="buttons">
        <button onclick={() => (step = "prepare")}>{$t("Back")}</button>
        <button class="primary" data-test="test-save" onclick={save} disabled={chosen === null || !savable}>{$t("Save into the material")}</button>
      </div>
    {:else if step === "look"}
      <h2>{$t("Measure the square")}</h2>
      <p>{$t("With a calliper, in the middle of its sides, in both directions. Type the average.")}</p>
      <div class="row measures">{@render text("measured", "Measured side mm", measured, (value) => (measured = value))}</div>
      {#if measured !== "" && kerf === null}
        <p class="problem">{$t("That cannot be the side of this square: it was drawn")} {cut.side} mm.</p>
      {:else if kerf !== null}
        <p data-test="test-kerf-is">{$t("The beam burned a strip as wide as")} <strong>{kerf.toLocaleString($locale, { maximumFractionDigits: 3 })} mm</strong>.</p>
      {/if}
      {@render where()}
      <div class="buttons">
        <button onclick={() => (step = "prepare")}>{$t("Back")}</button>
        <button class="primary" data-test="test-save" onclick={save} disabled={kerf === null || !savable}>{$t("Save into the material")}</button>
      </div>
    {:else}
      <h2>{$t("The values are saved")}</h2>
      <p>{$t("The drawing was not changed. If its layers are of this material, the panel above them offers the new values.")}</p>
      <div class="buttons">
        <button onclick={() => (step = "prepare")}>{$t("Another test")}</button>
        <button class="primary" data-test="test-finish" onclick={onclose}>{$t("Close")}</button>
      </div>
    {/if}
  </div>
</View>

<style>
  .page,
  .column {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .page {
    max-width: 940px;
    font-size: 15px;
  }
  h2 {
    font-size: 22px;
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
  .item {
    width: 100%;
    justify-content: flex-start;
    margin-bottom: 4px;
  }
  .item.on {
    background: var(--chosen);
  }
  .grid {
    display: grid;
    align-items: center;
    justify-content: start;
    gap: 8px;
  }
  .square {
    width: 100%;
    height: auto;
    min-height: 0;
    padding: 0;
    border-width: 2px;
    aspect-ratio: 1;
  }
  .square.on {
    border-color: var(--accent);
    background: var(--accent);
  }
  .feed {
    text-align: right;
  }
  .power {
    text-align: center;
  }
  .measures {
    max-width: 220px;
  }
  .wrong {
    padding: 10px 12px;
    border-radius: 6px;
    background: var(--error);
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
