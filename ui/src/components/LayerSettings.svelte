<!-- What the machine that is worked with does with one layer. A layer has settings for each kind of machine. -->
<script lang="ts">
  import { moveSelectionToLayer, removeLayer, selection, snapshot, updateLayer } from "../lib/app";
  import type { Cut, Cutting, Kind, LayerView, Mill, Plot, Shading } from "../lib/document";
  import { t } from "../lib/i18n";
  import {
    KINDS, OPERATIONS, PEN_FILL, PLOT_TOOLS, WITH_TABS, defaultKind, invalidFields, invalidMillFields, invalidPlotFields, kindOf, type Field as Name,
  } from "../lib/layers";
  import { cuttingOf } from "../lib/materials";
  import Field from "./Field.svelte";
  import Icon from "./Icon.svelte";
  import MaterialPicker from "./MaterialPicker.svelte";

  const { layer }: { layer: LayerView } = $props();
  const machine = $derived($snapshot.settings.kind);
  const tools = $derived($snapshot.settings.tools);
  const kind = $derived(kindOf(layer.cut));
  const { mill, plot, cut } = $derived(layer);
  const bad = $derived<Name[]>(
    machine === "grbl-mill" ? invalidMillFields(mill, tools) : machine === "hpgl-plotter" ? invalidPlotFields(plot) : invalidFields(cut),
  );

  const CUTTING: [keyof Cutting, string][] = [
    ["feed", "Feed mm/min"], ["plunge", "Plunge mm/min"], ["rpm", "Spindle (S)"], ["pass_depth", "Pass mm"],
  ];

  // A field gives its value when the user leaves it, so that every edit is one step of undo.
  const setMill = (patch: Partial<Mill>) => void updateLayer(layer.id, { mill: { ...mill, ...patch } });
  const setPlot = (patch: Partial<Plot>) => void updateLayer(layer.id, { plot: { ...plot, ...patch } });
  const setCut = (patch: Partial<Cut>) => void updateLayer(layer.id, { cut: { ...cut, ...patch } });
  const setTabs = (patch: Partial<Mill["tabs"]>) => setMill({ tabs: { ...mill.tabs, ...patch } });
  const setOfKind = (patch: Record<string, number | Shading>) => setCut({ kind: { ...kind, ...patch } as Kind });
</script>

{#snippet number(test: string, label: string, name: Name, value: number, set: (value: number) => void, step: number | "any" = "any", min: number | undefined = 0, title?: string)}
  <Field label={$t(label)} {title}>
    <input type="number" {step} {min} data-test={test} class:bad={bad.includes(name)} {value} onchange={(e) => set(e.currentTarget.valueAsNumber)} />
  </Field>
{/snippet}

{#snippet choice(test: string, label: string, options: [string, string][], value: string, set: (value: string) => void)}
  <Field label={$t(label)}>
    <select data-test={test} {value} onchange={(e) => set(e.currentTarget.value)}>
      {#each options as [key, name] (key)}<option value={key}>{$t(name)}</option>{/each}
    </select>
  </Field>
{/snippet}

<section class="settings" data-test="kind-{layer.name}">
  <div class="head">
    <input
      class="title" data-test="name" value={layer.name} placeholder={$t("(no layer)")} aria-label={$t("Name of the layer")} title={$t("Name of the layer")}
      onchange={(e) => updateLayer(layer.id, { name: e.currentTarget.value })}
    />
    <button
      class="quiet icon" data-test="to-layer" title={$t("Move the selection to this layer")} aria-label={$t("Move the selection to this layer")}
      disabled={$selection.length === 0} onclick={() => moveSelectionToLayer(layer.id)}
    ><Icon name="to-layer" /></button>
    <button
      class="quiet icon" data-test="remove-layer" title={$t("Remove the layer and what is on it")} aria-label={$t("Remove the layer and what is on it")}
      onclick={() => removeLayer(layer.id)}
    ><Icon name="delete" /></button>
  </div>

  <MaterialPicker {layer}>
    {#if machine === "grbl-mill"}
      <div class="row wide">
        {@render choice("operation", "Operation", OPERATIONS, mill.operation, (operation) => setMill({ operation: operation as Mill["operation"] }))}
        {@render number("depth", "Depth mm", "depth", mill.depth, (depth) => setMill({ depth }), 0.5)}
      </div>
      <Field label={$t("Tool")}>
        <select data-test="mill-tool" class:bad={bad.includes("tool")} value={mill.tool} onchange={(e) => setMill({ tool: Number(e.currentTarget.value) })}>
          {#if !tools.some((tool) => tool.number === mill.tool)}
            <option value={mill.tool}>{mill.tool} ({$t("not in the settings")})</option>
          {/if}
          {#each tools as tool (tool.number)}<option value={tool.number}>{tool.number}: {tool.name}</option>{/each}
        </select>
      </Field>
      {#if WITH_TABS.includes(mill.operation)}
        <div class="row">
          {@render number("tabs-count", "Tabs", "tabs_count", mill.tabs.count, (count) => setTabs({ count }), 1, 0, $t("Bridges that hold the part in the material until they are cut by hand"))}
          {#if mill.tabs.count > 0}
            {@render number("tabs-width", "Width mm", "tabs_width", mill.tabs.width, (width) => setTabs({ width }), 0.5)}
            {@render number("tabs-height", "Height mm", "tabs_height", mill.tabs.height, (height) => setTabs({ height }), 0.1)}
          {/if}
        </div>
      {:else if mill.operation === "drill"}
        <p class="muted">{$t("A hole at the centre of every shape, with the tool lifted to clear the chips.")}</p>
      {:else if mill.operation === "pocket"}
        <p class="muted">{$t("The inside of the closed shapes is cleared to the depth.")}</p>
      {/if}
      <label class="check" title={$t("Other values for this layer than the tool has in the settings, as another material needs")}>
        <input
          type="checkbox" data-test="own-cutting" checked={mill.cutting !== null} disabled={mill.cutting === null && cuttingOf(mill.tool, tools) === null}
          onchange={(e) => setMill({ cutting: e.currentTarget.checked ? cuttingOf(mill.tool, tools) : null })}
        />
        {$t("Own cutting values")}
      </label>
      {#if mill.cutting !== null}
        {@const cutting = mill.cutting}
        <div class="pairs">
          {#each CUTTING as [name, label] (name)}
            {@render number(`cutting-${name}`, label, name, cutting[name], (value) => setMill({ cutting: { ...cutting, [name]: value } }))}
          {/each}
        </div>
      {/if}
    {:else if machine === "hpgl-plotter"}
      <div class="row">
        {@render choice("tool", "Tool", PLOT_TOOLS, plot.tool, (tool) => setPlot({ tool: tool as Plot["tool"] }))}
        {@render number("passes", "Passes", "passes", plot.passes, (passes) => setPlot({ passes }), 1, 1)}
      </div>
      {#if plot.tool === "knife"}
        <p class="muted">{$t("The knife cuts along the curves; its offset is in the settings of the machine.")}</p>
      {:else}
        <label class="check">
          <input type="checkbox" data-test="pen-fill" checked={plot.fill !== null} onchange={(e) => setPlot({ fill: e.currentTarget.checked ? PEN_FILL : null })} />
          {$t("Fill the shapes with lines too")}
        </label>
        {#if plot.fill !== null}
          {@const fill = plot.fill}
          <div class="row">
            {@render number("gap", "Gap mm", "gap", fill.gap, (gap) => setPlot({ fill: { ...fill, gap } }), 0.5)}
            {@render number("angle", "Angle °", "angle", fill.angle, (angle) => setPlot({ fill: { ...fill, angle } }), 15, undefined)}
          </div>
        {/if}
      {/if}
    {:else}
      {@render choice("kind", "What it does", KINDS, kind.type, (type) => setCut({ kind: defaultKind(type as Kind["type"]) }))}
      <div class="row">
        {@render number("power", "Power %", "power_percent", cut.power_percent, (power_percent) => setCut({ power_percent }), 1)}
        {@render number("feed", "Speed mm/min", "feed", cut.feed, (feed) => setCut({ feed }), 10)}
      </div>
      <div class="row">
        {@render number("passes", "Passes", "passes", cut.passes, (passes) => setCut({ passes }), 1, 1)}
        {#if kind.type === "fill"}
          {@render number("gap", "Gap mm", "gap", kind.gap, (gap) => setOfKind({ gap }), 0.05)}
          {@render number("angle", "Angle °", "angle", kind.angle, (angle) => setOfKind({ angle }), 15, undefined)}
        {:else if kind.type === "engrave"}
          {@render number("lines", "Lines per mm", "lines_per_mm", kind.lines_per_mm, (lines_per_mm) => setOfKind({ lines_per_mm }), 1)}
          {@render number("overscan", "Overscan mm", "overscan", kind.overscan, (overscan) => setOfKind({ overscan }), 0.5, 0, $t("How far the head runs past both ends of a line, to be at speed over the image"))}
        {/if}
      </div>
      {#if kind.type === "engrave"}
        {@render choice("shading", "Shading", [["dither", "Dots (dithering)"], ["grey", "Shades as power"], ["threshold", "Black and white"]], kind.shading, (shading) => setOfKind({ shading: shading as Shading }))}
      {/if}
    {/if}
  </MaterialPicker>
</section>

<style>
  .settings {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .head {
    display: flex;
    align-items: center;
    margin: -5px -8px -4px -9px;
  }
  .title {
    flex: 1;
    border-color: transparent;
    background: none;
    font-size: 16px;
    font-weight: 600;
  }
  .title:hover,
  .title:focus {
    border-color: var(--edge);
    background: var(--field);
  }
  .wide > :global(:first-child) {
    flex: 1.7;
  }
  .pairs {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }
</style>
