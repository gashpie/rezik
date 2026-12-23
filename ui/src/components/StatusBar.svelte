<!-- The bar at the bottom: the state of the machine, where its head is, and Stop, which is never anywhere else. -->
<script lang="ts">
  import { buttons, preparing, serverUp, snapshot, stop } from "../lib/app";
  import { locale, t } from "../lib/i18n";
  import { statusOf } from "../lib/status";

  const status = $derived(statusOf($snapshot, $serverUp));
  // As the user writes numbers, and never a zero with a minus.
  const format = $derived(new Intl.NumberFormat($locale, { minimumFractionDigits: 3, maximumFractionDigits: 3, useGrouping: false }));
  const plotter = $derived($snapshot.connection.type === "Connected" && !$snapshot.abilities.jog);
</script>

<footer>
  <strong class="state {status.lamp}" data-test="machine-state" data-state={$snapshot.status?.state ?? ""}>{$t(status.text)}</strong>
  {#if status.axes !== null}
    <div class="axes" data-test="position" data-from={status.fromOrigin ? "origin" : "machine"}>
      {#each status.axes as axis (axis.name)}
        <span class="axis"><small>{axis.name}</small><output data-test="axis-{axis.name.toLowerCase()}" data-value={axis.value}>{format.format(Math.round(axis.value * 1000) / 1000 || 0)}</output></span>
      {/each}
      <span class="from">{status.fromOrigin ? $t("From the origin") : $t("From power-on")}</span>
    </div>
  {:else if plotter}
    <span class="from">{$t("The panel of the plotter shows the position.")}</span>
  {/if}
  <!-- Stop also gives up a job that is only being prepared. -->
  <button
    data-test="stop" class="stop" class:quiet={!$buttons.working && $preparing === null} onclick={stop}
    disabled={!$buttons.canStop && $preparing === null}
  >{$t("Stop")}</button>
</footer>

<style>
  footer {
    display: flex;
    align-items: center;
    gap: 28px;
    padding: 8px 14px;
    background: var(--bar);
    color: var(--bar-ink);
  }
  .state {
    display: flex;
    align-items: center;
    gap: 9px;
    min-width: 150px;
    font-size: 16px;
    font-weight: 600;
  }
  .state::before {
    content: "";
    width: 11px;
    height: 11px;
    border-radius: 50%;
    background: var(--bar-muted);
  }
  .ready::before {
    background: var(--lamp-ready);
  }
  .busy::before {
    background: var(--lamp-busy);
  }
  .wait::before {
    background: var(--lamp-wait);
  }
  .bad::before {
    background: var(--lamp-bad);
  }
  .axes {
    display: flex;
    align-items: baseline;
    gap: 26px;
    min-width: 0;
  }
  .axis {
    display: flex;
    align-items: baseline;
    gap: 9px;
  }
  small,
  .from {
    color: var(--bar-muted);
    font-size: 14px;
  }
  .from {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  output {
    min-width: 96px;
    font-size: 27px;
    font-weight: 500;
    font-variant-numeric: tabular-nums;
    line-height: 1.2;
    text-align: right;
  }
  .stop {
    flex: none;
    width: 150px;
    height: 46px;
    margin-left: auto;
    font-size: 18px;
    font-weight: 600;
  }
  /* The machine stands: Stop works, but does not call for attention. */
  .stop.quiet {
    border-color: var(--lamp-bad);
    background: transparent;
    color: var(--lamp-bad);
  }
  .stop:disabled {
    border-color: var(--bar-off);
    background: var(--bar-off);
    color: var(--bar-muted);
  }
  .stop:focus-visible {
    outline-color: var(--bar-ink);
  }
</style>
