<script lang="ts">
  import {
    activeLayer, addLayer, document, moveLayer, moveSelectionToLayer, removeLayer, selection, snapshot, updateLayer,
  } from "../lib/app";
  import type { Cut, Cutting, Kind, LayerView, Mill, Plot, Shading } from "../lib/document";
  import { t } from "../lib/i18n";
  import { cuttingOf } from "../lib/materials";
  import MaterialPicker from "./MaterialPicker.svelte";
  import { PEN_FILL, WITH_TABS, defaultKind, invalidFields, invalidMillFields, invalidPlotFields, kindOf } from "../lib/layers";

  const layers = $derived($document?.layers ?? []);
  // A layer has settings for the laser and for the plotter; the ones of the machine that is worked with are shown.
  const plotter = $derived($snapshot.settings.kind === "hpgl-plotter");
  const mill = $derived($snapshot.settings.kind === "grbl-mill");
  const tools = $derived($snapshot.settings.tools);

  /** A setting of the mill, given when the user leaves the field. */
  function setMill(layer: LayerView, patch: Partial<Mill>) {
    void updateLayer(layer.id, { mill: { ...layer.mill, ...patch } });
  }

  function setTabs(layer: LayerView, patch: Partial<Mill["tabs"]>) {
    setMill(layer, { tabs: { ...layer.mill.tabs, ...patch } });
  }

  const CUTTING: [keyof Cutting, string][] = [
    ["feed", "Feed mm/min"], ["plunge", "Plunge mm/min"], ["rpm", "Spindle (S)"], ["pass_depth", "Pass mm"],
  ];

  /** Whether the layer is on for the machine that is worked with, and how to switch it. */
  const enabledOf = (layer: LayerView) => (mill ? layer.mill.enabled : plotter ? layer.plot.enabled : layer.cut.enabled);
  function setEnabled(layer: LayerView, enabled: boolean) {
    if (mill) setMill(layer, { enabled });
    else if (plotter) setPlot(layer, { enabled });
    else setCut(layer, { enabled });
  }

  /** A setting of the plotter, given when the user leaves the field. */
  function setPlot(layer: LayerView, patch: Partial<Plot>) {
    void updateLayer(layer.id, { plot: { ...layer.plot, ...patch } });
  }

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
          {#if mill}
            <th>{$t("Operation")}</th>
            <th>{$t("Tool")}</th>
            <th>{$t("Depth mm")}</th>
          {:else if plotter}
            <th colspan="2">{$t("Tool")}</th>
            <th>{$t("Passes")}</th>
          {:else}
            <th>{$t("Power %")}</th>
            <th>{$t("Speed mm/min")}</th>
            <th>{$t("Passes")}</th>
          {/if}
          <th></th>
        </tr>
      </thead>
      <tbody>
        {#each layers as layer, index (layer.id)}
          {@const bad = mill ? invalidMillFields(layer.mill, tools) : plotter ? invalidPlotFields(layer.plot) : invalidFields(layer.cut)}
          {@const enabled = enabledOf(layer)}
          <tr data-test="layer-{layer.name}" class:off={!enabled}>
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
                checked={enabled}
                onchange={(e) => setEnabled(layer, e.currentTarget.checked)}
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
            {#if mill}
              <td>
                <select
                  data-test="operation" value={layer.mill.operation}
                  onchange={(e) => setMill(layer, { operation: e.currentTarget.value as Mill["operation"] })}
                >
                  <option value="outside">{$t("Cut out (outside)")}</option>
                  <option value="inside">{$t("Cut a hole (inside)")}</option>
                  <option value="on">{$t("Along the line")}</option>
                  <option value="pocket">{$t("Pocket")}</option>
                  <option value="drill">{$t("Drill")}</option>
                  <option value="engrave">{$t("Engrave")}</option>
                </select>
              </td>
              <td>
                <select
                  data-test="mill-tool" class:bad={bad.includes("tool")} value={layer.mill.tool}
                  onchange={(e) => setMill(layer, { tool: Number(e.currentTarget.value) })}
                >
                  {#if !tools.some((tool) => tool.number === layer.mill.tool)}
                    <option value={layer.mill.tool}>{layer.mill.tool} ({$t("not in the settings")})</option>
                  {/if}
                  {#each tools as tool (tool.number)}
                    <option value={tool.number}>{tool.number} {tool.name}</option>
                  {/each}
                </select>
              </td>
              <td>
                <input
                  type="number" min="0.05" step="0.5" data-test="depth" class:bad={bad.includes("depth")}
                  value={layer.mill.depth} onchange={(e) => setMill(layer, { depth: number(e) })}
                />
              </td>
            {:else if plotter}
              <td colspan="2">
                <select data-test="tool" value={layer.plot.tool} onchange={(e) => setPlot(layer, { tool: e.currentTarget.value as Plot["tool"] })}>
                  <option value="knife">{$t("Knife")}</option>
                  <option value="pen">{$t("Pen")}</option>
                </select>
              </td>
              <td>
                <input
                  type="number" min="1" step="1"
                  data-test="passes"
                  class:bad={bad.includes("passes")}
                  value={layer.plot.passes}
                  onchange={(e) => setPlot(layer, { passes: number(e) })}
                />
              </td>
            {:else}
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
            {/if}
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
          <tr data-test="kind-{layer.name}" class="kind" class:off={!enabled}>
            <td></td>
            <td colspan="6">
              {#if mill}
                <div>
                  <label class="check" title={$t("Other values for this layer than the tool has in the settings, as another material needs")}>
                    <input
                      type="checkbox" data-test="own-cutting" checked={layer.mill.cutting !== null}
                      disabled={layer.mill.cutting === null && cuttingOf(layer.mill.tool, tools) === null}
                      onchange={(e) => setMill(layer, { cutting: e.currentTarget.checked ? cuttingOf(layer.mill.tool, tools) : null })}
                    /> {$t("Own cutting values")}
                  </label>
                  {#if layer.mill.cutting !== null}
                    {@const cutting = layer.mill.cutting}
                    {#each CUTTING as [field, label] (field)}
                      <label>{$t(label)}
                        <input
                          type="number" min="0" step="any" data-test="cutting-{field}" class:bad={bad.includes(field)}
                          value={cutting[field]} onchange={(e) => setMill(layer, { cutting: { ...cutting, [field]: number(e) } })}
                        />
                      </label>
                    {/each}
                  {/if}
                </div>
                {#if WITH_TABS.includes(layer.mill.operation)}
                  {@const tabs = layer.mill.tabs}
                  <label title={$t("Bridges that hold the part in the material until they are cut by hand")}>{$t("Tabs")}
                    <input
                      type="number" min="0" step="1" data-test="tabs-count" class:bad={bad.includes("tabs_count")}
                      value={tabs.count} onchange={(e) => setTabs(layer, { count: number(e) })}
                    />
                  </label>
                  {#if tabs.count > 0}
                    <label>{$t("Width mm")}
                      <input
                        type="number" min="0.5" step="0.5" data-test="tabs-width" class:bad={bad.includes("tabs_width")}
                        value={tabs.width} onchange={(e) => setTabs(layer, { width: number(e) })}
                      />
                    </label>
                    <label>{$t("Height mm")}
                      <input
                        type="number" min="0.1" step="0.1" data-test="tabs-height" class:bad={bad.includes("tabs_height")}
                        value={tabs.height} onchange={(e) => setTabs(layer, { height: number(e) })}
                      />
                    </label>
                  {/if}
                {:else if layer.mill.operation === "drill"}
                  <span class="muted">{$t("A hole at the centre of every shape, with the tool lifted to clear the chips.")}</span>
                {:else if layer.mill.operation === "pocket"}
                  <span class="muted">{$t("The inside of the closed shapes is cleared to the depth.")}</span>
                {/if}
              {:else if plotter}
                {#if layer.plot.tool === "pen"}
                  <label class="check">
                    <input
                      type="checkbox" data-test="pen-fill" checked={layer.plot.fill !== null}
                      onchange={(e) => setPlot(layer, { fill: e.currentTarget.checked ? PEN_FILL : null })}
                    /> {$t("Fill the shapes with lines too")}
                  </label>
                  {#if layer.plot.fill !== null}
                    {@const fill = layer.plot.fill}
                    <label>{$t("Gap mm")}
                      <input
                        type="number" min="0.01" step="0.5" data-test="gap" class:bad={bad.includes("gap")}
                        value={fill.gap} onchange={(e) => setPlot(layer, { fill: { ...fill, gap: number(e) } })}
                      />
                    </label>
                    <label>{$t("Angle °")}
                      <input
                        type="number" step="15" data-test="angle" class:bad={bad.includes("angle")}
                        value={fill.angle} onchange={(e) => setPlot(layer, { fill: { ...fill, angle: number(e) } })}
                      />
                    </label>
                  {/if}
                {:else}
                  <span class="muted">{$t("The knife cuts along the curves; its offset is in the settings of the machine.")}</span>
                {/if}
              {:else}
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
              {/if}
              <MaterialPicker {layer} />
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
    outline: 2px solid var(--stop);
  }
  .muted {
    color: var(--muted);
    font-size: 0.85rem;
  }
</style>
