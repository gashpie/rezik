<!-- Which computer the machine is connected to. -->
<script lang="ts">
  import { t } from "../lib/i18n";
  import { add, choose, chosen, elsewhere, removeChosen, servers } from "../lib/servers";
  import { connectToServer } from "../lib/startup";

  let adding = $state(false);
  let address = $state("");
  let key = $state("");
  let wrong = $state(false);

  function submit(event: SubmitEvent) {
    event.preventDefault();
    wrong = !add(address, key);
    if (wrong) return;
    adding = false;
    address = key = "";
    void connectToServer();
  }
</script>

<p>
  <select
    data-test="server" value={$chosen} title={$t("The computer that the machine is connected to")}
    onchange={(event) => { choose(Number(event.currentTarget.value)); void connectToServer(); }}
  >
    {#each $servers as server, index (server.address)}
      <option value={index}>{index === 0 ? $t("This computer") : server.address}</option>
    {/each}
  </select>
  <button data-test="add-server" onclick={() => (adding = !adding)}>{$t("Another computer")}…</button>
  {#if $chosen > 0}
    <button data-test="remove-server" onclick={() => { removeChosen(); void connectToServer(); }}>{$t("Forget it")}</button>
  {/if}
</p>
{#if adding}
  <form onsubmit={submit}>
    <p>{$t("Enter the address of the computer with rezik-server and the key that this command prints there:")} <code>rezik-server key</code></p>
    <label>{$t("Address")} <input data-test="server-address" bind:value={address} placeholder="192.168.1.20" required /></label>
    <label>{$t("Key")} <input data-test="server-key" bind:value={key} autocomplete="off" required /></label>
    <button data-test="save-server">{$t("Connect")}</button>
    {#if wrong}<p class="bad">{$t("This is not an address of a computer.")}</p>{/if}
  </form>
{/if}
{#if $elsewhere !== null}
  <p class="elsewhere" data-test="elsewhere">{$t("The machine is on another computer")}: <strong>{$elsewhere}</strong></p>
{/if}

<style>
  form {
    border: 1px solid #ccc;
    padding: 0.5rem;
  }
  .bad {
    color: #d62728;
  }
  .elsewhere {
    background: #fff3cd;
    padding: 0.4rem;
  }
</style>
