<!-- What went wrong with the last thing that the user did, over the canvas. -->
<script lang="ts">
  import { forgetCopy, importDxf, leftCopy, notice, noticeDetail, restoreCopy, unitlessDxf } from "../lib/app";
  import { UNITS } from "../lib/dxf";
  import { locale, t } from "../lib/i18n";
  import Icon from "./Icon.svelte";

  let unit = $state(UNITS[0][1]);
  const mm = (size: number) => (size * unit).toLocaleString($locale, { maximumFractionDigits: 2 });
</script>

<div class="notices">
  {#if $leftCopy !== null}
    {@const { name, time } = $leftCopy}
    <div class="notice left" role="alert" data-test="left-copy">
      <p>{$t("Rezik did not end well the last time, and there is work that was not saved:")}
        {name ?? $t("New project")}{time === null ? "" : `, ${new Date(time).toLocaleString($locale, { dateStyle: "medium", timeStyle: "short" })}`}</p>
      <button class="primary" data-test="copy-restore" onclick={() => void restoreCopy()}>{$t("Open it")}</button>
      <button data-test="copy-forget" onclick={() => void forgetCopy()}>{$t("Throw away")}</button>
    </div>
  {/if}
  {#if $unitlessDxf !== null}
    {@const { dxf, size } = $unitlessDxf}
    <div class="notice left" role="alert" data-test="dxf-unit">
      <p>{$t("The drawing does not say its unit. It would be this large:")} <strong data-test="dxf-size">{mm(size[0])} × {mm(size[1])} mm</strong></p>
      <select aria-label={$t("Unit of the drawing")} data-test="dxf-units" bind:value={unit}>
        {#each UNITS as [name, value] (name)}<option {value}>{name}</option>{/each}
      </select>
      <button class="primary" data-test="dxf-import" onclick={() => void importDxf(dxf, unit)}>{$t("Import")}</button>
      <button data-test="dxf-cancel" onclick={() => unitlessDxf.set(null)}>{$t("Cancel")}</button>
    </div>
  {/if}
  {#if $notice !== null}
    <div class="notice" role="alert">
      <p data-test="notice">{$t($notice)}
        {#if $noticeDetail !== null}<small data-test="notice-detail">({$noticeDetail})</small>{/if}</p>
      <button class="quiet icon" title={$t("Close")} aria-label={$t("Close")} onclick={() => notice.set(null)}><Icon name="close" size={16} /></button>
    </div>
  {/if}
</div>

<style>
  .notices {
    position: absolute;
    top: 32px;
    right: 12px;
    left: 36px;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 8px;
    pointer-events: none;
  }
  .notice {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    max-width: 640px;
    padding: 9px 12px;
    border: 1px solid var(--edge);
    border-radius: 6px;
    background: var(--error);
    pointer-events: auto;
  }
  .left {
    align-items: center;
    background: var(--notice);
  }
  p {
    flex: 1;
    margin: 0;
    overflow-wrap: anywhere;
  }
  .icon {
    width: 24px;
    min-height: 24px;
  }
</style>
