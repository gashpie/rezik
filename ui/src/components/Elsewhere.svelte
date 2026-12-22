<!-- The warning before a machine that nobody here can see is set to work. -->
<script lang="ts">
  import { t } from "../lib/i18n";
  import { elsewhere } from "../lib/servers";
</script>

{#if $elsewhere !== null}
  <p data-test="elsewhere-warning">
    <strong>⚠ {$t("The machine is on another computer")}: {$elsewhere}.</strong>
    {$t("Someone must stand at the machine who can stop it. Without them, do not start it.")}
  </p>
{/if}
