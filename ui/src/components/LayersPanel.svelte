<script lang="ts">
  import { document, updateLayer } from "../lib/app";
  import type { Cut, LayerView } from "../lib/document";
  import { t } from "../lib/i18n";
  import { invalidFields } from "../lib/layers";

  const layers = $derived($document?.layers ?? []);

  /** A field of the cut, given when the user leaves the field, so that every edit is one step of undo. */
  function setCut(layer: LayerView, patch: Partial<Cut>) {
    void updateLayer(layer.id, { cut: { ...layer.cut, ...patch } });
  }

  function number(event: Event): number {
    return (event.currentTarget as HTMLInputElement).valueAsNumber;
  }
</script>

<section>
  <h2>{$t("Layers")}</h2>
  {#if layers.length === 0}
    <p class="muted">{$t("Import an SVG file to start.")}</p>
  {:else}
    <table>
      <thead>
        <tr>
          <th></th>
          <th>{$t("Layer")}</th>
          <th>{$t("Power %")}</th>
          <th>{$t("Speed mm/min")}</th>
          <th>{$t("Passes")}</th>
        </tr>
      </thead>
      <tbody>
        {#each layers as layer (layer.id)}
          {@const bad = invalidFields(layer.cut)}
          <tr data-test="layer-{layer.name}" class:off={!layer.cut.enabled}>
            <td>
              <input
                type="checkbox"
                data-test="enabled"
                title={$t("Cut this layer")}
                checked={layer.cut.enabled}
                onchange={(e) => setCut(layer, { enabled: e.currentTarget.checked })}
              />
            </td>
            <td>
              <span class="swatch" style:background={layer.color}></span>
              {layer.name === "" ? $t("(no layer)") : layer.name}
            </td>
            <td>
              <input
                type="number" min="0" max="100" step="1"
                data-test="power"
                class:bad={bad.includes("power_percent")}
                value={layer.cut.power_percent}
                onchange={(e) => setCut(layer, { power_percent: number(e) })}
              />
            </td>
            <td>
              <input
                type="number" min="1" step="10"
                data-test="feed"
                class:bad={bad.includes("feed")}
                value={layer.cut.feed}
                onchange={(e) => setCut(layer, { feed: number(e) })}
              />
            </td>
            <td>
              <input
                type="number" min="1" step="1"
                data-test="passes"
                class:bad={bad.includes("passes")}
                value={layer.cut.passes}
                onchange={(e) => setCut(layer, { passes: number(e) })}
              />
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
    <p class="muted">{$t("Only the layers that are switched on are cut, in this order.")}</p>
  {/if}
</section>

<style>
  table {
    border-collapse: collapse;
    width: 100%;
  }
  th {
    font-weight: 600;
    font-size: 0.8rem;
    text-align: left;
  }
  td input[type="number"] {
    width: 4.5rem;
  }
  tr.off td:not(:first-child) {
    opacity: 0.55;
  }
  .swatch {
    display: inline-block;
    width: 0.7rem;
    height: 0.7rem;
    margin-right: 0.25rem;
  }
  .bad {
    outline: 2px solid #d62728;
  }
  .muted {
    color: #666;
    font-size: 0.85rem;
  }
</style>
