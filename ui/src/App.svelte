<script lang="ts">
  import CalibrationDialog from "./components/CalibrationDialog.svelte";
  import Header from "./components/Header.svelte";
  import LayersPanel from "./components/LayersPanel.svelte";
  import MachinePanel from "./components/MachinePanel.svelte";
  import NestPanel from "./components/NestPanel.svelte";
  import Notices from "./components/Notices.svelte";
  import Preview from "./components/Preview.svelte";
  import SelectionBar from "./components/SelectionBar.svelte";
  import SettingsDialog from "./components/SettingsDialog.svelte";
  import StatusBar from "./components/StatusBar.svelte";
  import Toolbar from "./components/Toolbar.svelte";
  import { about, nestingOpen, runKey, sendDialogTexts, snapshot } from "./lib/app";
  import { actionOf } from "./lib/keys";
  import { locale, t } from "./lib/i18n";

  let settings: SettingsDialog;
  let calibration: CalibrationDialog;
  let aboutDialog: HTMLDialogElement;
  let aboutInfo = $state<{ version: string; licence: string } | null>(null);

  async function showAbout() {
    aboutInfo = await about();
    aboutDialog.showModal();
  }

  function keydown(event: KeyboardEvent) {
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
  <Header onabout={showAbout} onsettings={() => settings.open()} oncalibrate={() => calibration.open()} />
  <div class="body">
    <aside class="left">
      {#if $snapshot.job.type === "Running" || $snapshot.job.type === "ToolChange"}
        <p class="later">{$t("A job runs. Changes come into the next one.")}</p>
      {/if}
      {#if $nestingOpen}<NestPanel />{:else}<LayersPanel />{/if}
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
  <StatusBar />
</main>

<SettingsDialog bind:this={settings} />
<CalibrationDialog bind:this={calibration} />
<dialog bind:this={aboutDialog} data-test="about" class="about">
  <h2>Rezik {aboutInfo?.version ?? ""}</h2>
  <p>{$t("Prepares jobs for a cutting plotter, a diode laser and a CNC mill, and sends them to the machine.")}</p>
  <p data-test="about-licence">{$t("Licence")}: {aboutInfo?.licence ?? ""}. {$t("The program comes with no warranty.")}</p>
  <p>{$t("The licences of the libraries it is built of are in the file THIRD-PARTY-LICENSES of the package.")}</p>
  <p class="row">
    {$t("Language")}:
    <button onclick={() => locale.set("en")}>English</button>
    <button onclick={() => locale.set("sk")}>Slovenčina</button>
  </p>
  <p><button class="primary" data-test="about-close" onclick={() => aboutDialog.close()}>{$t("Close")}</button></p>
</dialog>

<style>
  main {
    display: flex;
    flex-direction: column;
    height: 100vh;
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
  .about {
    width: min(30rem, 90vw);
    padding: 1rem 1.25rem;
    border: 1px solid var(--edge);
    border-radius: 6px;
    color: var(--ink);
  }
  .about .row {
    align-items: center;
  }
</style>
