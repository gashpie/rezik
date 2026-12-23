<!-- The library of materials in the settings of the machine: names, notes and what to forget. A change is kept at once. -->
<script lang="ts">
  import { changeMaterial, removeMaterial, serverUp, snapshot } from "../lib/app";
  import { t } from "../lib/i18n";
  import type { Material } from "../lib/protocol";
  import Group from "./Group.svelte";

  /** The material whose removal waits for a second press. */
  let leaving = $state<string | null>(null);
  let refused = $state(false);

  function rename(material: Material, field: HTMLInputElement) {
    refused = !changeMaterial(material, { name: field.value.trim() });
    if (refused) field.value = material.name;
  }
</script>

<Group title={$t("Materials")} hint={$t("A change here is kept at once and does not change the layers that have used the material.")}>
  {#if $snapshot.materials.length === 0}
    <p class="muted">{$t("Nothing is kept yet. Set up a layer that works well and press Save as a material.")}</p>
  {:else}
    <ul class="wide" data-test="materials">
      {#each $snapshot.materials as material (material.name)}
        <li>
          <input
            data-test="materials-name" aria-label={$t("Name")} value={material.name} maxlength="100" disabled={!$serverUp}
            onchange={(e) => rename(material, e.currentTarget)}
          />
          <input
            class="note" data-test="materials-note" aria-label={$t("Note")} value={material.note} maxlength="500" placeholder={$t("Note")} disabled={!$serverUp}
            onchange={(e) => changeMaterial(material, { note: e.currentTarget.value.trim() })}
          />
          <button
            data-test="materials-remove" disabled={!$serverUp}
            onclick={() => { if (leaving === material.name) removeMaterial(material.name); else leaving = material.name; }}
          >{leaving === material.name ? $t("Really remove") : $t("Remove")}</button>
        </li>
      {/each}
    </ul>
    {#if refused}<p class="problem" data-test="materials-refused">{$t("The name was not changed: it is empty, or another material has it.")}</p>{/if}
  {/if}
</Group>

<style>
  ul {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 0;
    list-style: none;
  }
  li {
    display: flex;
    gap: 8px;
  }
  input {
    flex: 1;
  }
  .note {
    flex: 1.4;
  }
</style>
