<!-- A button that opens a list of actions. It closes after a choice, with Escape and by a click beside it. -->
<script lang="ts">
  import type { Snippet } from "svelte";

  const { label, end = false, children, test }: { label: Snippet; /** The list hangs from the right end. */ end?: boolean; children: Snippet; test?: string } = $props();
  let open = $state(false);
  let box: HTMLDetailsElement;
</script>

<svelte:window onpointerdown={(e) => { if (open && !box.contains(e.target as Node)) open = false; }} />

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<details
  bind:this={box} bind:open data-test={test}
  onkeydown={(e) => {
    if (e.key !== "Escape" || !open) return;
    e.stopPropagation();
    open = false;
    box.querySelector("summary")?.focus();
  }}
>
  <summary class:framed={end}>{@render label()}</summary>
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="list" class:end onclick={(e) => { if ((e.target as Element).closest("button")) open = false; }}>{@render children()}</div>
</details>

<style>
  details {
    position: relative;
  }
  summary {
    display: flex;
    align-items: center;
    gap: 7px;
    height: 34px;
    padding: 0 12px;
    border-radius: var(--radius);
    font-weight: 500;
    list-style: none;
    white-space: nowrap;
    cursor: pointer;
  }
  .framed {
    border: 1px solid var(--edge);
  }
  summary::-webkit-details-marker {
    display: none;
  }
  summary:hover,
  [open] > summary {
    background: var(--chosen);
  }
  .list {
    position: absolute;
    z-index: 30;
    top: 38px;
    left: 0;
    display: flex;
    flex-direction: column;
    min-width: 200px;
    padding: 6px;
    border: 1px solid var(--edge);
    border-radius: var(--radius);
    background: var(--panel);
    box-shadow: 0 6px 20px var(--shade);
  }
  .end {
    right: 0;
    left: auto;
  }
  .list :global(button) {
    justify-content: flex-start;
    white-space: nowrap;
  }
</style>
