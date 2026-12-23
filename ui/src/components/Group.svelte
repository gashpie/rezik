<!-- Settings that belong together: what they are at the left, their fields at the right. -->
<script lang="ts">
  import type { Snippet } from "svelte";

  const { title, hint, children }: { title: string; hint?: string; children: Snippet } = $props();
</script>

<section>
  <div>
    <h2>{title}</h2>
    {#if hint}<p class="muted">{hint}</p>{/if}
  </div>
  <div class="fields">{@render children()}</div>
</section>

<style>
  section {
    display: grid;
    grid-template-columns: minmax(150px, 220px) minmax(0, 1fr);
    gap: 14px 32px;
    padding: 20px 0;
    border-bottom: 1px solid var(--line);
  }
  @media (max-width: 1180px) {
    section {
      grid-template-columns: minmax(0, 1fr);
    }
  }
  section:first-child {
    padding-top: 0;
  }
  .muted {
    margin-top: 4px;
  }
  .fields {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    align-items: start;
    gap: 12px;
  }
  .fields > :global(:is(p, table, .wide)) {
    grid-column: 1 / -1;
    margin: 0;
  }
</style>
