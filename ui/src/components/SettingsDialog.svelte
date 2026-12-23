<script lang="ts">
  import { addMachine, buttons, ports, refreshPorts, removeMachine, saveSettings, snapshot } from "../lib/app";
  import { t } from "../lib/i18n";
  import {
    BAUDS, KINDS, fromForm, invalidFields, invalidToolFields, kindName, newTool, number, toForm, type SettingsForm, type ToolField,
  } from "../lib/settings";

  import MaterialList from "./MaterialList.svelte";

  let dialog: HTMLDialogElement;
  let form = $state<SettingsForm>(toForm($snapshot.settings));
  const invalid = $derived(invalidFields(form));
  const plotter = $derived(form.kind === "hpgl-plotter");
  const badTools = $derived(form.tools.map((tool) => invalidToolFields(tool, form.tools, number(form.power_max))));
  const TOOL_COLUMNS: { field: ToolField; name: string }[] = [
    { field: "diameter", name: "Diameter mm" },
    { field: "angle", name: "Angle °" },
    { field: "feed", name: "Feed mm/min" },
    { field: "plunge", name: "Plunge mm/min" },
    { field: "rpm", name: "Spindle (S)" },
    { field: "pass_depth", name: "Pass mm" },
  ];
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
    <p class="muted">{$t("A long job from a roll can be done in panels: everything in the first stretch of the material, then the next. So the material is not fed far back and forth, which makes it slip. 0 does the job as a whole.")}</p>
    <label>{$t("Length of a panel mm")}
      <input data-test="settings-panel" class:bad={invalid.includes("panel")} bind:value={form.panel} inputmode="decimal" />
    </label>
    <label class="check" title={$t("The feed is along the x axis of the plotter itself, or with this along its y axis. It is not the y of the drawing: Swap x and y is counted in already.")}>
      <input type="checkbox" data-test="settings-feed-axis-y" bind:checked={form.feed_axis_y} /> {$t("The feed test moves the head and not the material: turn the direction of the feed")}
    </label>
  {:else}
    {#if form.kind === "grbl-mill"}
      <h3>{$t("Spindle and movement")}</h3>
    {:else}
      <h3>{$t("Laser and movement")}</h3>
    {/if}
    <label title={$t("The value of S for the full power: the setting $30 of GRBL")}>
      {form.kind === "grbl-mill" ? $t("Highest speed of the spindle (S)") : $t("Full power (S)")}
      <input data-test="settings-power-max" class:bad={invalid.includes("power_max")} bind:value={form.power_max} inputmode="numeric" />
    </label>
    <label>{$t("Speed of jogging mm/min")}
      <input data-test="settings-jog-feed" class:bad={invalid.includes("jog_feed")} bind:value={form.jog_feed} inputmode="decimal" />
    </label>
    {#if form.kind === "grbl-mill"}
      <label title={$t("Measure it: too much leaves the tool above the material, too little drives it in")}>{$t("Thickness of the probe plate mm")}
        <input data-test="settings-probe-plate" class:bad={invalid.includes("probe_plate")} bind:value={form.probe_plate} inputmode="decimal" />
      </label>
    {/if}
    {#if form.kind === "grbl-mill"}
      <h3>{$t("Tools")}</h3>
      <p class="muted">{$t("The cutters of the mill. A layer chooses one by its number. A V bit engraves; its angle is the whole angle of its point.")}</p>
      <table class="tools" data-test="settings-tools">
        <thead>
          <tr>
            <th>{$t("No.")}</th><th>{$t("Name")}</th><th>{$t("Shape")}</th>
            {#each TOOL_COLUMNS as column (column.field)}<th>{$t(column.name)}</th>{/each}
            <th></th>
          </tr>
        </thead>
        <tbody>
          {#each form.tools as tool, index (index)}
            <tr data-test="tool-{index}">
              <td><input data-test="tool-number" class:bad={badTools[index]?.includes("number")} bind:value={tool.number} inputmode="numeric" /></td>
              <td><input data-test="tool-name" bind:value={tool.name} /></td>
              <td>
                <select data-test="tool-shape" bind:value={tool.shape}>
                  <option value="flat">{$t("Flat")}</option>
                  <option value="ball">{$t("Ball")}</option>
                  <option value="v">{$t("V")}</option>
                </select>
              </td>
              {#each TOOL_COLUMNS as column (column.field)}
                <td>
                  <input
                    data-test="tool-{column.field}" class:bad={badTools[index]?.includes(column.field)}
                    disabled={column.field === "angle" && tool.shape !== "v"} bind:value={tool[column.field]} inputmode="decimal"
                  />
                </td>
              {/each}
              <td><button data-test="tool-remove" title={$t("Remove the tool")} onclick={() => form.tools.splice(index, 1)}>✕</button></td>
            </tr>
          {/each}
        </tbody>
      </table>
      <p><button data-test="tool-add" onclick={() => form.tools.push(newTool(form.tools))}>{$t("Add a tool")}</button></p>
    {/if}
    <label class="check" title={$t("Only for a machine with limit switches that work: without them homing runs it into its frame")}>
      <input type="checkbox" data-test="settings-homing" bind:checked={form.homing} /> {$t("The machine has limit switches and may home")}
    </label>
  {/if}

  <MaterialList />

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
    width: min(48rem, 92vw);
    max-height: 90vh;
    border: 1px solid var(--edge);
    border-radius: 6px;
    padding: 1rem 1.25rem;
  }
  dialog::backdrop {
    background: var(--shade);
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
    outline: 2px solid var(--stop);
  }
  .muted {
    color: var(--muted);
    margin: 0.15rem 0;
    font-size: 0.9rem;
  }
  .warn {
    color: var(--stop);
  }
  table.tools {
    border-collapse: collapse;
    font-size: 0.85rem;
  }
  table.tools th {
    font-weight: normal;
    color: var(--muted);
    text-align: left;
  }
  table.tools input,
  table.tools select {
    width: 4.2rem;
    max-width: none;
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
