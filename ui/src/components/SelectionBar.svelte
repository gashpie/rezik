<!-- The place and the size of what is selected, and what can be done with it. -->
<script lang="ts">
  import {
    alignSelection, changeText, deleteSelection, distributeSelection, document, duplicateSelection, mirror, repeatSelection, selection, selectionAngle, selectionBox, setAngle, setFrame,
    snapshot, type Alignment,
  } from "../lib/app";
  import { t } from "../lib/i18n";
  import { frameOf, type Frame } from "../lib/panel";
  import { startCorner } from "../lib/settings";
  import Field from "./Field.svelte";
  import Icon, { type IconName } from "./Icon.svelte";
  import Menu from "./Menu.svelte";

  let keepRatio = $state(true);
  const frame = $derived($selectionBox === null ? null : frameOf($selectionBox, startCorner($snapshot.settings)));
  /** To 0.01 mm, which is finer than any of the machines cuts. */
  const round = (value: number) => Math.round(value * 100) / 100;

  /** The grid of copies. */
  let copies = $state({ columns: 2, rows: 1, gap: 2 });
  const good = $derived([copies.columns, copies.rows].every((n) => Number.isInteger(n) && n > 0) && copies.columns * copies.rows > 1 && Number.isFinite(copies.gap));

  const alignments: [Alignment, string][] = [
    ["left", "Align left"],
    ["centerx", "Align centres horizontally"],
    ["right", "Align right"],
    ["top", "Align top"],
    ["centery", "Align centres vertically"],
    ["bottom", "Align bottom"],
  ];

  function set(field: keyof Frame, event: Event) {
    void setFrame({ [field]: (event.currentTarget as HTMLInputElement).valueAsNumber }, keepRatio);
  }
</script>

{#snippet action(test: string, label: string, icon: IconName, act: () => unknown)}
  <button class="quiet icon" data-test={test} title={label} aria-label={label} onclick={act}><Icon name={icon} /></button>
{/snippet}

<div class="bar" role="toolbar" aria-label={$t("Selection")}>
  {#if frame === null}
    <span class="muted">{$t("Nothing is selected.")}</span>
  {:else}
    <label title={$t("In mm, from the origin.")}>X <input type="number" step="1" data-test="frame-x" value={round(frame.x)} onchange={(e) => set("x", e)} /></label>
    <label title={$t("In mm, from the origin.")}>Y <input type="number" step="1" data-test="frame-y" value={round(frame.y)} onchange={(e) => set("y", e)} /></label>
    <label>{$t("W")} <input type="number" step="1" min="0" data-test="frame-width" value={round(frame.width)} onchange={(e) => set("width", e)} /></label>
    <label>{$t("H")} <input type="number" step="1" min="0" data-test="frame-height" value={round(frame.height)} onchange={(e) => set("height", e)} /></label>
    <label class="ratio" title={$t("Keep the ratio")}><input type="checkbox" aria-label={$t("Keep the ratio")} bind:checked={keepRatio} />1:1</label>
    <label title={$t("Angle")}>°
      <input type="number" step="15" data-test="frame-angle" aria-label={$t("Angle")} value={round($selectionAngle)} onchange={(e) => setAngle(e.currentTarget.valueAsNumber)} />
    </label>
    <span class="actions" data-test="selected-count" data-count={$selection.length}>
      {@render action("mirror-h", $t("Mirror left to right"), "mirror-h", () => mirror("horizontal"))}
      {@render action("mirror-v", $t("Mirror top to bottom"), "mirror-v", () => mirror("vertical"))}
      {#if $selection.length > 1}
        <Menu end>
          {#snippet label()}<Icon name="align-left" /><span class="hidden">{$t("Align")}</span>{/snippet}
          {#each alignments as [how, label] (how)}
            <button class="quiet" data-test="align-{how}" onclick={() => alignSelection(how)}><Icon name="align-{how}" />{$t(label)}</button>
          {/each}
          <button class="quiet" data-test="distribute-h" disabled={$selection.length < 3} onclick={() => distributeSelection("horizontal")}><Icon name="distribute-h" />{$t("Spread out horizontally")}</button>
          <button class="quiet" data-test="distribute-v" disabled={$selection.length < 3} onclick={() => distributeSelection("vertical")}><Icon name="distribute-v" />{$t("Spread out vertically")}</button>
        </Menu>
      {/if}
      {#if $selection.length === 1 && $document?.objects.get($selection[0])?.text}
        {@render action("text-change", $t("Change the text"), "text", () => changeText($selection[0]))}
      {/if}
      {@render action("duplicate", $t("Duplicate"), "copy", () => duplicateSelection())}
      <Menu end test="repeat">
        {#snippet label()}<span class="grid" title={$t("Grid of copies")}><Icon name="grid" /></span><span class="hidden">{$t("Grid of copies")}</span>{/snippet}
        <div class="copies">
          <Field label={$t("Columns")}><input type="number" min="1" step="1" data-test="repeat-columns" bind:value={copies.columns} /></Field>
          <Field label={$t("Rows")}><input type="number" min="1" step="1" data-test="repeat-rows" bind:value={copies.rows} /></Field>
          <Field label={$t("Gap between parts mm")}><input type="number" step="1" data-test="repeat-gap" bind:value={copies.gap} /></Field>
          <button class="primary" data-test="repeat-make" disabled={!good} onclick={() => repeatSelection(copies.columns, copies.rows, copies.gap)}>{$t("Make the copies")}</button>
        </div>
      </Menu>
      {@render action("delete", $t("Delete"), "delete", () => deleteSelection())}
    </span>
  {/if}
</div>

<style>
  .copies {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 6px;
  }
  .copies :global(input) {
    width: 100%;
  }
  .grid {
    display: flex;
  }
  .bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    align-content: center;
    gap: 4px 10px;
    box-sizing: border-box;
    /* Always the same, so that the canvas does not move under the pointer when something gets selected. */
    height: 45px;
    padding: 0 12px;
    border-bottom: 1px solid var(--line);
    background: var(--panel);
  }
  label {
    display: flex;
    align-items: center;
    gap: 5px;
    color: var(--muted);
    font-size: 13px;
  }
  input[type="number"] {
    /* Room for -1234.56 and the arrows, and less in the smallest windows, where it all has to fit in two rows. */
    width: min(88px, 46px + (100vw - 960px) / 4);
    height: 28px;
    padding: 0 4px 0 6px;
    color: var(--ink);
    font-size: 14px;
  }
  input[data-test="frame-angle"] {
    width: min(66px, 46px + (100vw - 960px) / 4);
  }
  .actions :global(.framed) {
    padding: 0 8px;
    border: 0;
  }
  /* Two rows in a narrow window, also while nothing is selected. */
  @media (max-width: 1460px) {
    .bar {
      height: 80px;
    }
  }
  .actions {
    display: flex;
    align-items: center;
  }
</style>
