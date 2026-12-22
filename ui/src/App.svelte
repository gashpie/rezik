<script lang="ts">
  import JobPanel from "./components/JobPanel.svelte";
  import LayersPanel from "./components/LayersPanel.svelte";
  import MachinePanel from "./components/MachinePanel.svelte";
  import NestPanel from "./components/NestPanel.svelte";
  import Preview from "./components/Preview.svelte";
  import SelectionPanel from "./components/SelectionPanel.svelte";
  import Toolbar from "./components/Toolbar.svelte";
  import {
    about, document, importImage, importSvg, newProject, notice, noticeDetail, openProject, redo, runKey, saveProject, saveProjectAs, sendDialogTexts,
    serverDown, serverUp, undo,
  } from "./lib/app";
  import { actionOf } from "./lib/keys";
  import { locale, t } from "./lib/i18n";

  async function chosen(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (file !== undefined) {
      // A drawing by its name or type; anything else is tried as an image, and the core says if it is not one.
      const drawing = file.type === "image/svg+xml" || file.name.toLowerCase().endsWith(".svg");
      if (drawing) await importSvg(await file.text());
      else await importImage(new Uint8Array(await file.arrayBuffer()));
    }
    input.value = "";
  }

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

  // The dialogs of the core speak the language of the UI.
  $effect(() => {
    void sendDialogTexts($t);
  });

  const name = $derived($document?.path?.split(/[\\/]/).at(-1) ?? $t("New project"));
</script>

<svelte:window onkeydown={keydown} />

<main>
  <header>
    <h1>Rezik</h1>
    <span class="name" data-test="title" data-dirty={String($document?.dirty ?? false)} data-revision={$document?.revision ?? 0}>
      {name}{$document?.dirty ? " *" : ""}
    </span>
    <button data-test="new" onclick={() => newProject()}>{$t("New")}</button>
    <button data-test="open" onclick={() => openProject()}>{$t("Open")}</button>
    <button data-test="save" onclick={() => saveProject()}>{$t("Save")}</button>
    <button data-test="save-as" onclick={() => saveProjectAs()}>{$t("Save as")}</button>
    <label class="open">
      {$t("Import")}
      <input type="file" accept=".svg,.png,.jpg,.jpeg,image/svg+xml,image/png,image/jpeg" data-test="file" onchange={chosen} />
    </label>
    <button data-test="undo" onclick={() => undo()} disabled={!$document?.canUndo}>{$t("Undo")}</button>
    <button data-test="redo" onclick={() => redo()} disabled={!$document?.canRedo}>{$t("Redo")}</button>
    <span class="spacer"></span>
    <button data-test="open-about" onclick={showAbout}>{$t("About")}</button>
    {$t("Language")}:
    <button onclick={() => locale.set("en")}>EN</button>
    <button onclick={() => locale.set("sk")}>SK</button>
  </header>

  {#if !$serverUp}
    <p class="banner" data-test="server-down">
      {$t($serverDown.text)}
      {#if $serverDown.detail !== null}<small class="detail">({$serverDown.detail})</small>{/if}
    </p>
  {/if}
  {#if $notice !== null}
    <p class="banner error" data-test="notice">
      {$t($notice)}
      {#if $noticeDetail !== null}<small class="detail" data-test="notice-detail">({$noticeDetail})</small>{/if}
      <button onclick={() => notice.set(null)}>{$t("Close")}</button>
    </p>
  {/if}

  <Toolbar />
  <div class="body">
    <Preview />
    <aside>
      <SelectionPanel />
      <NestPanel />
      <LayersPanel />
      <MachinePanel />
      <JobPanel />
    </aside>
  </div>
</main>

<dialog bind:this={aboutDialog} data-test="about" class="about">
  <h2>Rezik {aboutInfo?.version ?? ""}</h2>
  <p>{$t("Prepares jobs for a cutting plotter, a diode laser and a CNC mill, and sends them to the machine.")}</p>
  <p data-test="about-licence">{$t("Licence")}: {aboutInfo?.licence ?? ""}. {$t("The program comes with no warranty.")}</p>
  <p>{$t("The licences of the libraries it is built of are in the file THIRD-PARTY-LICENSES of the package.")}</p>
  <p><button data-test="about-close" onclick={() => aboutDialog.close()}>{$t("Close")}</button></p>
</dialog>

<style>
  .about {
    width: min(30rem, 90vw);
    border: 1px solid #999;
    border-radius: 6px;
    padding: 1rem 1.25rem;
  }
  .detail {
    opacity: 0.75;
  }

  /* The page itself never scrolls: only the panels at the side do. */
  :global(body) {
    margin: 0;
    overflow: hidden;
  }
  main {
    display: flex;
    flex-direction: column;
    height: 100vh;
    box-sizing: border-box;
    padding: 0.5rem;
    font-family: system-ui, sans-serif;
  }
  header {
    display: flex;
    align-items: center;
    gap: 0.5rem;
  }
  h1 {
    margin: 0 0.5rem 0 0;
    font-size: 1.3rem;
  }
  .name {
    margin-right: 0.75rem;
    color: #444;
  }
  .open {
    padding: 0.25rem 0.75rem;
    border: 1px solid #888;
    border-radius: 4px;
    cursor: pointer;
  }
  .open input {
    display: none;
  }
  .spacer {
    flex: 1;
  }
  .banner {
    margin: 0.5rem 0;
    padding: 0.4rem 0.6rem;
    background: #fff3cd;
  }
  .error {
    background: #fde8e8;
  }
  .body {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: 1fr 30rem;
    gap: 0.75rem;
    margin-top: 0.5rem;
  }
  aside {
    overflow-y: auto;
  }
</style>
