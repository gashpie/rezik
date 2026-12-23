<!-- What is known about the next job: how long it takes, and for a mill what may be wrong with it and which tool is first. -->
<script lang="ts">
  import { millWarningsShown, prepared, shownMillPreview, snapshot } from "../lib/app";
  import { t } from "../lib/i18n";
  import { duration } from "../lib/status";

  const first = $derived($snapshot.settings.tools.find((tool) => tool.number === $shownMillPreview?.first_tool));
  // The server counts it from the made job and from the speeds of the machine. Before that there is only a guess for the mill.
  const seconds = $derived(($prepared ? $snapshot.time?.estimate : undefined) ?? $shownMillPreview?.seconds);
</script>

{#each $millWarningsShown as warning (warning.text)}
  <p class="problem" data-test="mill-warning">{$t(warning.text)}: {warning.layers.join(", ")}</p>
{/each}
{#if seconds !== undefined}
  <p>
    <span data-test="estimate" title={$t("Without the changes of the tool")}>{$t("The job takes about")} {duration(seconds)}.</span>
    {#if first !== undefined}<span data-test="first-tool" data-tool={first.number}>{$t("It starts with the tool")} {first.number}, {first.name}.</span>{/if}
  </p>
{/if}

<style>
  p {
    margin: 0;
  }
</style>
