<!-- Which computer the machine is connected to. -->
<script lang="ts">
  import { serverDown } from "../lib/app";
  import { faultText } from "../lib/faults";
  import { t } from "../lib/i18n";
  import { add, choose, chosen, elsewhere, removeChosen, servers } from "../lib/servers";
  import { connectToServer } from "../lib/startup";

  let adding = $state(false);
  let address = $state("");
  let key = $state("");
  let wrong = $state(false);

  /** The server that is chosen has refused its key: the form asks for another one. */
  const refused = $derived($serverDown.text === faultText("WrongKey"));
  $effect(() => {
    if (refused) open($servers[$chosen].address);
  });

  function open(known = "") {
    adding = true;
    wrong = false;
    address = known;
    key = "";
  }

  function submit(event: SubmitEvent) {
    event.preventDefault();
    wrong = !add(address, key);
    if (wrong) return;
    connect();
  }

  function connect() {
    adding = false;
    void connectToServer();
  }
</script>

<p>
  <select
    data-test="server" value={$chosen} title={$t("The computer that the machine is connected to")}
    onchange={(event) => { choose(Number(event.currentTarget.value)); connect(); }}
  >
    {#each $servers as server, index (server.address)}
      <option value={index}>{index === 0 ? $t("This computer") : server.address}</option>
    {/each}
  </select>
  <button data-test="add-server" onclick={() => (adding ? (adding = false) : open())}>{$t("Another computer")}…</button>
  {#if $chosen > 0}
    <button data-test="remove-server" onclick={() => { removeChosen(); connect(); }}>{$t("Forget it")}</button>
  {/if}
</p>
{#if adding}
  <form onsubmit={submit}>
    {#if refused}<p class="bad" data-test="refused">{$t("This key is wrong. Enter the right one.")}</p>{/if}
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
    border: 1px solid var(--line);
    padding: 0.5rem;
  }
  .bad {
    color: var(--stop);
  }
  .elsewhere {
    background: var(--notice);
    padding: 0.4rem;
  }
</style>
