<!-- The material that a layer is set for, above the values of the layer, and below them how to keep these as a material. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import { saveMaterial, serverUp, snapshot, applyMaterial } from "../lib/app";
  import type { LayerView } from "../lib/document";
  import { t } from "../lib/i18n";
  import { materialOf, valuesOf } from "../lib/materials";
  import Field from "./Field.svelte";

  const { layer, children }: { layer: LayerView; children: Snippet } = $props();
  let saving = $state(false);
  let name = $state("");
  let note = $state("");

  const materials = $derived($snapshot.materials);
  const values = $derived(valuesOf(layer, $snapshot.settings.kind, $snapshot.settings.tools));
  const used = $derived(materialOf(layer, $snapshot.settings.kind, $snapshot.settings.tools, materials));
  const known = $derived(materials.find((material) => material.name === name.trim()));

  function save(event: SubmitEvent) {
    event.preventDefault();
    if (values === null) return;
    saveMaterial({ name: name.trim(), note: note.trim() || (known?.note ?? ""), values });
    saving = false;
    name = note = "";
  }
</script>

{#if materials.length > 0}
  <Field label={$t("Material")} title={$t("Copies the values of the material into this layer")}>
    <select data-test="material" value={used === -1 ? "" : String(used)} onchange={(e) => applyMaterial(layer, materials[Number(e.currentTarget.value)])}>
      <option value="" disabled>{$t("Own values")}</option>
      {#each materials as material, index (material.name)}
        <option value={String(index)} title={material.note}>{material.name}</option>
      {/each}
    </select>
  </Field>
  {#if used !== -1 && materials[used].note !== ""}<p class="muted">{materials[used].note}</p>{/if}
{/if}

{@render children()}

{#if saving}
  <form onsubmit={save}>
    <!-- svelte-ignore a11y_autofocus -->
    <input autofocus data-test="material-name" bind:value={name} placeholder={$t("Plywood 3 mm, cut")} aria-label={$t("Name")} maxlength="100" pattern=".*\S.*" required />
    <input data-test="material-note" bind:value={note} placeholder={$t("Note")} aria-label={$t("Note")} maxlength="500" />
    {#if known !== undefined}<p class="problem">{$t("There is a material of this name already.")}</p>{/if}
    <div class="row">
      <button type="button" onclick={() => (saving = false)}>{$t("Cancel")}</button>
      <button class="primary" data-test="material-keep" disabled={!$serverUp || values === null}>{known === undefined ? $t("Save") : $t("Replace")}</button>
    </div>
  </form>
{:else}
  <button data-test="material-save" disabled={!$serverUp || values === null} onclick={() => (saving = true)}>{$t("Save as a material")}</button>
{/if}

<style>
  form {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .row button {
    flex: 1;
  }
</style>
