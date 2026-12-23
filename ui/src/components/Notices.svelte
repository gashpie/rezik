<!-- What went wrong with the last thing that the user did, over the canvas. -->
<script lang="ts">
  import { notice, noticeDetail } from "../lib/app";
  import { t } from "../lib/i18n";
  import Icon from "./Icon.svelte";
</script>

<div class="notices">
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
