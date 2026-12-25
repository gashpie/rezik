<!-- What is done before a job may start, with a tick at what is done. While a tool is changed, only its zero of Z; for the calibration and other patterns all but the outline. -->
<script lang="ts">
  import { buttons, outline, outlined, preparing, probeZ, setOrigin, setZeroZ, snapshot } from "../lib/app";
  import { t } from "../lib/i18n";
  import Icon from "./Icon.svelte";

  const { changing = false, calibrating = false, pattern = calibrating }: { changing?: boolean; calibrating?: boolean; pattern?: boolean } = $props();
  const able = $derived($snapshot.abilities);
  const kind = $derived($snapshot.settings.kind);
</script>

{#snippet tick(done: boolean)}
  <span class="tick" class:done>{#if done}<Icon name="check" size={16} /><span class="hidden">{$t("Done")}</span>{/if}</span>
{/snippet}

<ol>
  {#if able.origin && !changing}
    <li data-test="origin" data-state={$snapshot.origin_set ? "set" : "none"}>
      {@render tick($snapshot.origin_set)}
      <div><strong>{$t("Origin")}</strong><small>{calibrating ? $t("Free room in every direction") : $t("The bottom-left corner of the material")}</small></div>
      <button data-test="set-origin" onclick={setOrigin} disabled={!$buttons.canSetOrigin}>{$t("Set origin")}</button>
    </li>
  {/if}
  {#if able.z}
    <li data-test="zero-z" data-state={$snapshot.z_set ? "set" : "none"}>
      {@render tick($snapshot.z_set)}
      <div><strong>{$t("Zero of Z")}</strong><small>{$t("The top of the material, with a sheet of paper")}</small></div>
      <button
        data-test="set-zero-z" class:primary={changing && !$snapshot.z_set} onclick={setZeroZ} disabled={!$buttons.canZ}
        title={$t("The tip of the tool just touches the material: a sheet of paper under it can only just be moved")}
      >{$t("Set Z zero")}</button>
    </li>
    {#if $snapshot.settings.probe}
      <li class="probe">
        <small data-test="probe-pin" data-state={$snapshot.status?.probe ? "touch" : "open"} title={$t("Touch the plate with the clip before you probe: this must say so, or the probe will not stop the tool")}>
          {$snapshot.status?.probe ? $t("The probe touches.") : $t("The probe does not touch.")}
        </small>
        <button class="quiet" data-test="probe-z" onclick={probeZ} disabled={!$buttons.canZ} title={$t("Put the plate under the tool and the clip on the tool first")}>{$t("Probe Z")}</button>
      </li>
    {/if}
  {/if}
  {#if !changing && !pattern}
    <li>
      {@render tick($outlined)}
      <div>
        <strong>{$t("Outline")}</strong>
        <small>{$t(kind === "hpgl-plotter" ? "With the tool up, to see the place" : kind === "grbl-mill" ? "At the safe height, with the spindle off" : "With the laser off, to see the place")}</small>
      </div>
      <button data-test="outline" onclick={outline} disabled={!$buttons.canStart || $preparing !== null}>{$t("Outline")}</button>
    </li>
  {/if}
</ol>

<style>
  ol {
    display: flex;
    flex-direction: column;
    gap: 10px;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  div {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
    line-height: 1.25;
  }
  strong {
    font-weight: 600;
  }
  small {
    color: var(--muted);
    font-family: var(--label);
    font-size: 13px;
  }
  .tick {
    display: flex;
    flex: none;
    align-items: center;
    justify-content: center;
    box-sizing: border-box;
    width: 24px;
    height: 24px;
    border: 2px solid var(--muted);
    border-radius: 50%;
  }
  .done {
    border-color: var(--go);
    background: var(--go);
    color: var(--on-strong);
  }
  .probe {
    justify-content: space-between;
    margin: -8px 0 -4px 34px;
    white-space: nowrap;
  }
  .probe button {
    margin-right: -4px;
    padding: 0 12px;
    color: var(--accent);
    font-size: 13px;
  }
</style>
