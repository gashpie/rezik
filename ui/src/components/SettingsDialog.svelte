<script lang="ts">
  import { addMachine, buttons, ports, refreshPorts, removeMachine, saveSettings, snapshot } from "../lib/app";
  import { t } from "../lib/i18n";
  import { BAUDS, KINDS, fromForm, invalidFields, kindName, toForm, type SettingsForm } from "../lib/settings";

  let dialog: HTMLDialogElement;
  let form = $state<SettingsForm>(toForm($snapshot.settings));
  const invalid = $derived(invalidFields(form));
  const plotter = $derived(form.kind === "hpgl-plotter");
  // Another machine is shown as soon as the server works with it: after one was added or removed.
  $effect(() => {
    const settings = $snapshot.settings;
    if ($snapshot.selected !== shown.selected || $snapshot.machines.length !== shown.count) {
      shown = { selected: $snapshot.selected, count: $snapshot.machines.length };
      form = toForm(settings);
    }
  });
  let shown = { selected: $snapshot.selected, count: $snapshot.machines.length };
  // The port of the settings stays in the list also when it is not plugged in now.
  const offered = $derived([...new Set([...(form.port === "" ? [] : [form.port]), ...$ports])]);

  /** Opens the window with the settings of now. */
  export function open() {
    form = toForm($snapshot.settings);
    void refreshPorts();
    dialog.showModal();
  }

  function save() {
    const settings = fromForm(form);
    if (settings === null) return;
    saveSettings(settings);
    dialog.close();
  }
</script>

<dialog bind:this={dialog} data-test="settings">
  <h2>{$t("Settings of the machine")}</h2>
  <p class="muted">{$t("They are kept in the configuration file. A prepared job must be prepared again after a change.")}</p>

  <label>{$t("Name")}
    <input data-test="settings-name" class:bad={invalid.includes("name")} bind:value={form.name} />
  </label>
  <p class="muted" data-test="settings-kind" data-kind={form.kind}>{$t("Kind")}: {$t(kindName(form.kind))}</p>

  <h3>{$t("Connection")}</h3>
  <label>{$t("Port offered first")}
    <select data-test="settings-port" bind:value={form.port}>
      <option value="">{$t("None")}</option>
      {#each offered as port (port)}
        <option value={port}>{port}</option>
      {/each}
    </select>
  </label>
  <label>{$t("Speed of the line (baud)")}
    <select data-test="settings-baud" bind:value={form.baud}>
      {#each [...new Set([...BAUDS, form.baud])].sort((a, b) => a - b) as baud (baud)}
        <option value={baud}>{baud}</option>
      {/each}
    </select>
  </label>

  <h3>{$t("Directions")}</h3>
  <p class="muted">{$t("If the machine cuts the drawing upside down, invert y. If it cuts it as in a mirror, invert x. If it is turned by a quarter, swap x and y.")}</p>
  <label class="check"><input type="checkbox" data-test="settings-invert-x" bind:checked={form.invert_x} /> {$t("Invert x")}</label>
  <label class="check"><input type="checkbox" data-test="settings-invert-y" bind:checked={form.invert_y} /> {$t("Invert y")}</label>
  <label class="check"><input type="checkbox" data-test="settings-swap-xy" bind:checked={form.swap_xy} /> {$t("Swap x and y")}</label>

  <h3>{$t("Size")}</h3>
  <p class="muted">{$t("Scale = the size it should be / the size that was measured. 1.01 makes the machine go 1 % further.")}</p>
  <label>{$t("Scale of x")}
    <input data-test="settings-scale-x" class:bad={invalid.includes("scale_x")} bind:value={form.scale_x} inputmode="decimal" />
  </label>
  <label>{$t("Scale of y")}
    <input data-test="settings-scale-y" class:bad={invalid.includes("scale_y")} bind:value={form.scale_y} inputmode="decimal" />
  </label>

  {#if plotter}
    <h3>{$t("Plotter")}</h3>
    <p class="muted">{$t("The plotter cannot say that it is busy, so the job is sent at this pace. It must be the speed that is set on the panel of the plotter: with a higher number here the cut is ruined.")}</p>
    <label>{$t("Speed of the head mm/s")}
      <input data-test="settings-speed" class:bad={invalid.includes("speed")} bind:value={form.speed} inputmode="decimal" />
    </label>
    <p class="muted">{$t("The tip of a drag knife is a little behind the axis of its holder, usually 0.25 to 0.5 mm. With the offset the corners come out sharp; 0 cuts without it. The overcut cuts a closed shape past its start, so that it comes out of the foil.")}</p>
    <label>{$t("Offset of the knife mm")}
      <input data-test="settings-knife-offset" class:bad={invalid.includes("knife_offset")} bind:value={form.knife_offset} inputmode="decimal" />
    </label>
    <label>{$t("Overcut mm")}
      <input data-test="settings-overcut" class:bad={invalid.includes("overcut")} bind:value={form.overcut} inputmode="decimal" />
    </label>
    <p class="muted">{$t("Lifting or lowering the tool takes time too, and the plotter stops and starts around it. Count it here, or a pause and a stop come late on a job of many short lines.")}</p>
    <label>{$t("Time to lift or lower the tool ms")}
      <input data-test="settings-tool-time" class:bad={invalid.includes("tool_time")} bind:value={form.tool_time} inputmode="decimal" />
    </label>
    <p class="muted">{$t("An axis with play stays a little behind when it turns back, and two corners of a square cut with the knife come out round. The test of the play in the calibration guide finds it.")}</p>
    <label>{$t("Play left and right mm")}
      <input data-test="settings-play-x" class:bad={invalid.includes("play_x")} bind:value={form.play_x} inputmode="decimal" />
    </label>
    <label>{$t("Play up and down mm")}
      <input data-test="settings-play-y" class:bad={invalid.includes("play_y")} bind:value={form.play_y} inputmode="decimal" />
    </label>
    <p class="muted">{$t("A long job from a roll can be done in panels: everything in the first stretch of the material, then the next. So the material is not fed far back and forth, which makes it slip. 0 does the job as a whole.")}</p>
    <label>{$t("Length of a panel mm")}
      <input data-test="settings-panel" class:bad={invalid.includes("panel")} bind:value={form.panel} inputmode="decimal" />
    </label>
    <label class="check" title={$t("Most plotters feed the material along their x axis. Tick this if the feed test runs the head across instead of feeding the material.")}>
      <input type="checkbox" data-test="settings-feed-axis-y" bind:checked={form.feed_axis_y} /> {$t("The material is fed along the y axis of the machine")}
    </label>
  {:else}
    <h3>{$t("Laser and movement")}</h3>
    <label title={$t("The value of S for the full power: the setting $30 of GRBL")}>{$t("Full power (S)")}
      <input data-test="settings-power-max" class:bad={invalid.includes("power_max")} bind:value={form.power_max} inputmode="numeric" />
    </label>
    <label>{$t("Speed of jogging mm/min")}
      <input data-test="settings-jog-feed" class:bad={invalid.includes("jog_feed")} bind:value={form.jog_feed} inputmode="decimal" />
    </label>
    <label class="check" title={$t("Only for a machine with limit switches that work: without them homing runs it into its frame")}>
      <input type="checkbox" data-test="settings-homing" bind:checked={form.homing} /> {$t("The machine has limit switches and may home")}
    </label>
  {/if}

  <h3>{$t("Machines")}</h3>
  <p class="muted">{$t("Each machine has its own settings. A machine is added or removed while none is connected.")}</p>
  <p class="machines">
    {#each KINDS as kind (kind.kind)}
      <button data-test="add-{kind.kind}" onclick={() => addMachine(kind.kind)} disabled={!$buttons.canChangeMachines}>
        {$t("Add")}: {$t(kind.name)}
      </button>
    {/each}
    <button
      data-test="remove-machine" onclick={removeMachine}
      disabled={!$buttons.canChangeMachines || $snapshot.machines.length < 2}
    >{$t("Remove this machine")}</button>
  </p>

  {#if !$buttons.canSetSettings}
    <p class="warn">{$t("The settings cannot be changed while a job runs.")}</p>
  {/if}
  <p class="buttons">
    <button data-test="settings-save" onclick={save} disabled={invalid.length > 0 || !$buttons.canSetSettings}>{$t("Save")}</button>
    <button data-test="settings-cancel" onclick={() => dialog.close()}>{$t("Cancel")}</button>
  </p>
</dialog>

<style>
  dialog {
    width: min(34rem, 90vw);
    max-height: 90vh;
    border: 1px solid #999;
    border-radius: 6px;
    padding: 1rem 1.25rem;
  }
  dialog::backdrop {
    background: rgb(0 0 0 / 35%);
  }
  h2 {
    margin: 0 0 0.25rem;
  }
  h3 {
    margin: 0.9rem 0 0.25rem;
    font-size: 1rem;
  }
  label {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 1rem;
    margin: 0.25rem 0;
  }
  label.check {
    justify-content: flex-start;
    gap: 0.4rem;
  }
  input:not([type="checkbox"]),
  select {
    width: 14rem;
    max-width: 60%;
  }
  input.bad {
    outline: 2px solid #c62828;
  }
  .muted {
    color: #666;
    margin: 0.15rem 0;
    font-size: 0.9rem;
  }
  .warn {
    color: #b45309;
  }
  .machines {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
  }
  .buttons {
    display: flex;
    justify-content: flex-end;
    gap: 0.5rem;
    margin: 1rem 0 0;
  }
</style>
