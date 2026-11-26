<script lang="ts">
  import {
    askHome, buttons, cancelHome, confirmHome, confirmingHome, connectPort, disconnectPort, ports, refreshPorts,
    selectedPort, setOrigin, snapshot, unlock,
  } from "../lib/app";
  import { alarmText } from "../lib/alarms";
  import { t } from "../lib/i18n";

  const connection = $derived($snapshot.connection);
  const status = $derived($snapshot.status);

  function position(p: [number, number, number]): string {
    return p.map((value) => value.toFixed(1)).join(", ");
  }
</script>

<section>
  <h2>{$t("Machine")}</h2>
  <p>
    <select data-test="port" bind:value={$selectedPort} disabled={!$buttons.canConnect}>
      <option value="">{$t("Choose a port")}</option>
      {#each $ports as port (port)}
        <option value={port}>{port}</option>
      {/each}
    </select>
    <button data-test="refresh" onclick={refreshPorts} disabled={!$buttons.canConnect}>{$t("Refresh")}</button>
  </p>
  <p>
    <button data-test="connect" onclick={connectPort} disabled={!$buttons.canConnect || $selectedPort === ""}>
      {$t("Connect")}
    </button>
    <button data-test="disconnect" onclick={disconnectPort} disabled={!$buttons.canDisconnect}>
      {$t("Disconnect")}
    </button>
  </p>
  <p data-test="connection" data-state={connection.type}>
    {#if connection.type === "Connected"}
      {$t("Connected to")} {connection.port}{connection.version === null ? "" : ` (${connection.version})`}
    {:else if connection.type === "Lost"}
      {$t("The machine is lost")}: {connection.reason}
    {:else}
      {$t("Not connected")}
    {/if}
  </p>
  {#if status !== null}
    <p data-test="machine-state" data-state={status.state}>
      {$t("State")}: <strong>{$t(status.state)}</strong>
      {#if status.position !== null}
        <span class="position">{$t("Position")}: {position(status.position)} mm</span>
      {/if}
    </p>
  {/if}
  {#if connection.type === "Connected"}
    <p data-test="origin" data-state={$snapshot.origin_set ? "set" : "none"} class:warn={!$snapshot.origin_set}>
      {#if $snapshot.origin_set}
        {$t("The origin is set.")}
        {#if status !== null && status.work_position !== null}
          <span class="position">{$t("From the origin")}: {position(status.work_position)} mm</span>
        {/if}
      {:else}
        {$t("Move the head to the corner of the sheet and set the origin there.")}
      {/if}
      <button data-test="set-origin" onclick={setOrigin} disabled={!$buttons.canSetOrigin}>{$t("Set origin")}</button>
    </p>
  {/if}
  {#if $snapshot.alarm !== null}
    <p class="warn" data-test="alarm" data-code={$snapshot.alarm}>
      <strong>{$t("Alarm")} {$snapshot.alarm}:</strong> {$t(alarmText($snapshot.alarm))}
    </p>
  {/if}
  {#if $snapshot.homing_allowed && connection.type === "Connected"}
    <p>
      {#if $confirmingHome}
        {$t("Home the machine? It will move to its limit switches.")}
        <button data-test="confirm-home" class="danger" onclick={confirmHome} disabled={!$buttons.canHome}>{$t("Home")}</button>
        <button data-test="cancel-home" onclick={cancelHome}>{$t("Cancel")}</button>
      {:else}
        <button data-test="home" onclick={askHome} disabled={!$buttons.canHome}>{$t("Home")}</button>
      {/if}
    </p>
  {/if}
  {#if $buttons.canUnlock}
    <p class="warn">
      {$t("The machine is locked.")}
      <button data-test="unlock" onclick={unlock}>{$t("Unlock")}</button>
    </p>
  {/if}
</section>

<style>
  .position {
    margin-left: 0.5rem;
    color: #444;
  }
  .warn {
    background: #fff3cd;
    padding: 0.4rem;
  }
  .danger {
    background: #d62728;
    color: white;
  }
</style>
