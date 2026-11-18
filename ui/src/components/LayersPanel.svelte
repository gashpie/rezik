<script lang="ts">
  import { drawing, setLayer, settings } from "../lib/app";
  import { t } from "../lib/i18n";
  import { invalidFields } from "../lib/layers";
  import { layerColor } from "../lib/preview";

  function number(event: Event): number {
    return (event.currentTarget as HTMLInputElement).valueAsNumber;
  }
</script>

<section>
  <h2>{$t("Layers")}</h2>
  {#if $drawing === null}
    <p class="muted">{$t("Open an SVG file to start.")}</p>
  {:else}
    <p class="muted">{$drawing.name}</p>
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
        {#each $drawing.layers as layer, index (layer.id)}
          {@const setting = $settings[layer.id]}
          {@const bad = invalidFields(setting)}
          <tr data-test="layer-{layer.id}" class:off={!setting.enabled}>
            <td>
              <input
                type="checkbox"
                data-test="enabled"
                title={$t("Cut this layer")}
                checked={setting.enabled}
                onchange={(e) => setLayer(layer.id, { enabled: e.currentTarget.checked })}
              />
            </td>
            <td>
              <span class="swatch" style:background={layerColor(index)}></span>
              {layer.id === "" ? $t("(no layer)") : layer.id}
            </td>
            <td>
              <input
                type="number" min="0" max="100" step="1"
                data-test="power"
                class:bad={bad.includes("power_percent")}
                value={setting.power_percent}
                oninput={(e) => setLayer(layer.id, { power_percent: number(e) })}
              />
            </td>
            <td>
              <input
                type="number" min="1" step="10"
                data-test="feed"
                class:bad={bad.includes("feed")}
                value={setting.feed}
                oninput={(e) => setLayer(layer.id, { feed: number(e) })}
              />
            </td>
            <td>
              <input
                type="number" min="1" step="1"
                data-test="passes"
                class:bad={bad.includes("passes")}
                value={setting.passes}
                oninput={(e) => setLayer(layer.id, { passes: number(e) })}
              />
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
    <p class="muted">{$t("Only the layers that are switched on are cut.")}</p>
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
