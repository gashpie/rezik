<!-- The library of materials in the settings of the machine: names, notes and what to forget. A change is kept at once. -->
<script lang="ts">
  import { changeMaterial, removeMaterial, serverUp, snapshot } from "../lib/app";
  import { t } from "../lib/i18n";
  import type { Material } from "../lib/protocol";

  /** The material whose removal waits for a second press. */
  let leaving = $state<string | null>(null);
  let refused = $state(false);

  function rename(material: Material, field: HTMLInputElement) {
    refused = !changeMaterial(material, { name: field.value.trim() });
    if (refused) field.value = material.name;
  }
</script>

<h3>{$t("Materials")}</h3>
<p class="muted">{$t("Made from a layer that works, with Save as a material. A change here is kept at once and does not change the layers that have used the material.")}</p>
{#if $snapshot.materials.length > 0}
  <table data-test="materials">
    <tbody>
      {#each $snapshot.materials as material (material.name)}
        <tr>
          <td>
            <input
              data-test="materials-name" value={material.name} maxlength="100" disabled={!$serverUp}
              onchange={(e) => rename(material, e.currentTarget)}
            />
          </td>
          <td>
            <input
              data-test="materials-note" value={material.note} maxlength="500" placeholder={$t("Note")} disabled={!$serverUp}
              onchange={(e) => changeMaterial(material, { note: e.currentTarget.value.trim() })}
            />
          </td>
          <td>
            <button
              data-test="materials-remove" disabled={!$serverUp}
              onclick={() => { if (leaving === material.name) removeMaterial(material.name); else leaving = material.name; }}
            >{leaving === material.name ? $t("Really remove") : $t("Remove")}</button>
          </td>
        </tr>
      {/each}
    </tbody>
  </table>
  {#if refused}<p class="warn" data-test="materials-refused">{$t("The name was not changed: it is empty, or another material has it.")}</p>{/if}
{/if}

<style>
  h3 {
    margin: 0.9rem 0 0.25rem;
    font-size: 1rem;
  }
  .muted {
    color: var(--muted);
    margin: 0.15rem 0;
    font-size: 0.9rem;
  }
  .warn {
    color: var(--stop);
  }
  input {
    width: 16rem;
  }
</style>
