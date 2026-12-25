<!-- The layers in the order in which they are cut, each with a line about what it does, and the settings of the chosen one. -->
<script lang="ts">
  import { activeLayer, addLayer, document, moveLayer, snapshot, stock, updateLayer } from "../lib/app";
  import type { LayerView } from "../lib/document";
  import { locale, t } from "../lib/i18n";
  import { enabledFor, summaryOf } from "../lib/layers";
  import Icon from "./Icon.svelte";
  import LayerSettings from "./LayerSettings.svelte";
  import MaterialPicker from "./MaterialPicker.svelte";

  const { onmaterials, ontest }: { onmaterials: () => void; ontest: () => void } = $props();

  const layers = $derived($document?.layers ?? []);
  const machine = $derived($snapshot.settings.kind);
  const chosen = $derived(layers.find((layer) => layer.id === $activeLayer));

  /** A layer is on for each kind of machine on its own. */
  function setEnabled(layer: LayerView, enabled: boolean) {
    if (machine === "grbl-mill") void updateLayer(layer.id, { mill: { ...layer.mill, enabled } });
    else if (machine === "hpgl-plotter") void updateLayer(layer.id, { plot: { ...layer.plot, enabled } });
    else void updateLayer(layer.id, { cut: { ...layer.cut, enabled } });
  }

  async function add() {
    const change = await addLayer(`${$t("Layer")} ${layers.length + 1}`);
    if (change !== null) activeLayer.set(change.layers.at(-1)?.id ?? null);
  }
</script>

<MaterialPicker {onmaterials} {ontest} />
<section>
  <div class="head">
    <h2>{$t("Layers")}</h2>
    <button class="quiet" data-test="add-layer" onclick={add}><Icon name="plus" size={18} />{$t("Add layer")}</button>
  </div>
  {#if layers.length === 0}
    <p class="muted">{$t("Import a drawing or draw a shape. Every layer has its own settings for the machine.")}</p>
  {/if}
  <ul>
    {#each layers as layer, index (layer.id)}
      {@const source = $stock?.sources.get(layer.id)}
      {@const missing = source === "missing" && enabledFor(layer, machine)}
      <li class:chosen={layer === chosen} data-test="layer-{layer.name}">
        <input
          type="checkbox" data-test="enabled" title={$t("Cut this layer")} aria-label="{$t('Cut this layer')}: {layer.name}"
          checked={enabledFor(layer, machine)} onchange={(e) => setEnabled(layer, e.currentTarget.checked)}
        />
        <input
          type="color" data-test="color" title={$t("Colour")} aria-label="{$t('Colour')}: {layer.name}"
          value={layer.color} onchange={(e) => updateLayer(layer.id, { color: e.currentTarget.value })}
        />
        <button class="what" data-test="choose" aria-pressed={layer === chosen} title={$t("Shows its settings; new shapes go on it")} onclick={() => activeLayer.set(layer.id)}>
          <strong>{layer.name || $t("(no layer)")}</strong>
          <small class:problem={missing}>{missing ? $t("Its values are missing") : summaryOf(layer, machine, $t, $locale)}</small>
        </button>
        {#if source === "own"}<span class="tag" title={$t("Has values of its own, not those of the material")}>{$t("own")}</span>{/if}
        {#if layer === chosen && layers.length > 1}
          <button class="quiet icon" title={$t("Cut earlier")} aria-label={$t("Cut earlier")} disabled={index === 0} onclick={() => moveLayer(layer.id, index - 1)}><Icon name="up" /></button>
          <button class="quiet icon" title={$t("Cut later")} aria-label={$t("Cut later")} disabled={index === layers.length - 1} onclick={() => moveLayer(layer.id, index + 1)}><Icon name="down" /></button>
        {/if}
      </li>
    {/each}
  </ul>
</section>
{#if chosen !== undefined}
  {#key chosen.id}<LayerSettings layer={chosen} />{/key}
{/if}

<style>
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin: -5px -8px 6px 0;
  }
  .head button {
    color: var(--accent);
  }
  ul {
    display: flex;
    flex-direction: column;
    gap: 2px;
    margin: 0 -8px;
    padding: 0;
    list-style: none;
  }
  li {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 6px 0 9px;
    border-radius: var(--radius);
  }
  li:hover,
  .chosen {
    background: var(--chosen);
  }
  .what {
    display: flex;
    flex: 1;
    flex-direction: column;
    align-items: flex-start;
    gap: 0;
    min-width: 0;
    padding: 5px 0;
    border: 0;
    background: none;
    line-height: 1.3;
    text-align: left;
    white-space: normal;
  }
  .what strong {
    overflow-wrap: anywhere;
    font-weight: 600;
  }
  small {
    overflow: hidden;
    max-width: 100%;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--muted);
    font-family: var(--label);
    font-size: 13px;
    font-weight: 400;
  }
  small.problem {
    color: var(--bad);
  }
  .tag {
    flex: none;
    padding: 1px 7px;
    border-radius: 9px;
    background: var(--notice);
    font-size: 12px;
  }
  input[type="color"] {
    flex: none;
    width: 16px;
    height: 16px;
    padding: 0;
    border: 0;
    border-radius: 3px;
    background: none;
    cursor: pointer;
  }
  input[type="color"]::-webkit-color-swatch-wrapper {
    padding: 0;
  }
  input[type="color"]::-webkit-color-swatch {
    border: 0;
    border-radius: 3px;
  }
  .quiet.icon {
    width: 26px;
    padding: 0;
    margin-left: -6px;
  }
</style>
