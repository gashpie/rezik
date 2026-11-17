<script lang="ts">
  import Bench from "./Bench.svelte";
  import { call } from "./lib/core";
  import { locale, t } from "./lib/i18n";

  let answer = $state<string | null>(null);
  let failure = $state<string | null>(null);

  async function run() {
    failure = null;
    try {
      answer = JSON.stringify(await call("toolpath.roundtrip", { ops: 1000 }), null, 2);
    } catch (e) {
      answer = null;
      failure = String(e);
    }
  }
</script>

<main>
  <h1>Vojeto</h1>
  <p>
    {$t("Language")}:
    <button onclick={() => locale.set("en")}>EN</button>
    <button onclick={() => locale.set("sk")}>SK</button>
  </p>
  <button onclick={run}>{$t("Run core command")}</button>
  {#if answer !== null}
    <h2>{$t("Answer of the core")}</h2>
    <pre>{answer}</pre>
  {/if}
  {#if failure !== null}
    <p>{$t("Error")}: {failure}</p>
  {/if}
  <Bench />
</main>
