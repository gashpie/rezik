<!-- A page over the whole window but the bar of the machine: what it is about at the left, its content at the right. -->
<script lang="ts">
  import type { Snippet } from "svelte";

  const { title, back, onback, test, step, nav, children }: {
    title: string; back: string; /** None while the page cannot be left. */ onback?: () => void; test: string; step?: string; nav: Snippet; children: Snippet;
  } = $props();
  let page: HTMLElement;
  // The keyboard goes on from the page and not from the button that opened it.
  $effect(() => page.focus());
</script>

<svelte:window onkeydown={(e) => { if (e.key === "Escape") onback?.(); }} />

<div class="view" data-test={test} data-step={step} role="dialog" aria-label={title} tabindex="-1" bind:this={page}>
  <header>
    <h1>{title}</h1>
    {#if onback}<button class="quiet" data-test="{test}-close" onclick={onback}>{back}</button>{/if}
  </header>
  <div class="body">
    <nav>{@render nav()}</nav>
    <div class="content"><div class="width">{@render children()}</div></div>
  </div>
</div>

<style>
  .view {
    position: absolute;
    z-index: 40;
    inset: 0;
    display: flex;
    flex-direction: column;
    background: var(--panel);
    outline: none;
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    box-sizing: border-box;
    height: 52px;
    padding: 0 8px 0 16px;
    border-bottom: 1px solid var(--line);
  }
  header button {
    color: var(--accent);
    font-weight: 600;
  }
  h1 {
    margin: 0;
    font-size: 19px;
    font-weight: 600;
  }
  .body {
    display: flex;
    flex: 1;
    min-height: 0;
  }
  nav {
    flex: none;
    box-sizing: border-box;
    width: 230px;
    padding: 16px 12px;
    overflow-y: auto;
    border-right: 1px solid var(--line);
  }
  .content {
    flex: 1;
    min-width: 0;
    padding: 24px 32px;
    overflow: auto;
  }
  .width {
    max-width: 1060px;
  }
</style>
