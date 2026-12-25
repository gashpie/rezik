<!-- The material that lies on the machine and its thickness, once for the whole job: the layers have their values from it. -->
<script lang="ts">
  import { addMaterial, chooseMaterial, document, serverUp, setStock, snapshot, stock } from "../lib/app";
  import { locale, t } from "../lib/i18n";
  import { thicknessesOf } from "../lib/materials";
  import Field from "./Field.svelte";

  const { onmaterials, ontest }: { onmaterials: () => void; ontest: () => void } = $props();
  let adding = $state(false);
  let name = $state("");

  const machine = $derived($snapshot.settings.kind);
  const materials = $derived($snapshot.materials);
  const at = $derived(materials.findIndex((material) => material.name === $stock?.material));
  const value = $derived($stock?.material == null ? "none" : at === -1 ? "unknown" : String(at));
  const known = $derived($stock?.found === undefined ? [] : thicknessesOf($stock.found, machine));
  const plain = (thickness: number) => thickness.toLocaleString($locale, { useGrouping: false });
  /** The names of the layers whose values come from there. */
  const layersOf = (source: string) => ($document?.layers ?? []).filter((layer) => $stock?.sources.get(layer.id) === source).map((layer) => layer.name || $t("(no layer)"));
  const changed = $derived(layersOf("changed"));
  const own = $derived(layersOf("own"));

  function choose(field: HTMLSelectElement) {
    adding = field.value === "add";
    if (!adding) void chooseMaterial(materials[Number(field.value)]?.name ?? null);
    else field.value = value;
  }

  function setThickness(field: HTMLInputElement) {
    if (field.valueAsNumber > 0) void setStock({ thickness: field.valueAsNumber });
    else field.value = String($stock?.thickness);
  }

  function add(event: SubmitEvent) {
    event.preventDefault();
    const wanted = name.trim();
    // One of this name is chosen and not made anew.
    if (materials.some((material) => material.name === wanted)) void chooseMaterial(wanted);
    else void addMaterial(wanted);
    adding = false;
    name = "";
  }
</script>

<section>
  <div class="row wide">
    <Field label={$t("Material")}>
      <select data-test="material" {value} onchange={(e) => choose(e.currentTarget)}>
        <option value="none">{$t("Not chosen")}</option>
        {#if value === "unknown"}<option value="unknown">{$stock?.material} ({$t("not in the settings")})</option>{/if}
        {#each materials as material, index (material.name)}<option value={String(index)}>{material.name}</option>{/each}
        <option value="add" disabled={!$serverUp}>{$t("Add a material…")}</option>
      </select>
    </Field>
    {#if machine !== "hpgl-plotter"}
      <Field label={$t("Thickness mm")}>
        <input type="number" min="0.1" step="0.5" data-test="thickness" list="thicknesses" value={$stock?.thickness} onchange={(e) => setThickness(e.currentTarget)} />
      </Field>
      <datalist id="thicknesses">{#each known as thickness (thickness)}<option value={thickness}></option>{/each}</datalist>
    {/if}
  </div>
  {#if adding}
    <form class="row" onsubmit={add}>
      <Field label={$t("Name of the new material")}>
        <!-- svelte-ignore a11y_autofocus -->
        <input autofocus data-test="material-name" bind:value={name} placeholder={$t("Plywood")} maxlength="100" pattern=".*\S.*" required />
      </Field>
      <button class="primary" data-test="material-add">{$t("Add")}</button>
    </form>
  {/if}
  {#if $stock?.found?.note}<p class="muted" data-test="material-note">{$stock.found.note}</p>{/if}
  {#if known.length > 0}<p class="muted">{$t("Saved thicknesses")}: {known.map(plain).join(", ")} mm</p>{/if}
  {#if value === "unknown"}<p class="muted">{$t("This machine does not have the material. The layers keep the values of the project.")}</p>{/if}
  {#if own.length > 0}<p class="muted" data-test="material-own">{$t("Own values stay")}: {own.join(", ")}</p>{/if}
  {#if changed.length > 0}
    <div class="changed" data-test="material-changed">
      <p>{$t("The material has other values than these layers of the project")}: {changed.join(", ")}</p>
      <button data-test="material-take" onclick={() => setStock()}>{$t("Take the values of the material")}</button>
    </div>
  {/if}
  <div class="links">
    <button class="link" data-test="materials-edit" onclick={onmaterials}>{$t("Edit the materials")}</button>
    {#if machine === "grbl-laser"}<button class="link" data-test="material-test-open" onclick={ontest}>{$t("Test a material")}</button>{/if}
  </div>
</section>

<style>
  section {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .wide > :global(:first-child) {
    flex: 1.8;
  }
  .changed {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 10px 12px;
    border-radius: var(--radius);
    background: var(--notice);
  }
  p {
    margin: 0;
    overflow-wrap: anywhere;
  }
  .links {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 16px;
  }
  .link {
    min-height: 0;
    padding: 0;
    border: 0;
    background: none;
    color: var(--accent);
  }
  .link:hover {
    text-decoration: underline;
  }
</style>
