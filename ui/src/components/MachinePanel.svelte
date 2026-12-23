<script lang="ts">
  import {
    askHome, buttons, cancelHome, confirmHome, confirmingHome, connectPort, disconnectPort, goToOrigin, jogStep, jogZ, ports,
    probeZ, refreshPorts, selectMachine, selectedPort, setOrigin, setZeroZ, snapshot, startJog, stopJog, unlock,
  } from "../lib/app";
  import { alarmText } from "../lib/alarms";
  import { faultText } from "../lib/faults";
  import { t } from "../lib/i18n";
  import { JOG_STEPS, type Direction } from "../lib/jog";
  import { kindName } from "../lib/settings";
  import CalibrationDialog from "./CalibrationDialog.svelte";
  import ServerPicker from "./ServerPicker.svelte";
  import SettingsDialog from "./SettingsDialog.svelte";

  let settings: SettingsDialog;
  let calibration: CalibrationDialog;

  const connection = $derived($snapshot.connection);
  const status = $derived($snapshot.status);
  const able = $derived($snapshot.abilities);

  const arrows: { direction: Direction; sign: string; area: string }[] = [
    { direction: "up", sign: "▲", area: "up" },
    { direction: "left", sign: "◀", area: "left" },
    { direction: "right", sign: "▶", area: "right" },
    { direction: "down", sign: "▼", area: "down" },
  ];

  function position(p: [number, number, number]): string {
    return p.map((value) => value.toFixed(1)).join(", ");
  }
</script>

<section>
  <h2>{$t("Machine")}</h2>
  <ServerPicker />
  <p>
    <select
      data-test="machine" value={$snapshot.selected} disabled={!$buttons.canChangeMachines}
      title={$t("The machine to work with. Disconnect to choose another one.")}
      onchange={(event) => selectMachine(Number(event.currentTarget.value))}
    >
      {#each $snapshot.machines as machine, index (index)}
        <option value={index}>{machine.name} · {$t(kindName(machine.kind))}</option>
      {/each}
    </select>
  </p>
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
    <button data-test="open-settings" onclick={() => settings.open()}>{$t("Settings")}</button>
    <button data-test="open-calibration" onclick={() => calibration.open()}>{$t("Calibrate")}</button>
  </p>
  <p data-test="connection" data-state={connection.type}>
    {#if connection.type === "Connected"}
      {$t("Connected to")} {connection.port}{connection.version === null ? "" : ` (${connection.version})`}
    {:else if connection.type === "Lost"}
      {$t("The machine is lost")}: {$t(faultText(connection.fault) ?? connection.reason)}
      {#if faultText(connection.fault) !== null}
        <small class="detail" data-test="lost-detail">({connection.reason})</small>
      {/if}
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
  {#if connection.type === "Connected" && !able.origin}
    <p data-test="panel-note">{$t("Set the origin and move the head on the panel of the machine. Set there also the speed that the settings say.")}</p>
  {/if}
  {#if connection.type === "Connected" && able.origin}
    <p data-test="origin" data-state={$snapshot.origin_set ? "set" : "none"} class:warn={!$snapshot.origin_set}>
      {#if $snapshot.origin_set}
        {$t("The origin is set.")}
        {#if status !== null && status.work_position !== null}
          <span class="position">{$t("From the origin")}: {position(status.work_position)} mm</span>
        {/if}
      {:else}
        {$t("Move the head to the bottom-left corner of the material and set the origin there.")}
      {/if}
      <button data-test="set-origin" onclick={setOrigin} disabled={!$buttons.canSetOrigin}>{$t("Set origin")}</button>
      <button data-test="go-to-origin" onclick={goToOrigin} disabled={!$buttons.canGoToOrigin}>{$t("Go to origin")}</button>
    </p>
  {/if}
  {#if connection.type === "Connected" && able.jog}
    <div class="jog" data-test="jog">
      <div class="pad">
        {#each arrows as arrow (arrow.direction)}
          <button
            data-test="jog-{arrow.direction}" style:grid-area={arrow.area} title={$t("Move the head; hold to keep moving")}
            disabled={!$buttons.canJog}
            onpointerdown={() => startJog(arrow.direction)}
            onpointerup={stopJog} onpointerleave={stopJog} onpointercancel={stopJog}
          >{arrow.sign}</button>
        {/each}
      </div>
      {#if able.z}
        <div class="z">
          <button data-test="jog-z-up" title={$t("Move the tool up by a step")} disabled={!$buttons.canZ} onclick={() => jogZ(1)}>Z ▲</button>
          <button data-test="jog-z-down" title={$t("Move the tool down by a step")} disabled={!$buttons.canZ} onclick={() => jogZ(-1)}>Z ▼</button>
        </div>
      {/if}
      <label>{$t("Step")}
        <select data-test="jog-step" bind:value={$jogStep}>
          {#each JOG_STEPS as step (step)}
            <option value={step}>{step} mm</option>
          {/each}
        </select>
      </label>
    </div>
  {/if}
  {#if connection.type === "Connected" && able.z}
    <p data-test="zero-z" data-state={$snapshot.z_set ? "set" : "none"} class:warn={!$snapshot.z_set}>
      {$snapshot.z_set ? $t("The zero of Z is set.") : $t("Lower the tool onto the material and set the zero of Z, or measure it with the probe.")}
      <button
        data-test="set-zero-z" onclick={setZeroZ} disabled={!$buttons.canZ}
        title={$t("The tip of the tool just touches the material: a sheet of paper under it can only just be moved")}
      >{$t("Set Z zero")}</button>
      <button
        data-test="probe-z" onclick={probeZ} disabled={!$buttons.canZ}
        title={$t("Put the plate under the tool and the clip on the tool first")}
      >{$t("Probe Z")}</button>
      {#if status !== null}
        <span data-test="probe-pin" data-state={status.probe ? "touch" : "open"} title={$t("Touch the plate with the clip before you probe: this must say so, or the probe will not stop the tool")}>
          {status.probe ? $t("The probe touches.") : $t("The probe does not touch.")}
        </span>
      {/if}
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
<SettingsDialog bind:this={settings} />
<CalibrationDialog bind:this={calibration} />

<style>
  .position {
    margin-left: 0.5rem;
    color: var(--muted);
  }
  .warn {
    background: var(--notice);
    padding: 0.4rem;
  }
  .jog {
    display: flex;
    align-items: center;
    gap: 0.8rem;
    margin: 0.3rem 0;
  }
  .pad {
    display: grid;
    grid-template-areas: ". up ." "left . right" ". down .";
    gap: 2px;
  }
  .pad button {
    width: 2rem;
    height: 1.7rem;
    padding: 0;
    touch-action: none;
  }
  .z {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .danger {
    background: var(--stop);
    color: var(--on-accent);
  }
</style>
