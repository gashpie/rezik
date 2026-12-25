<!-- What the machine that is worked with does with one layer. A layer has settings for each kind of machine. -->
<script lang="ts">
  import {
    document, fillLayer, keepInMaterial, moveSelectionToLayer, placeTabsAgain, removeLayer, selection, serverUp, setLayer, snapshot, stock, tool, updateLayer,
  } from "../lib/app";
  import type { Cut, Kind, LayerView, Mill, Plot, Shading } from "../lib/document";
  import { locale, t } from "../lib/i18n";
  import {
    KINDS, OPERATIONS, PEN_FILL, PLOT_TOOLS, WITH_WALLS, WITH_TABS, defaultKind, invalidFields, invalidMillFields, invalidPlotFields, kindOf, type Field as Name,
  } from "../lib/layers";
  import {
    byThickness, cuttingOf, FIELDS, fieldsOf, keyOf, keysOf, nearestThickness, valid, valuesFor, valuesOf, withValues, type Field as Value, type Values,
  } from "../lib/materials";
  import { splitUnit } from "../lib/theme";
  import Field from "./Field.svelte";
  import Icon from "./Icon.svelte";

  const { layer }: { layer: LayerView } = $props();
  const machine = $derived($snapshot.settings.kind);
  const tools = $derived($snapshot.settings.tools);
  const kind = $derived(kindOf(layer.cut));
  const { mill, plot, cut } = $derived(layer);
  const bad = $derived<Name[]>(
    machine === "grbl-mill" ? invalidMillFields(mill, tools) : machine === "hpgl-plotter" ? invalidPlotFields(plot) : invalidFields(cut),
  );

  const key = $derived(keyOf(layer, machine));
  const values = $derived(valuesOf(layer, machine));
  const fields = $derived(FIELDS[machine].filter(([field]) => fieldsOf(machine, key).includes(field)));
  const source = $derived($stock?.sources.get(layer.id) ?? "free");
  const thickness = $derived($stock?.thickness ?? 0);
  const plain = (value: number | undefined) => (value ?? NaN).toLocaleString($locale, { useGrouping: false });
  /** The material as it is for this layer. */
  const material = $derived(`${$stock?.material ?? ""}${byThickness(machine, key) ? ` ${plain(thickness)} mm` : ""}`);
  const nearest = $derived($stock?.found && nearestThickness($stock.found, machine, key, thickness));
  const STEPS: Partial<Record<Value, number>> = { power_percent: 1, feed: 10, passes: 1, gap: 0.05, lines_per_mm: 1, kerf: 0.01 };

  // A field gives its value when the user leaves it, so that every edit is one step of undo.
  const setMill = (patch: Partial<Mill>) => void updateLayer(layer.id, { mill: { ...mill, ...patch } });
  const setPlot = (patch: Partial<Plot>) => void updateLayer(layer.id, { plot: { ...plot, ...patch } });
  const setCut = (patch: Partial<Cut>) => void updateLayer(layer.id, { cut: { ...cut, ...patch } });
  const setTabs = (patch: Partial<Mill["tabs"]>) => setMill({ tabs: { ...mill.tabs, ...patch } });
  const laserTabs = $derived(cut.tabs ?? { count: 0, width: 0.5 });
  /** How many shapes of the layer have their tabs by hand. */
  const byHand = $derived([...($document?.objects.values() ?? [])].filter((object) => object.layer === layer.id && object.tabs).length);
  const setOfKind = (patch: Record<string, number | boolean | Shading>) => setCut({ kind: { ...kind, ...patch } as Kind });
  const setOwn = (next: Values | null) => void setLayer(withValues(layer, machine, next, true));
  /** Values to begin with: a layer of a mill starts with those of its tool. */
  const first = () => (machine === "grbl-mill" ? { ...cuttingOf(mill.tool, tools) } : values);
</script>

{#snippet editTabs()}
  {#if byHand > 0}
    <p class="muted" data-test="tabs-by-hand">{$t("Shapes with tabs placed by hand, which the number does not change:")} {byHand}</p>
  {/if}
  <div class="buttons">
    <button data-test="tabs-edit" aria-pressed={$tool === "tabs"} onclick={() => tool.set($tool === "tabs" ? "select" : "tabs")}>{$t($tool === "tabs" ? "Done" : "Edit the tabs")}</button>
    {#if byHand > 0}
      <button data-test="tabs-again" title={$t("The tabs placed by hand are given up")} onclick={() => void placeTabsAgain(layer.id)}>{$t("Place them again")}</button>
    {/if}
  </div>
{/snippet}

{#snippet fieldsOfValues()}
  <div class="pairs">
    {#each fields as [field, label] (field)}
      {@render number(field, label, field, values?.[field] ?? NaN, (value) => setOwn({ ...values, [field]: value }), STEPS[field] ?? "any", field === "passes" ? 1 : 0, field === "kerf" ? $t("How wide the beam cuts. It goes half of that beside the shapes, so that they come out in their size; 0 is along the curves") : undefined)}
    {/each}
  </div>
{/snippet}

{#snippet list(shown: Values)}
  <dl>
    {#each fields as [field, label] (field)}
      {@const { text, unit } = splitUnit($t(label))}
      <dt>{text}</dt><dd data-test="has-{field}">{plain(shown[field])} {unit}</dd>
    {/each}
  </dl>
{/snippet}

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

  {#if machine === "grbl-mill"}
    <div class="row wide">
      {@render choice("operation", "Operation", OPERATIONS, mill.operation, (operation) => setMill({ operation: operation as Mill["operation"], ...(operation === "vcarve" ? { through: false } : {}) }))}
      {#if !mill.through}{@render number("depth", mill.operation === "vcarve" ? "At most mm" : "Depth mm", "depth", mill.depth, (depth) => setMill({ depth }), 0.5)}{/if}
    </div>
    {#if mill.operation !== "vcarve"}
      <label class="check">
        <input type="checkbox" data-test="through" checked={mill.through} onchange={(e) => setMill(e.currentTarget.checked ? { through: true, depth: thickness } : { through: false })} />
        {$t("Through the whole material")} ({plain(thickness)} mm)
      </label>
    {/if}
    <Field label={$t("Tool")}>
      <select data-test="mill-tool" class:bad={bad.includes("tool")} value={mill.tool} onchange={(e) => fillLayer({ ...layer, mill: { ...mill, tool: Number(e.currentTarget.value) } })}>
        {#if !tools.some((tool) => tool.number === mill.tool)}
          <option value={mill.tool}>{mill.tool} ({$t("not in the settings")})</option>
        {/if}
        {#each tools as { number, name } (number)}<option value={number}>{number}: {name}</option>{/each}
      </select>
    </Field>
    {#if WITH_TABS.includes(mill.operation)}
      <div class="row">
        {@render number("tabs-count", "Tabs", "tabs_count", mill.tabs.count, (count) => setTabs({ count }), 1, 0, $t("Bridges that hold the part in the material until they are cut by hand"))}
        {@render number("tabs-width", "Width mm", "tabs_width", mill.tabs.width, (width) => setTabs({ width }), 0.5)}
        {@render number("tabs-height", "Height mm", "tabs_height", mill.tabs.height, (height) => setTabs({ height }), 0.1)}
      </div>
      {@render editTabs()}
    {:else if mill.operation === "drill"}
      <p class="muted">{$t("A hole at the centre of every shape, with the tool lifted to clear the chips.")}</p>
    {:else if mill.operation === "pocket"}
      <p class="muted">{$t("The inside of the closed shapes is cleared to the depth.")}</p>
    {:else if mill.operation === "vcarve"}
      <p class="muted">{$t("The closed shapes are carved as deep as they are wide, with sharp corners, but not deeper than this.")}</p>
      {#if bad.includes("tool")}<p data-test="needs-v">{$t("Choose a V bit.")}</p>{/if}
    {/if}
    {#if WITH_WALLS.includes(mill.operation)}
      {@render choice("direction", "Direction", [["conventional", "Conventional"], ["climb", "Climb"]], mill.climb ? "climb" : "conventional", (direction) => setMill({ climb: direction === "climb" }))}
      <label class="check" title={$t("The tool goes a little into every inside corner, so that a part with square corners fits in")}>
        <input type="checkbox" data-test="dogbones" checked={mill.dogbones} onchange={(e) => setMill({ dogbones: e.currentTarget.checked })} />
        {$t("Clear the inside corners (dogbones)")}
      </label>
    {/if}
    {#if mill.operation !== "drill" && mill.operation !== "vcarve"}
      <div class="row">
        {@render number("ramp", "Ramp °", "ramp", mill.ramp ?? 0, (ramp) => setMill({ ramp }), 1, 0, $t("The tool goes down along its way at this angle and not straight; 0 is straight down. For wood and plastic 3 to 5 degrees"))}
        {#if WITH_WALLS.includes(mill.operation)}{@render number("finish", "Finishing mm", "finish", mill.finish ?? 0, (finish) => setMill({ finish }), 0.1, 0, $t("This much is left at the walls and taken by a last pass at the full depth; 0 is no such pass"))}{/if}
      </div>
    {/if}
  {:else if machine === "hpgl-plotter"}
    {@render choice("tool", "Tool", PLOT_TOOLS, plot.tool, (tool) => fillLayer({ ...layer, plot: { ...plot, tool: tool as Plot["tool"] } }))}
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
    {@render choice("kind", "What it does", KINDS, kind.type, (type) => fillLayer({ ...layer, cut: { ...cut, kind: defaultKind(type as Kind["type"]) } }))}
    {#if kind.type === "cut"}
      {#if cut.kerf}
        {@render choice("inside", "The beam goes", [["outside", "Around parts (outside)"], ["inside", "In holes (inside)"]], cut.inside ? "inside" : "outside", (side) => setCut({ inside: side === "inside" }))}
      {/if}
      <div class="row">
        {@render number("tabs-count", "Tabs", "tabs_count", laserTabs.count, (count) => setCut({ tabs: { ...laserTabs, count } }), 1, 0, $t("Places where the laser is off, so that the part stays in the material until you break it out"))}
        {@render number("tabs-width", "Width mm", "tabs_width", laserTabs.width, (width) => setCut({ tabs: { ...laserTabs, width } }), 0.1)}
      </div>
      {@render editTabs()}
      <div class="row">
        {@render number("lead", "Lead-in mm", "lead", cut.lead ?? 0, (lead) => setCut({ lead }), 0.5, 0, $t("The cut begins beside the shape, in the waste, so that the mark of the start is not on the part. Where there is no room it begins on the line"))}
      </div>
    {:else if kind.type === "fill"}
      <div class="row wide">
        {@render choice("pattern", "Pattern", [["lines", "Parallel lines"], ["rings", "Along the outline (offset)"]], kind.rings ? "rings" : "lines", (pattern) => setOfKind({ rings: pattern === "rings" }))}
        {#if !kind.rings}{@render number("angle", "Angle °", "angle", kind.angle, (angle) => setOfKind({ angle }), 15, undefined)}{/if}
      </div>
    {:else if kind.type === "engrave"}
      <div class="row wide">
        {@render choice("shading", "Shading", [["dither", "Dots (dithering)"], ["grey", "Shades as power"], ["threshold", "Black and white"]], kind.shading, (shading) => setOfKind({ shading: shading as Shading }))}
        {@render number("overscan", "Overscan mm", "overscan", kind.overscan, (overscan) => setOfKind({ overscan }), 0.5, 0, $t("How far the head runs past both ends of a line, to be at speed over the image"))}
      </div>
    {/if}
    <label class="check" title={$t("The output for the air of the controller (M8), when something is connected to it")}>
      <input type="checkbox" data-test="air" checked={cut.air ?? false} onchange={(e) => setCut({ air: e.currentTarget.checked })} />
      {$t("Air during this layer")}
    </label>
  {/if}

  <div data-test="values" data-source={source} class:box={source !== "free"} class:warn={source === "missing" || source === "changed"}>
    {#if source === "free"}
      {#if machine === "grbl-mill"}
        <label class="check" title={$t("Other values for this layer than the tool has in the settings, as another material needs")}>
          <input
            type="checkbox" data-test="own-cutting" checked={mill.cutting !== null} disabled={mill.cutting === null && cuttingOf(mill.tool, tools) === null}
            onchange={(e) => (e.currentTarget.checked ? setOwn(first()) : setMill({ cutting: null, own: false }))}
          />
          {$t("Own cutting values")}
        </label>
      {/if}
      {#if values !== null}{@render fieldsOfValues()}{/if}
    {:else if source === "own"}
      <h3>{$t("Own values")}</h3>
      {@render fieldsOfValues()}
      <button class="primary" data-test="values-keep" title={material} disabled={!$serverUp || !valid(values)} onclick={() => keepInMaterial(layer)}>{$t("Save into the material")}</button>
      <button data-test="values-drop" onclick={() => fillLayer(layer)}>{$t("Back to the values of the material")}</button>
    {:else if source === "missing"}
      <h3>{$t("Its values are missing")}</h3>
      <p>{material} {$t("has no values for:")} {$t(keysOf(machine, tools).find(([k]) => k === key)?.[1] ?? key)}</p>
      {#if nearest !== undefined && $stock?.found}
        {@const near = valuesFor($stock.found, machine, key, nearest)}
        <button data-test="values-near" onclick={() => setOwn(near)}>{$t("Start with the values for")} {plain(nearest)} mm</button>
      {/if}
      <button data-test="values-own" disabled={machine === "grbl-mill" && cuttingOf(mill.tool, tools) === null} onclick={() => setOwn(first())}>{$t("Type the values")}</button>
    {:else}
      <p class="muted">{source === "changed" ? $t("Of the project. The material has other values now:") : $t("Of the material")} {material}</p>
      {#if values !== null}{@render list(values)}{/if}
      <button data-test="values-own" onclick={() => setOwn(values ?? first())}>{$t("Change only for this layer")}</button>
    {/if}
  </div>
</section>

<style>
  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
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
  [data-test="values"] {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .box {
    padding: 10px 12px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--field);
  }
  .warn {
    background: var(--notice);
  }
  .warn .muted {
    color: inherit;
  }
  .box button {
    white-space: normal;
  }
  h3 {
    font-size: 14px;
  }
  .box p {
    margin: 0;
    overflow-wrap: anywhere;
  }
  dl {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 3px 12px;
    margin: 0;
  }
  dt {
    color: var(--muted);
  }
  dd {
    margin: 0;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .pairs {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }
</style>
