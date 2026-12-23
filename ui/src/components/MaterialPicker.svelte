<!-- Fills a layer with the values of a material, and keeps those of the layer as one. -->
<script lang="ts">
  import { saveMaterial, serverUp, snapshot, applyMaterial } from "../lib/app";
  import type { LayerView } from "../lib/document";
  import { t } from "../lib/i18n";
  import { valuesOf } from "../lib/materials";

  let { layer }: { layer: LayerView } = $props();
  let saving = $state(false);
  let name = $state("");
  let note = $state("");

  const materials = $derived($snapshot.materials);
  const values = $derived(valuesOf(layer, $snapshot.settings.kind, $snapshot.settings.tools));
  const known = $derived(materials.find((material) => material.name === name.trim()));

  function save(event: SubmitEvent) {
    event.preventDefault();
    if (values === null) return;
    saveMaterial({ name: name.trim(), note: note.trim() || (known?.note ?? ""), values });
    saving = false;
    name = note = "";
  }

  function use(select: HTMLSelectElement) {
    const material = materials[Number(select.value)];
    // It is a choice of what to copy and not a state of the layer, so the list goes back to its title.
    select.value = "";
    if (material !== undefined) void applyMaterial(layer, material);
  }
</script>

<span class="picker">
  {#if materials.length > 0}
    <select data-test="material" title={$t("Copies the values of the material into this layer")} onchange={(e) => use(e.currentTarget)}>
      <option value="">{$t("Use a material")}…</option>
      {#each materials as material, index (material.name)}
        <option value={index} title={material.note}>{material.name}</option>
      {/each}
    </select>
  {/if}
  <button data-test="material-save" disabled={!$serverUp || values === null} onclick={() => (saving = !saving)}>{$t("Save as a material")}…</button>
</span>
{#if saving}
  <form onsubmit={save}>
    <input data-test="material-name" bind:value={name} placeholder={$t("Plywood 3 mm, cut")} maxlength="100" pattern=".*\S.*" required />
    <input data-test="material-note" bind:value={note} placeholder={$t("Note")} maxlength="500" />
    <button data-test="material-keep" disabled={!$serverUp || values === null}>{known === undefined ? $t("Save") : $t("Replace")}</button>
    {#if known !== undefined}<span class="warn">{$t("There is a material of this name already.")}</span>{/if}
  </form>
{/if}

<style>
  .picker {
    margin-left: 0.4rem;
  }
  form {
    margin: 0.3rem 0;
  }
  .warn {
    color: var(--stop);
  }
</style>
