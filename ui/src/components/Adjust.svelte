<!-- The feed and the power of the job that runs, in % of what its layers say. The machine says what holds. -->
<script lang="ts">
  import { adjustFeed, adjustPower, buttons, snapshot } from "../lib/app";
  import { t } from "../lib/i18n";
</script>

{#snippet row(test: string, name: string, hint: string, percent: number, adjust: (by: number) => void)}
  <div class="row" role="group" aria-label={name} title={hint} data-test={test} data-percent={percent}>
    <span class="name">{name}</span>
    <button data-test="{test}-less" aria-label={$t("Less by 10 %")} disabled={percent <= 10} onclick={() => adjust(-10)}>−</button>
    <output class:changed={percent !== 100}>{percent} %</output>
    <button data-test="{test}-more" aria-label={$t("More by 10 %")} disabled={percent >= 200} onclick={() => adjust(10)}>+</button>
    <button class="quiet" data-test="{test}-reset" title={$t("Back to 100 %, as the layers say")} disabled={percent === 100} onclick={() => adjust(0)}>100 %</button>
  </div>
{/snippet}

{#if $buttons.canAdjustFeed}
  {@render row("feed", $t("Speed"), $t("For all cuts of this job, at once. The next job starts at 100 %."), $snapshot.feed_percent, adjustFeed)}
{/if}
{#if $buttons.canAdjustPower}
  {@render row(
    "power", $snapshot.settings.kind === "grbl-mill" ? $t("Spindle") : $t("Power"),
    $t("For all cuts of this job, at once, and never above the highest value of the machine. The next job starts at 100 %."), $snapshot.power_percent, adjustPower,
  )}
{/if}

<style>
  .row {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .name {
    flex: 1;
  }
  button {
    min-width: 36px;
    height: 34px;
    padding: 0 8px;
  }
  /* Shown only when there is something to go back from, and its place stays. */
  .quiet:disabled {
    visibility: hidden;
  }
  output {
    width: 52px;
    font-variant-numeric: tabular-nums;
    text-align: center;
  }
  .changed {
    color: var(--accent);
    font-weight: 600;
  }
</style>
