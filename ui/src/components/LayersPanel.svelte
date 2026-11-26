<script lang="ts">
  import {
    activeLayer, addLayer, document, moveLayer, moveSelectionToLayer, removeLayer, selection, updateLayer,
  } from "../lib/app";
  import type { Cut, Kind, LayerView, Shading } from "../lib/document";
  import { t } from "../lib/i18n";
  import { defaultKind, invalidFields, kindOf } from "../lib/layers";

  const layers = $derived($document?.layers ?? []);

  /** A field of the cut, given when the user leaves the field, so that every edit is one step of undo. */
  function setCut(layer: LayerView, patch: Partial<Cut>) {
    void updateLayer(layer.id, { cut: { ...layer.cut, ...patch } });
  }

  /** Another kind of layer, with the settings that it starts with. */
  function setKind(layer: LayerView, type: string) {
    setCut(layer, { kind: defaultKind(type as Kind["type"]) });
  }

  /** A setting of the kind that the layer has. */
  function setOfKind(layer: LayerView, patch: Record<string, number | Shading>) {
    setCut(layer, { kind: { ...kindOf(layer.cut), ...patch } as Kind });
  }

  let newName = $state("");

  function add() {
    void addLayer(newName.trim() === "" ? `Layer ${layers.length + 1}` : newName.trim());
    newName = "";
  }

  function text(event: Event): string {
    return (event.currentTarget as HTMLInputElement).value;
  }

  function number(event: Event): number {
    return (event.currentTarget as HTMLInputElement).valueAsNumber;
  }
</script>

<section>
  <h2>{$t("Layers")}</h2>
  <p class="add">
    <input type="text" data-test="new-layer" placeholder={$t("Name of a new layer")} bind:value={newName} />
    <button data-test="add-layer" onclick={add}>{$t("Add layer")}</button>
  </p>
  {#if layers.length === 0}
    <p class="muted">{$t("Import an SVG file to start.")}</p>
  {:else}
    <table>
      <thead>
        <tr>
          <th title={$t("New shapes go on this layer")}>✎</th>
          <th></th>
          <th>{$t("Layer")}</th>
          <th>{$t("Power %")}</th>
          <th>{$t("Speed mm/min")}</th>
          <th>{$t("Passes")}</th>
          <th></th>
        </tr>
      </thead>
      <tbody>
        {#each layers as layer, index (layer.id)}
          {@const bad = invalidFields(layer.cut)}
          <tr data-test="layer-{layer.name}" class:off={!layer.cut.enabled}>
            <td>
              <input
                type="radio" name="active-layer" data-test="active"
                title={$t("New shapes go on this layer")}
                checked={$activeLayer === layer.id}
                onchange={() => activeLayer.set(layer.id)}
              />
            </td>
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
              <div class="name">
                <input
                type="color" data-test="color" title={$t("Colour")}
                value={layer.color}
                onchange={(e) => updateLayer(layer.id, { color: text(e) })}
              />
              <input
                type="text" data-test="name" class="title"
                value={layer.name}
                placeholder={$t("(no layer)")}
                onchange={(e) => updateLayer(layer.id, { name: text(e) })}
                />
              </div>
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
            <td class="actions">
              <button title={$t("Cut earlier")} disabled={index === 0} onclick={() => moveLayer(layer.id, index - 1)}>↑</button>
              <button title={$t("Cut later")} disabled={index === layers.length - 1} onclick={() => moveLayer(layer.id, index + 1)}>↓</button>
              <button
                data-test="to-layer" title={$t("Move the selection to this layer")}
                disabled={$selection.length === 0}
                onclick={() => moveSelectionToLayer(layer.id)}
              >⇥</button>
              <button data-test="remove-layer" title={$t("Remove the layer and what is on it")} onclick={() => removeLayer(layer.id)}>✕</button>
            </td>
          </tr>
          {@const kind = kindOf(layer.cut)}
          <tr data-test="kind-{layer.name}" class="kind" class:off={!layer.cut.enabled}>
            <td></td>
            <td colspan="6">
              <select data-test="kind" value={kind.type} onchange={(e) => setKind(layer, e.currentTarget.value)}>
                <option value="cut">{$t("Cut along the curves")}</option>
                <option value="fill">{$t("Fill the shapes")}</option>
                <option value="engrave">{$t("Engrave the images")}</option>
              </select>
              {#if kind.type === "fill"}
                <label>{$t("Gap mm")}
                  <input
                    type="number" min="0.01" step="0.05" data-test="gap" class:bad={bad.includes("gap")}
                    value={kind.gap} onchange={(e) => setOfKind(layer, { gap: number(e) })}
                  />
                </label>
                <label>{$t("Angle °")}
                  <input
                    type="number" step="15" data-test="angle" class:bad={bad.includes("angle")}
                    value={kind.angle} onchange={(e) => setOfKind(layer, { angle: number(e) })}
                  />
                </label>
              {:else if kind.type === "engrave"}
                <label>{$t("Lines per mm")}
                  <input
                    type="number" min="1" step="1" data-test="lines" class:bad={bad.includes("lines_per_mm")}
                    value={kind.lines_per_mm} onchange={(e) => setOfKind(layer, { lines_per_mm: number(e) })}
                  />
                </label>
                <select data-test="shading" value={kind.shading} onchange={(e) => setOfKind(layer, { shading: e.currentTarget.value as Shading })}>
                  <option value="dither">{$t("Dots (dithering)")}</option>
                  <option value="grey">{$t("Shades as power")}</option>
                  <option value="threshold">{$t("Black and white")}</option>
                </select>
                <label title={$t("How far the head runs past both ends of a line, to be at speed over the image")}>{$t("Overscan mm")}
                  <input
                    type="number" min="0" step="0.5" data-test="overscan" class:bad={bad.includes("overscan")}
                    value={kind.overscan} onchange={(e) => setOfKind(layer, { overscan: number(e) })}
                  />
                </label>
              {/if}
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
  table {
    font-size: 0.85rem;
  }
  td input[type="number"] {
    width: 3.6rem;
  }
  tr.off td:not(:first-child) {
    opacity: 0.55;
  }
  tr.kind td {
    padding-bottom: 0.35rem;
    font-size: 0.8rem;
  }
  tr.kind label {
    margin-left: 0.4rem;
  }
  .name {
    display: flex;
    gap: 0.2rem;
  }
  .name input[type="color"] {
    width: 1.6rem;
    padding: 0;
    border: none;
  }
  .title {
    width: 5rem;
  }
  .actions {
    white-space: nowrap;
  }
  .actions button {
    padding: 0 0.3rem;
  }
  .add {
    display: flex;
    gap: 0.25rem;
  }
  .bad {
    outline: 2px solid #d62728;
  }
  .muted {
    color: #666;
    font-size: 0.85rem;
  }
</style>
