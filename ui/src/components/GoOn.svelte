<!-- A job that was broken off: the place that it goes on from, which can be chosen here or on the drawing, and going on. -->
<script lang="ts">
  import { askGoOn, buttons, choosePlace, forgetBroken, snapshot, tool } from "../lib/app";
  import { locale, t } from "../lib/i18n";
  import type { BrokenJob } from "../lib/protocol";

  const { broken }: { broken: BrokenJob } = $props();
  const kind = $derived($snapshot.settings.kind);
  const cutter = $derived($snapshot.settings.tools.find(({ number }) => number === broken.tool));
  const percent = (at: number) => Math.floor((100 * at) / broken.length);
  const mm = (value: number) => Math.round(value).toLocaleString($locale);
  /** The user says that the origin is where it was. It is asked for every job that was broken off anew. */
  let holds = $state(false);
</script>

<section class="note" data-test="broken" data-at={broken.at} data-length={broken.length} data-chosen={broken.chosen}>
  <h2>{$t("Go on with the broken-off job")}</h2>
  {#if broken.chosen}
    <p>{$t("From")} <strong>{percent(broken.at)} %</strong>, {mm(broken.at)} / {mm(broken.length)} mm. {$t("The cross on the drawing shows the place.")}</p>
  {:else}
    <p data-test="place-needed">{$t("The plotter does not say where it is. Look where the cut ends and choose the place.")}</p>
  {/if}
  <input
    type="range" min="0" max={broken.length} step="any" value={broken.at} data-test="place" aria-label={$t("The place to go on from")}
    onchange={(event) => choosePlace(event.currentTarget.valueAsNumber)}
  />
  <div class="row">
    <button data-test="place-on-drawing" aria-pressed={$tool === "place"} class:primary={$tool === "place"} onclick={() => tool.set($tool === "place" ? "select" : "place")}>{$t("Choose on the drawing")}</button>
    {#if kind !== "hpgl-plotter"}<button data-test="place-ended" onclick={() => choosePlace(null)}>{$t("Where it ended")}</button>{/if}
  </div>
  {#if broken.tool !== null}
    <p data-test="broken-tool">{$t("It needs the tool")} <strong>{broken.tool}{cutter === undefined ? "" : `, ${cutter.name}`}</strong>.{#if !broken.same_tool} {$t("Put it in and set its zero of Z.")}{/if}</p>
  {/if}
  <label class="check">
    <input type="checkbox" data-test="origin-holds" bind:checked={holds} />
    {$t(kind === "grbl-mill" ? "The material, the origin and the zero of Z are where they were" : "The material and the origin are where they were")}
  </label>
  <div class="row">
    <button data-test="forget-broken" onclick={forgetBroken}>{$t("Forget it")}</button>
    <button data-test="go-on" class="go" onclick={askGoOn} disabled={!holds || !$buttons.canGoOn}>{$t("Go on")}</button>
  </div>
</section>

<style>
  .note {
    background: var(--notice);
  }
  p {
    margin: 0;
  }
  input[type="range"] {
    width: 100%;
    margin: 0;
    accent-color: var(--accent);
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .row button {
    flex: 1;
  }
  .check {
    display: flex;
    align-items: flex-start;
    gap: 8px;
  }
</style>
