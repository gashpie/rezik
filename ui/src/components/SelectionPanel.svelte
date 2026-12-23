<script lang="ts">
  import { deleteSelection, duplicateSelection, selection, selectionAngle, selectionBox, setAngle, setFrame, snapshot } from "../lib/app";
  import { t } from "../lib/i18n";
  import { frameOf, type Frame } from "../lib/panel";
  import { startCorner } from "../lib/settings";

  let keepRatio = $state(true);
  const frame = $derived($selectionBox === null ? null : frameOf($selectionBox, startCorner($snapshot.settings)));
  /** To 0.01 mm, which is finer than any of the machines cuts. */
  const round = (value: number) => Math.round(value * 100) / 100;

  function set(field: keyof Frame, event: Event) {
    void setFrame({ [field]: (event.currentTarget as HTMLInputElement).valueAsNumber }, keepRatio);
  }
</script>

<section>
  <h2>{$t("Selection")}</h2>
  {#if frame === null}
    <p class="muted">{$t("Nothing is selected.")}</p>
  {:else}
    <div class="fields">
      <label>X <input type="number" step="1" data-test="frame-x" value={round(frame.x)} onchange={(e) => set("x", e)} /></label>
      <label>Y <input type="number" step="1" data-test="frame-y" value={round(frame.y)} onchange={(e) => set("y", e)} /></label>
      <label>{$t("W")} <input type="number" step="1" min="0" data-test="frame-width" value={round(frame.width)} onchange={(e) => set("width", e)} /></label>
      <label>{$t("H")} <input type="number" step="1" min="0" data-test="frame-height" value={round(frame.height)} onchange={(e) => set("height", e)} /></label>
      <label>{$t("Angle")} °
        <input
          type="number" step="15" data-test="frame-angle"
          value={round($selectionAngle)}
          onchange={(e) => setAngle((e.currentTarget as HTMLInputElement).valueAsNumber)}
        />
      </label>
      <label><input type="checkbox" bind:checked={keepRatio} /> {$t("Keep the ratio")}</label>
    </div>
    <p class="muted" data-test="selected-count" data-count={$selection.length}>
      {$t("In mm, from the origin.")} {$selection.length} {$t("selected")}
    </p>
    <p>
      <button data-test="duplicate" onclick={() => duplicateSelection()}>{$t("Duplicate")}</button>
      <button data-test="delete" onclick={() => deleteSelection()}>{$t("Delete")}</button>
    </p>
  {/if}
</section>

<style>
  .fields {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0.25rem 0.75rem;
  }
  .fields input[type="number"] {
    width: 5rem;
  }
  .muted {
    color: var(--muted);
    font-size: 0.85rem;
  }
</style>
