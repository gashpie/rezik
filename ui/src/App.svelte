<script lang="ts">
  import Calibration from "./components/Calibration.svelte";
  import Header from "./components/Header.svelte";
  import LayersPanel from "./components/LayersPanel.svelte";
  import MachinePanel from "./components/MachinePanel.svelte";
  import MaterialTest from "./components/MaterialTest.svelte";
  import NestPanel from "./components/NestPanel.svelte";
  import Notices from "./components/Notices.svelte";
  import Preview from "./components/Preview.svelte";
  import SelectionBar from "./components/SelectionBar.svelte";
  import Settings from "./components/Settings.svelte";
  import StatusBar from "./components/StatusBar.svelte";
  import TextPanel from "./components/TextPanel.svelte";
  import Toolbar from "./components/Toolbar.svelte";
  import { nestingOpen, runKey, sendDialogTexts, snapshot, textEdit } from "./lib/app";
  import { actionOf } from "./lib/keys";
  import { locale, t } from "./lib/i18n";

  /** What is over the canvas, if anything. */
  let view = $state<"settings" | "about" | "materials" | "material-test" | "calibration" | null>(null);

  function keydown(event: KeyboardEvent) {
    // The drawing under a page is not changed by its keys.
    if (view !== null) return;
    const { key, ctrlKey, shiftKey, metaKey } = event;
    const action = actionOf({ key, ctrlKey, shiftKey, metaKey, target: event.target as HTMLElement | null });
    if (action === null) return;
    event.preventDefault();
    void runKey(action);
  }

  // The dialogs of the core speak the language of the UI, and a screen reader reads in it.
  $effect(() => {
    void sendDialogTexts($t);
    document.documentElement.lang = $locale;
  });
</script>

<svelte:window onkeydown={keydown} />

<main>
  <div class="work">
    <div class="under" inert={view !== null}>
      <Header onabout={() => (view = "about")} onsettings={() => (view = "settings")} oncalibrate={() => (view = "calibration")} />
      <div class="body">
        <aside class="left">
          {#if $snapshot.job.type === "Running" || $snapshot.job.type === "ToolChange"}
            <p class="later">{$t("A job runs. Changes come into the next one.")}</p>
          {/if}
          {#if $textEdit !== null}{#key "id" in $textEdit ? $textEdit.id : null}<TextPanel edit={$textEdit} />{/key}{:else if $nestingOpen}<NestPanel />{:else}<LayersPanel onmaterials={() => (view = "materials")} ontest={() => (view = "material-test")} />{/if}
        </aside>
        <Toolbar />
        <div class="middle">
          <SelectionBar />
          <div class="canvas">
            <Preview />
            <Notices />
          </div>
        </div>
        <aside class="right">
          <MachinePanel />
        </aside>
      </div>
    </div>
    {#if view === "calibration"}
      <Calibration onclose={() => (view = null)} />
    {:else if view === "material-test"}
      <MaterialTest onclose={() => (view = null)} />
    {:else if view !== null}
      <Settings page={view === "about" ? "application" : view === "materials" ? "materials" : "machine"} onclose={() => (view = null)} oncalibrate={() => (view = "calibration")} />
    {/if}
  </div>
  <StatusBar />
</main>

<style>
  main {
    display: flex;
    flex-direction: column;
    height: 100vh;
  }
  .work,
  .under {
    position: relative;
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
  }
  .body {
    position: relative;
    display: flex;
    flex: 1;
    min-height: 0;
  }
  aside {
    display: flex;
    flex: none;
    flex-direction: column;
    box-sizing: border-box;
    width: 310px;
    overflow-y: auto;
    background: var(--panel);
  }
  aside > :global(section) {
    padding: 14px 16px;
  }
  aside > :global(section + section) {
    border-top: 1px solid var(--line);
  }
  .later {
    margin: 0;
    padding: 9px 16px;
    border-bottom: 1px solid var(--line);
    background: var(--ground);
    font-size: 13px;
  }
  .left {
    border-right: 1px solid var(--line);
  }
  .right {
    border-left: 1px solid var(--line);
  }
  .middle {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
  }
  .canvas {
    position: relative;
    display: flex;
    flex: 1;
    min-height: 0;
  }
  @media (max-width: 1340px) {
    .left {
      width: 280px;
    }
    .right {
      width: 296px;
    }
  }
</style>
