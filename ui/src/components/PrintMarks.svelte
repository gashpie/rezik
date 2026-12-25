<!-- Cutting around a print: the sheet for the printer, and the marks of the printed one, which the user finds with the head. -->
<script lang="ts">
  import { aimAtMark, buttons, findMarksAgain, foundMarks, headPlace, markFound, printing, printMarks, savePrint, setPrinting, snapshot } from "../lib/app";
  import { locale, t } from "../lib/i18n";
  import { LEAST_MARGIN, misfit } from "../lib/print";
  import Field from "./Field.svelte";
  import JogPad from "./JogPad.svelte";

  const number = $derived($foundMarks.length + 1);
  /** The arrows would be below the edge of a small window. */
  const show = (button: HTMLElement) => button.scrollIntoView({ block: "center" });
</script>

<label class="check" title={$t("For a picture that is printed first: the plotter cuts around it, also when the sheet lies a little crooked")}>
  <input type="checkbox" data-test="printing" checked={$printing.on} onchange={(e) => setPrinting({ on: e.currentTarget.checked })} />
  {$t("Cut around a print")}
</label>
{#if $printing.on}
  <Field label={$t("Marks around the drawing, margin mm")}>
    <input
      type="number" min={LEAST_MARGIN} step="1" data-test="marks-margin" class:bad={!($printing.margin >= LEAST_MARGIN)} value={$printing.margin}
      onchange={(e) => setPrinting({ margin: e.currentTarget.valueAsNumber })}
    />
  </Field>
  <button data-test="save-print" disabled={$printMarks === null} onclick={savePrint}>{$t("Save the sheet for the printer")}</button>
  {#if $printMarks !== null && $snapshot.connection.type === "Connected"}
    <div class="find" data-test="marks" data-found={$foundMarks.length}>
      {#if $foundMarks.length === 4}
        <p>{$t("All the marks are found. They fit within")} <strong>{misfit($foundMarks).toLocaleString($locale, { maximumFractionDigits: 2 })} mm</strong>.</p>
        <button data-test="marks-again" disabled={!$buttons.canAim} onclick={findMarksAgain}>{$t("Find the marks again")}</button>
      {:else}
        <h3>{$t("Mark")} {number} / 4</h3>
        {#if $headPlace === null}
          {#if number === 1}
            <p>{$t("Set the origin on the panel over the mark with the circle, or a few mm before it.")}</p>
          {/if}
          <button data-test="aim" disabled={!$buttons.canAim} onclick={aimAtMark}>{$t("Go to the mark")}</button>
        {:else}
          <p>{$t(number === 1 ? "Move the tip exactly over the middle of the mark with the circle." : "Move the tip exactly over the middle of the mark.")}</p>
          <JogPad aim />
          <button class="primary" data-test="mark-found" use:show disabled={!$buttons.canAim} onclick={markFound}>{$t("The tip is over the mark")}</button>
        {/if}
      {/if}
    </div>
  {/if}
{/if}

<style>
  .find {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 10px 12px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--field);
  }
  p {
    margin: 0;
  }
  h3 {
    font-size: 14px;
  }
</style>
