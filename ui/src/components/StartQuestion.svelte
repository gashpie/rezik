<!-- The question before a pattern of a guide is made: what can go wrong, and a Start that counts only after a while. -->
<script lang="ts">
  import { confirmReady, snapshot } from "../lib/app";
  import { t } from "../lib/i18n";
  import { DANGERS } from "../lib/next";
  import Elsewhere from "./Elsewhere.svelte";

  const { test, disabled, onstart, oncancel }: { test: string; disabled: boolean; onstart: () => void; oncancel: () => void } = $props();
  const mill = $derived($snapshot.settings.kind === "grbl-mill");
</script>

<div class="confirm" role="alertdialog" aria-labelledby="pattern-question">
  <h2 id="pattern-question">{$t(mill ? "Start milling?" : "Start cutting?")}</h2>
  <p>{$t(DANGERS[$snapshot.settings.kind])}</p>
  <Elsewhere />
  <div class="buttons">
    <!-- svelte-ignore a11y_autofocus -->
    <button autofocus onclick={oncancel}>{$t("Cancel")}</button>
    <button data-test={test} class="go" onclick={onstart} disabled={!$confirmReady || disabled}>{$t(mill ? "Start milling" : "Start cutting")}</button>
  </div>
</div>

<style>
  .confirm {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 14px 16px;
    border-radius: 6px;
    background: var(--notice);
  }
  p {
    max-width: 70ch;
    margin: 0;
  }
  .buttons {
    display: flex;
    justify-content: flex-end;
    gap: 10px;
  }
  .buttons button {
    min-height: 44px;
    padding: 0 18px;
    font-weight: 600;
  }
</style>
