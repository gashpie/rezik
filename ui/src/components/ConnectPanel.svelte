<!-- Which computer, which machine and which port. It is shown while no machine is connected. -->
<script lang="ts">
  import { buttons, ports, refreshPorts, selectedPort, selectMachine, serverDown, snapshot } from "../lib/app";
  import { faultText } from "../lib/faults";
  import { t } from "../lib/i18n";
  import { add, choose, chosen, nameOf, removeChosen, renameChosen, servers } from "../lib/servers";
  import { kindName } from "../lib/settings";
  import { connectToServer } from "../lib/startup";
  import Field from "./Field.svelte";
  import Icon from "./Icon.svelte";

  let adding = $state(false);
  let naming = $state(false);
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
    naming = false;
    wrong = false;
    address = known;
    key = "";
  }

  function submit(event: SubmitEvent) {
    event.preventDefault();
    wrong = !add(address, key);
    if (!wrong) connect();
  }

  function connect() {
    adding = false;
    naming = false;
    void connectToServer();
  }
</script>

<section>
  <h2>{$t("Connection")}</h2>
  <Field label={$t("Computer")} title={$chosen === 0 ? $t("The computer that the machine is connected to") : $servers[$chosen].address}>
    <select data-test="server" value={$chosen} onchange={(e) => { choose(Number(e.currentTarget.value)); connect(); }}>
      {#each $servers as server, index (server.address)}
        <option value={index} title={server.address}>{index === 0 ? $t("This computer") : nameOf(server)}</option>
      {/each}
    </select>
  </Field>
  <div class="links">
    <button class="quiet" data-test="add-server" onclick={() => (adding ? (adding = false) : open())}><Icon name="plus" size={16} />{$t("Another computer")}</button>
    {#if $chosen > 0}
      <button class="quiet" data-test="rename-server" aria-expanded={naming} onclick={() => { naming = !naming; adding = false; }}>{$t("Rename")}</button>
      <button class="quiet" data-test="remove-server" onclick={() => { removeChosen(); connect(); }}>{$t("Forget it")}</button>
    {/if}
  </div>
  {#if naming && $chosen > 0}
    {@const server = $servers[$chosen]}
    <Field label={$t("Name of the computer")} title={$t("Empty: as the network calls it, or its address")}>
      <input
        data-test="server-name" maxlength="40" value={server.name ?? ""} placeholder={nameOf({ ...server, name: undefined })}
        onchange={(e) => { renameChosen(e.currentTarget.value); naming = false; }}
      />
    </Field>
  {/if}
  {#if adding}
    <form onsubmit={submit}>
      {#if refused}<p class="problem" data-test="refused">{$t("This key is wrong. Enter the right one.")}</p>{/if}
      <p class="muted">{$t("Enter the address of the computer with rezik-server and the key that this command prints there:")} <code>rezik-server key</code></p>
      <Field label={$t("Address")}><input data-test="server-address" bind:value={address} placeholder="192.168.1.20" required /></Field>
      <Field label={$t("Key")}><input data-test="server-key" bind:value={key} autocomplete="off" required /></Field>
      {#if wrong}<p class="problem">{$t("This is not an address of a computer.")}</p>{/if}
      <button data-test="save-server">{$t("Use this computer")}</button>
    </form>
  {/if}
  <Field label={$t("Machine")}>
    <select data-test="machine" value={$snapshot.selected} disabled={!$buttons.canChangeMachines} onchange={(e) => selectMachine(Number(e.currentTarget.value))}>
      {#each $snapshot.machines as machine, index (index)}
        <option value={index}>{machine.name}, {$t(kindName(machine.kind))}</option>
      {/each}
    </select>
  </Field>
  <div class="row">
    <Field label={$t("Port")}>
      <select data-test="port" bind:value={$selectedPort} disabled={!$buttons.canConnect}>
        <option value="">{$t("Choose a port")}</option>
        {#each $ports as port (port)}<option value={port}>{port}</option>{/each}
      </select>
    </Field>
    <button data-test="refresh" onclick={refreshPorts} disabled={!$buttons.canConnect}>{$t("Refresh")}</button>
  </div>
</section>

<style>
  section,
  form {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  form {
    padding: 10px 12px 12px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
  }
  .links {
    display: flex;
    justify-content: space-between;
    margin: -6px -8px;
  }
  .links button {
    padding: 0 8px;
    color: var(--accent);
    font-size: 13px;
  }
</style>
