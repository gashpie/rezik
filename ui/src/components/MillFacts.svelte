<!-- What is known about the job of the mill: what may be wrong with it, how long it takes and which tool is first. -->
<script lang="ts">
  import { millWarningsShown, shownMillPreview, snapshot } from "../lib/app";
  import { t } from "../lib/i18n";

  const first = $derived($snapshot.settings.tools.find((tool) => tool.number === $shownMillPreview?.first_tool));
</script>

{#each $millWarningsShown as warning (warning.text)}
  <p class="problem" data-test="mill-warning">{$t(warning.text)}: {warning.layers.join(", ")}</p>
{/each}
{#if $shownMillPreview !== null}
  <p>
    <span data-test="estimate" title={$t("Without the changes of the tool")}>{$t("The job takes about")} {Math.max(1, Math.round($shownMillPreview.seconds / 60))} min.</span>
    {#if first !== undefined}<span data-test="first-tool" data-tool={first.number}>{$t("It starts with the tool")} {first.number}, {first.name}.</span>{/if}
  </p>
{/if}

<style>
  p {
    margin: 0;
  }
</style>
