<!-- The settings of the machine that is worked with, and of the application. -->
<script lang="ts">
  import { about, addMachine, buttons, ports, refreshPorts, removeMachine, saveMaterials, saveSettings, selectMachine, snapshot, stock } from "../lib/app";
  import { chooseLocale, locale, t, type Locale } from "../lib/i18n";
  import {
    BAUDS, KINDS, fromForm, invalidFields, invalidToolFields, kindName, newTool, number, toForm, type SettingsForm, type ToolField,
  } from "../lib/settings";
  import { fromMaterialForm, invalidMaterial, toMaterialForm } from "../lib/materials";
  import type { Tool } from "../lib/protocol";
  import { chooseLook, look, type Look } from "../lib/theme";
  import Field from "./Field.svelte";
  import Group from "./Group.svelte";
  import Icon from "./Icon.svelte";
  import MaterialEditor from "./MaterialEditor.svelte";
  import Menu from "./Menu.svelte";
  import View from "./View.svelte";

  type Page = "machine" | "materials" | "application";
  let { page = "machine", onclose, oncalibrate }: { page?: Page; onclose: () => void; oncalibrate: () => void } = $props();

  let form = $state<SettingsForm>(toForm($snapshot.settings));
  const materialForms = () => $snapshot.materials.map((material) => toMaterialForm(material, $snapshot.settings.kind));
  let materials = $state(materialForms());
  // As they were opened: what another computer changes meanwhile is no change of this one.
  let opened = $state.raw({ form: JSON.stringify(toForm($snapshot.settings)), materials: JSON.stringify(materialForms()) });
  /** The material that is shown: at first the one that is chosen for the job. */
  let material = $state(Math.max(0, $snapshot.materials.findIndex((each) => each.name === $stock?.material)));
  // The tools as they are typed above, also before they are saved.
  const tools = $derived(form.tools.map((tool) => ({
    ...tool, number: number(tool.number), feed: number(tool.feed), plunge: number(tool.plunge), rpm: number(tool.rpm), pass_depth: number(tool.pass_depth),
  }) as unknown as Tool));
  const badMaterials = $derived(materials.some((each) => invalidMaterial(each, materials, form.kind).length > 0));
  const invalid = $derived(invalidFields(form));
  // What was not changed is not sent, because other settings drop the job that is ready, and does not stand in the way of the materials.
  const changed = $derived(JSON.stringify(form) !== opened.form);
  const blocked = $derived((changed && invalid.length > 0) || badMaterials);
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
      materials = materialForms();
      material = 0;
      opened = { form: JSON.stringify(form), materials: JSON.stringify(materials) };
    }
  });
  let shown = { selected: $snapshot.selected, count: $snapshot.machines.length };
  // The port of the settings stays in the list also when it is not plugged in now.
  const offered = $derived([...new Set([...(form.port === "" ? [] : [form.port]), ...$ports])]);

  void refreshPorts();

  function save() {
    if (blocked) return;
    const settings = changed ? fromForm(form) : null;
    if (settings !== null) saveSettings(settings);
    if (JSON.stringify(materials) !== opened.materials) {
      const chosen = $stock?.material;
      const renamed = materials.find((each) => each.was !== null && each.was === chosen)?.name.trim();
      void saveMaterials(materials.map((each) => fromMaterialForm($state.snapshot(each), form.kind)), renamed);
    }
    onclose();
  }

  const LANGUAGES: [Locale, string][] = [["en", "English"], ["sk", "Slovenčina"]];
  const changeable = $derived($buttons.canChangeMachines);
</script>

{#snippet text(name: string, label: string, title?: string)}
  <Field label={$t(label)} {title}>
    <input
      data-test="settings-{name.replaceAll("_", "-")}" class:bad={(invalid as string[]).includes(name)} inputmode="decimal"
      value={form[name as keyof SettingsForm]} oninput={(e) => ((form as unknown as Record<string, string>)[name] = e.currentTarget.value)}
    />
  </Field>
{/snippet}

<View title={$t("Settings")} back={$t("Back to the canvas")} onback={onclose} test="settings">
  {#snippet nav()}
    <h3>{$t("Machines")}</h3>
    {#each $snapshot.machines as machine, index (index)}
      <button
        class="quiet item" class:on={page === "machine" && index === $snapshot.selected} aria-current={page === "machine" && index === $snapshot.selected}
        disabled={index !== $snapshot.selected && !changeable} onclick={() => { page = "machine"; selectMachine(index); }}
      ><strong>{machine.name}</strong><small>{$t(kindName(machine.kind))}</small></button>
    {/each}
    <div class="add">
      <Menu>
        {#snippet label()}<Icon name="plus" size={18} />{$t("Add a machine")}{/snippet}
        {#each KINDS as kind (kind.kind)}
          <button class="quiet" data-test="add-{kind.kind}" onclick={() => { page = "machine"; addMachine(kind.kind); }} disabled={!changeable}>{$t(kind.name)}</button>
        {/each}
      </Menu>
    </div>
    {#if !changeable}<p class="muted">{$t("Disconnect the machine to choose, add or remove another one.")}</p>{/if}
    <h3>{$t("Materials")}</h3>
    <button class="quiet item" class:on={page === "materials"} aria-current={page === "materials"} data-test="settings-materials" onclick={() => (page = "materials")}>
      <strong>{form.name}</strong><small>{$t("Materials")}: {materials.length}</small>
    </button>
    <h3>{$t("Application")}</h3>
    <button class="quiet item" class:on={page === "application"} aria-current={page === "application"} data-test="settings-application" onclick={() => (page = "application")}>
      <strong>{$t("Language, look and About")}</strong><small>{LANGUAGES.find(([code]) => code === $locale)?.[1]}</small>
    </button>
  {/snippet}

  {#if page === "application"}
    <Group title={$t("Language")}>
      <Field label={$t("Language")}>
        <select data-test="language" value={$locale} onchange={(e) => chooseLocale(e.currentTarget.value as Locale)}>
          {#each LANGUAGES as [code, name] (code)}<option value={code}>{name}</option>{/each}
        </select>
      </Field>
    </Group>
    <Group title={$t("Look")}>
      <Field label={$t("Look")}>
        <select data-test="look" value={$look} onchange={(e) => chooseLook(e.currentTarget.value as Look)}>
          <option value="system">{$t("As the system")}</option>
          <option value="light">{$t("Light")}</option>
          <option value="dark">{$t("Dark")}</option>
        </select>
      </Field>
    </Group>
    {#await about() then info}
      <Group title="Rezik {info?.version ?? ''}" hint={$t("Prepares jobs for a cutting plotter, a diode laser and a CNC mill, and sends them to the machine.")}>
        <p data-test="about-licence">{$t("Licence")}: {info?.licence ?? ""}. {$t("The program comes with no warranty.")}</p>
        <p>{$t("The licences of the libraries it is built of are in the file THIRD-PARTY-LICENSES of the package.")}</p>
      </Group>
    {/await}
  {:else}
   {#if page === "materials"}
    <MaterialEditor bind:materials bind:at={material} machine={form.kind} {tools} />
   {:else}
    <Group title={$t("Connection")} hint={$t("The port that is offered first.")}>
      <span hidden data-test="settings-kind" data-kind={form.kind}></span>
      <Field label={$t("Name")}><input data-test="settings-name" class:bad={invalid.includes("name")} bind:value={form.name} /></Field>
      <Field label={$t("Port")}>
        <select data-test="settings-port" bind:value={form.port}>
          <option value="">{$t("None")}</option>
          {#each offered as port (port)}<option value={port}>{port}</option>{/each}
        </select>
      </Field>
      <Field label={$t("Speed of the line (baud)")}>
        <select data-test="settings-baud" bind:value={form.baud}>
          {#each [...new Set([...BAUDS, form.baud])].sort((a, b) => a - b) as baud (baud)}<option value={baud}>{baud}</option>{/each}
        </select>
      </Field>
      <label class="check wide" title={$t("To the port above, once it is plugged in. A machine that may home is not unlocked, nor is one on another computer.")}>
        <input type="checkbox" data-test="settings-auto-connect" bind:checked={form.auto_connect} /> {$t(plotter ? "Connect on its own" : "Connect and unlock on its own")}
      </label>
    </Group>

    {#if form.kind === "grbl-mill"}
      <Group title={$t("Tools")} hint={$t("A layer chooses a tool by its number. The angle of a V bit is the whole angle of its point.")}>
        <table data-test="settings-tools">
          <thead>
            <tr>
              <th class="short">{$t("No.")}</th><th class="long">{$t("Name")}</th><th class="middle">{$t("Shape")}</th>
              {#each TOOL_COLUMNS as column (column.field)}<th>{$t(column.name)}</th>{/each}
              <th class="short"></th>
            </tr>
          </thead>
          <tbody>
            {#each form.tools as tool, index (index)}
              <tr data-test="tool-{index}">
                <td><input data-test="tool-number" aria-label={$t("No.")} class:bad={badTools[index]?.includes("number")} bind:value={tool.number} inputmode="numeric" /></td>
                <td><input data-test="tool-name" aria-label={$t("Name")} bind:value={tool.name} /></td>
                <td>
                  <select data-test="tool-shape" aria-label={$t("Shape")} bind:value={tool.shape}>
                    <option value="flat">{$t("Flat")}</option>
                    <option value="ball">{$t("Ball")}</option>
                    <option value="v">{$t("V")}</option>
                  </select>
                </td>
                {#each TOOL_COLUMNS as column (column.field)}
                  <td>
                    <input
                      data-test="tool-{column.field}" aria-label={$t(column.name)} class:bad={badTools[index]?.includes(column.field)}
                      disabled={column.field === "angle" && tool.shape !== "v"} bind:value={tool[column.field]} inputmode="decimal"
                    />
                  </td>
                {/each}
                <td><button class="quiet icon" data-test="tool-remove" title={$t("Remove the tool")} aria-label={$t("Remove the tool")} onclick={() => form.tools.splice(index, 1)}><Icon name="delete" /></button></td>
              </tr>
            {/each}
          </tbody>
        </table>
        <p><button data-test="tool-add" onclick={() => form.tools.push(newTool(form.tools))}><Icon name="plus" size={18} />{$t("Add a tool")}</button></p>
      </Group>
    {/if}

    {#if plotter}
      <Group title={$t("Speed")} hint={$t(form.speed_control
        ? "The plotter is told this speed before every job, in whole cm/s, at least 10 mm/s."
        : "This does not change the speed of the plotter. Copy it from its panel: the plotter cannot say that it is busy, so Rezik sends the job at this pace. With a higher number here the cut is ruined.")}>
        {@render text("speed", form.speed_control ? "Speed of the head mm/s" : "Speed on the panel mm/s")}
        {@render text("tool_time", "Time to lift or lower the tool ms", $t("Lifting or lowering the tool takes time too, and the plotter stops and starts around it. Count it here, or a pause and a stop come late on a job of many short lines."))}
        <label class="check wide" title={$t("Only for a plotter that knows the command VS of HPGL. Try it with two very different speeds: if it moves the same, leave this off")}>
          <input type="checkbox" data-test="settings-speed-control" bind:checked={form.speed_control} /> {$t("The plotter takes its speed from the program")}
        </label>
      </Group>
      <Group title={$t("Knife")} hint={$t("The tip of a drag knife is 0.25 to 0.5 mm behind the axis of its holder. The overcut cuts a closed shape past its start, so that it comes out of the foil.")}>
        {@render text("knife_offset", "Offset of the knife mm")}
        {@render text("overcut", "Overcut mm")}
      </Group>
      <Group title={$t("Roll")} hint={$t("A long job is done panel by panel, so that the material is not fed far back and forth, which makes it slip. 0 does the job as a whole.")}>
        {@render text("panel", "Length of a panel mm")}
        <label class="check wide" title={$t("The feed is along the x axis of the plotter itself, or with this along its y axis. It is not the y of the drawing: Swap x and y is counted in already.")}>
          <input type="checkbox" data-test="settings-feed-axis-y" bind:checked={form.feed_axis_y} /> {$t("The feed test moves the head and not the material: turn the direction of the feed")}
        </label>
      </Group>
    {:else}
      <Group title={form.kind === "grbl-mill" ? $t("Spindle and movement") : $t("Laser and movement")} hint={$t("The value of S for the full power: the setting $30 of GRBL")}>
        {@render text("power_max", form.kind === "grbl-mill" ? "Highest speed of the spindle (S)" : "Full power (S)")}
        {@render text("jog_feed", "Speed of jogging mm/min")}
        {#if form.kind === "grbl-mill" && form.probe}{@render text("probe_plate", "Thickness of the probe plate mm", $t("Measure it: too much leaves the tool above the material, too little drives it in"))}{/if}
        <label class="check wide" title={$t("Only for a machine with limit switches that work: without them homing runs it into its frame")}>
          <input type="checkbox" data-test="settings-homing" bind:checked={form.homing} /> {$t("The machine has limit switches and may home")}
        </label>
        {#if form.kind === "grbl-mill"}
          <label class="check wide" title={$t("Only when the speed follows the program and is not set by a knob on the machine")}>
            <input type="checkbox" data-test="settings-spindle-control" bind:checked={form.spindle_control} /> {$t("The speed of the spindle can be changed during a job")}
          </label>
          <label class="check wide" title={$t("Without this all that belongs to the probe is hidden, and the zero of Z is set by hand")}>
            <input type="checkbox" data-test="settings-probe" bind:checked={form.probe} /> {$t("The mill has a probe for the zero of Z")}
          </label>
        {/if}
      </Group>
    {/if}

    <Group title={$t("Directions and scale")} hint={$t("The calibration sets them: the machine makes a pattern and you choose how it lies.")}>
      <p><button class="primary" data-test="settings-calibrate" onclick={oncalibrate}>{$t("Calibrate")}</button></p>
      <label class="check"><input type="checkbox" data-test="settings-swap-xy" bind:checked={form.swap_xy} /> {$t("Swap x and y")}</label>
      <label class="check"><input type="checkbox" data-test="settings-invert-x" bind:checked={form.invert_x} /> {$t("Invert x")}</label>
      <label class="check"><input type="checkbox" data-test="settings-invert-y" bind:checked={form.invert_y} /> {$t("Invert y")}</label>
      {@render text("scale_x", "Scale of x", $t("Scale = the size it should be / the size that was measured. 1.01 makes the machine go 1 % further."))}
      {@render text("scale_y", "Scale of y", $t("Scale = the size it should be / the size that was measured. 1.01 makes the machine go 1 % further."))}
    </Group>

   {/if}

    <div class="foot">
      {#if page === "machine"}
        <button class="remove" data-test="remove-machine" onclick={removeMachine} disabled={!changeable || $snapshot.machines.length < 2}>{$t("Remove this machine")}</button>
      {/if}
      {#if blocked}
        <p class="problem">{$t("Correct the fields with a red frame.")}</p>
      {:else}
        {#if !$buttons.canSetSettings}<p class="muted">{$t("The settings cannot be changed until the job ends.")}</p>{/if}
      {/if}
      <button data-test="settings-cancel" onclick={onclose}>{$t("Cancel")}</button>
      <button class="primary" data-test="settings-save" onclick={save} disabled={blocked || !$buttons.canSetSettings}>{$t("Save")}</button>
    </div>
  {/if}
</View>

<style>
  h3 {
    margin: 0 12px 6px;
    color: var(--muted);
    font-size: 14px;
  }
  .item {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 0;
    width: 100%;
    min-height: 50px;
    margin-bottom: 4px;
    padding: 6px 12px;
    text-align: left;
    white-space: normal;
  }
  .item strong {
    font-weight: 600;
  }
  .item small {
    color: var(--muted);
    font-size: 13px;
    font-weight: 400;
  }
  .item:is(.on, .on:hover) {
    background: var(--chosen);
  }
  .add {
    color: var(--accent);
  }
  .add + h3,
  .add ~ h3 {
    margin-top: 24px;
  }
  .add + .muted {
    padding: 4px 12px;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    table-layout: fixed;
  }
  th {
    padding: 0 8px 4px 0;
    color: var(--muted);
    font-family: var(--label);
    font-size: 13px;
    font-weight: 400;
    text-align: left;
    vertical-align: bottom;
  }
  td {
    padding: 0 6px 6px 0;
  }
  td :is(input, select) {
    width: 100%;
    padding-right: 4px;
  }
  .short {
    width: 40px;
  }
  .long {
    width: 22%;
  }
  .middle {
    width: 12%;
  }
  .foot {
    position: sticky;
    bottom: -24px;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 14px 0;
    background: var(--panel);
  }
  .foot p {
    flex: 1;
    text-align: right;
  }
  .remove:not(:disabled) {
    color: var(--bad);
  }
</style>
