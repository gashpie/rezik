<!-- The tools at the side of the canvas. -->
<script lang="ts">
  import { nestingOpen, snapshot, tool, type Tool } from "../lib/app";
  import { t } from "../lib/i18n";
  import Icon from "./Icon.svelte";

  const withTabs = $derived($snapshot.settings.kind !== "hpgl-plotter");
  $effect(() => {
    if (!withTabs && $tool === "tabs") tool.set("select");
  });

  type Shown = Exclude<Tool, "place">;
  const drawing: [Shown, string][] = [
    ["select", "Select"],
    ["rectangle", "Rectangle"],
    ["ellipse", "Ellipse"],
    ["line", "Line"],
    ["text", "Text"],
  ];
  // A plotter leaves no tabs.
  const tools = $derived(withTabs ? [...drawing, ["tabs", "Place the tabs"] as [Shown, string]] : drawing);
</script>

<div class="tools" role="toolbar" aria-label={$t("Tools for drawing")} aria-orientation="vertical">
  {#each tools as [name, label] (name)}
    <button
      class="quiet icon" class:active={$tool === name} data-test="tool-{name}" title={$t(label)} aria-label={$t(label)} aria-pressed={$tool === name}
      onclick={() => tool.set(name)}
    ><Icon name={name} /></button>
  {/each}
  <hr />
  <button
    class="quiet icon" class:active={$nestingOpen} data-test="nest-open" title={$t("Lay out on the material")} aria-label={$t("Lay out on the material")}
    aria-pressed={$nestingOpen} onclick={() => nestingOpen.update((open) => !open)}
  ><Icon name="nest" /></button>
</div>

<style>
  .tools {
    display: flex;
    flex: none;
    flex-direction: column;
    gap: 4px;
    padding: 8px 6px;
    border-right: 1px solid var(--line);
    background: var(--panel);
  }
  .tools .icon {
    width: 40px;
    height: 40px;
  }
  .tools .active,
  .tools .active:hover {
    background: var(--accent);
    color: var(--on-accent);
  }
  hr {
    width: 32px;
    margin: 4px auto;
    border: 0;
    border-top: 1px solid var(--line);
  }
</style>
