<script lang="ts">
  import { alignSelection, distributeSelection, grid, mirror, selection, tool, type Alignment, type Tool } from "../lib/app";
  import { t } from "../lib/i18n";

  const tools: [Tool, string][] = [
    ["select", "Select"],
    ["rectangle", "Rectangle"],
    ["ellipse", "Ellipse"],
    ["line", "Line"],
  ];
  const alignments: [Alignment, string][] = [
    ["left", "Align left"],
    ["centerx", "Align centres horizontally"],
    ["right", "Align right"],
    ["top", "Align top"],
    ["centery", "Align centres vertically"],
    ["bottom", "Align bottom"],
  ];
  const nothing = $derived($selection.length === 0);
  const few = $derived($selection.length < 3);
</script>

<div class="toolbar">
  {#each tools as [name, label] (name)}
    <button data-test="tool-{name}" class:active={$tool === name} onclick={() => tool.set(name)}>{$t(label)}</button>
  {/each}
  <span class="gap"></span>
  <button data-test="mirror-h" disabled={nothing} onclick={() => mirror("horizontal")}>{$t("Mirror left to right")}</button>
  <button data-test="mirror-v" disabled={nothing} onclick={() => mirror("vertical")}>{$t("Mirror top to bottom")}</button>
  <span class="gap"></span>
  {#each alignments as [how, label] (how)}
    <button data-test="align-{how}" disabled={$selection.length < 2} onclick={() => alignSelection(how)}>{$t(label)}</button>
  {/each}
  <button data-test="distribute-h" disabled={few} onclick={() => distributeSelection("horizontal")}>{$t("Spread out horizontally")}</button>
  <button data-test="distribute-v" disabled={few} onclick={() => distributeSelection("vertical")}>{$t("Spread out vertically")}</button>
  <span class="gap"></span>
  <label><input type="checkbox" data-test="grid-show" bind:checked={$grid.show} /> {$t("Grid")}</label>
  <label><input type="checkbox" data-test="grid-snap" bind:checked={$grid.snap} /> {$t("Snap")}</label>
  <label>
    <input type="number" class="step" min="0.1" step="1" data-test="grid-size" bind:value={$grid.size} /> mm
  </label>
</div>

<style>
  .toolbar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.25rem;
    margin: 0.4rem 0;
    font-size: 0.85rem;
  }
  .active {
    background: var(--accent);
    color: var(--on-accent);
  }
  .gap {
    width: 0.6rem;
  }
  .step {
    width: 3.5rem;
  }
</style>
