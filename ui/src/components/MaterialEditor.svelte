<!-- The library of materials in the settings of the machine: the list, and the rows of values of the chosen one. Kept with Save, as the other settings. -->
<script lang="ts">
  import { t } from "../lib/i18n";
  import { byThickness, FIELDS, fieldsOf, freeName, invalidMaterial, keysOf, newRow, type MaterialForm } from "../lib/materials";
  import type { Kind, Tool } from "../lib/protocol";
  import Field from "./Field.svelte";
  import Group from "./Group.svelte";
  import Icon from "./Icon.svelte";

  let { materials = $bindable(), at = $bindable(), machine, tools }: { materials: MaterialForm[]; at: number; machine: Kind; tools: Tool[] } = $props();
  /** The removal waits for a second press. */
  let leaving = $state(false);

  const material = $derived(materials[at]);
  const bad = $derived(materials.map((each) => invalidMaterial(each, materials, machine)));
  const keys = $derived(keysOf(machine, tools));
  const HINTS: Record<Kind, string> = {
    "grbl-laser": "A cut has a row for every thickness; without one it is for all that have no row. A fill and an engraving are for all thicknesses.",
    "grbl-mill": "One row for every tool that this material is cut with.",
    "hpgl-plotter": "The force and the speed are set on the panel of the plotter: write them into the note.",
  };

  function choose(index: number) {
    at = index;
    leaving = false;
  }

  function add(made: MaterialForm) {
    materials.push(made);
    choose(materials.length - 1);
  }

  function remove() {
    if (leaving) {
      materials.splice(at, 1);
      choose(Math.max(0, at - 1));
    } else leaving = true;
  }
</script>

<Group title={$t("Materials")} hint={$t("The layers have their values from the material that is chosen above them.")}>
  <div class="wide names" data-test="materials">
    {#each materials as each, index (index)}
      <button aria-pressed={index === at} class:on={index === at} class:wrong={bad[index].length > 0} onclick={() => choose(index)}>{each.name || $t("Without a name")}</button>
    {/each}
    <button class="quiet" data-test="materials-add" onclick={() => add({ was: null, name: freeName($t("New material"), materials), note: "", thicknesses: "", rows: [] })}>
      <Icon name="plus" size={18} />{$t("Add a material")}
    </button>
  </div>
</Group>

{#if material !== undefined}
  <Group title={material.name || $t("Without a name")} hint={$t(HINTS[machine])}>
    <Field label={$t("Name")}><input data-test="materials-name" class:bad={bad[at].includes("name")} bind:value={material.name} maxlength="100" /></Field>
    <Field label={$t("Note")}><input data-test="materials-note" bind:value={material.note} maxlength="500" /></Field>
    {#if machine === "grbl-mill"}
      <Field label={$t("Thicknesses to choose from mm")}>
        <input data-test="materials-thicknesses" class:bad={bad[at].includes("thicknesses")} bind:value={material.thicknesses} placeholder="4; 6; 10" />
      </Field>
    {/if}
    {#if material.rows.length > 0}
      <table>
        <thead>
          <tr>
            <th class="long">{$t(machine === "grbl-laser" ? "What it does" : "Tool")}</th>
            {#if machine === "grbl-laser"}<th>{$t("Thickness mm")}</th>{/if}
            {#each FIELDS[machine] as [field, label] (field)}<th>{$t(label)}</th>{/each}
            <th class="short"></th>
          </tr>
        </thead>
        <tbody>
          {#each material.rows as row, index (index)}
            {@const has = fieldsOf(machine, row.key)}
            <tr data-test="row-{index}">
              <td>
                <select data-test="row-key" aria-label={$t("What it does")} class:bad={bad[at].includes(`${index}-key`)} bind:value={row.key}>
                  {#if !keys.some(([key]) => key === row.key)}<option value={row.key}>{row.key} ({$t("not in the settings")})</option>{/if}
                  {#each keys as [key, name] (key)}<option value={key}>{$t(name)}</option>{/each}
                </select>
              </td>
              {#if machine === "grbl-laser"}
                <td>
                  {#if byThickness(machine, row.key)}
                    <input data-test="row-thickness" aria-label={$t("Thickness mm")} class:bad={bad[at].includes(`${index}-thickness`)} bind:value={row.thickness} placeholder={$t("all")} inputmode="decimal" />
                  {:else}
                    <span class="muted">{$t("all")}</span>
                  {/if}
                </td>
              {/if}
              {#each FIELDS[machine] as [field, label] (field)}
                <td>
                  {#if has.includes(field)}
                    <input data-test="row-{field}" aria-label={$t(label)} class:bad={bad[at].includes(`${index}-${field}`)} bind:value={row.values[field]} inputmode="decimal" />
                  {/if}
                </td>
              {/each}
              <td><button class="quiet icon" data-test="row-remove" title={$t("Remove the row")} aria-label={$t("Remove the row")} onclick={() => material.rows.splice(index, 1)}><Icon name="delete" /></button></td>
            </tr>
          {/each}
        </tbody>
      </table>
    {:else}
      <p class="muted">{$t("It has no values yet.")}</p>
    {/if}
    {#if bad[at].some((name) => name.endsWith("-key"))}<p class="problem">{$t("Two rows are for the same.")}</p>{/if}
    {#if bad[at].includes("name")}<p class="problem">{$t("The name is empty, or another material has it.")}</p>{/if}
    <div class="wide acts">
      <button data-test="row-add" onclick={() => material.rows.push(newRow(material.rows, machine, tools))}><Icon name="plus" size={18} />{$t("Add a row")}</button>
      <button data-test="materials-copy" onclick={() => add({ ...$state.snapshot(material), was: null, name: freeName(material.name, materials) })}>{$t("Make a copy")}</button>
      <button class="remove" data-test="materials-remove" onclick={remove}>{leaving ? $t("Really remove") : $t("Remove the material")}</button>
    </div>
  </Group>
{/if}

<style>
  .names,
  .acts {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .names .on {
    border-color: var(--accent);
    background: var(--chosen);
  }
  .names .wrong {
    color: var(--bad);
  }
  .names .quiet {
    color: var(--accent);
  }
  .acts .remove {
    margin-left: auto;
    color: var(--bad);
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
  td .muted {
    padding-left: 9px;
  }
  .short {
    width: 40px;
  }
  .long {
    width: 26%;
  }
</style>
