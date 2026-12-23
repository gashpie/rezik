<!-- A field with its label above it and its unit inside. `label` is translated already. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import { splitUnit } from "../lib/theme";

  const { label, title, children }: { label: string; title?: string; children: Snippet } = $props();
  const { text, unit } = $derived(splitUnit(label));
</script>

<label class="field" {title}>
  <span class="text">{text}</span>
  <span class="box" class:united={unit !== ""} style:--unit="{unit.length * 0.55 + 1}em">
    {@render children()}
    {#if unit !== ""}<span class="unit">{unit}</span>{/if}
  </span>
</label>

<style>
  .field {
    display: flex;
    flex-direction: column;
    gap: 3px;
    min-width: 0;
  }
  .text {
    overflow: hidden;
    color: var(--muted);
    font-family: var(--label);
    font-size: 13px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .box {
    position: relative;
    display: flex;
  }
  .box :global(:is(input, select)) {
    width: 100%;
  }
  /* The arrows of a number would lie under the unit. */
  .united :global(input) {
    padding-right: var(--unit);
    appearance: textfield;
  }
  .united :global(input::-webkit-inner-spin-button) {
    appearance: none;
  }
  .unit {
    position: absolute;
    right: 8px;
    top: 0;
    line-height: 32px;
    color: var(--muted);
    font-size: 12px;
    pointer-events: none;
  }
</style>
