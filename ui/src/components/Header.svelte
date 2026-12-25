<script lang="ts">
  import {
    buttons, disconnectPort, document, importDxf, importImage, importSvg, newProject, openProject, openRecent, recent, redo, saveProject, saveProjectAs, snapshot, undo,
  } from "../lib/app";
  import { textOfDxf } from "../lib/dxf";
  import { t } from "../lib/i18n";
  import { choose, chosen as chosenServer, elsewhere, nameOf, servers } from "../lib/servers";
  import { connectToServer } from "../lib/startup";
  import { chooseLook, dark } from "../lib/theme";
  import Icon from "./Icon.svelte";
  import Menu from "./Menu.svelte";

  const { onabout, onsettings, oncalibrate }: { onabout: () => void; onsettings: () => void; oncalibrate: () => void } = $props();

  async function chosen(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (file !== undefined) {
      // A drawing by its name or type; anything else is tried as an image, and the core says if it is not one.
      const drawing = file.type === "image/svg+xml" || file.name.toLowerCase().endsWith(".svg");
      if (drawing) await importSvg(await file.text());
      else if (file.name.toLowerCase().endsWith(".dxf")) await importDxf(textOfDxf(new Uint8Array(await file.arrayBuffer())));
      else await importImage(new Uint8Array(await file.arrayBuffer()));
    }
    input.value = "";
  }

  let picker: HTMLInputElement;
  const name = $derived($document?.path?.split(/[\\/]/).at(-1) ?? $t("New project"));
  const connected = $derived($snapshot.connection.type === "Connected");
</script>

<header>
  <h1>Rezik</h1>
  <Menu>
    {#snippet label()}{$t("File")}{/snippet}
    <button class="quiet" data-test="new" onclick={() => newProject()}>{$t("New")}</button>
    <button class="quiet" data-test="open" onclick={() => openProject()}>{$t("Open")}</button>
    <button class="quiet" data-test="save" onclick={() => saveProject()}>{$t("Save")}</button>
    <button class="quiet" data-test="save-as" onclick={() => saveProjectAs()}>{$t("Save as")}</button>
    {#if $recent.length > 0}
      <p>{$t("Last projects")}</p>
      {#each $recent as path (path)}
        <button class="quiet" data-test="recent" title={path} onclick={() => openRecent(path)}>{path.split(/[\\/]/).at(-1)}</button>
      {/each}
      <hr />
    {/if}
    <button class="quiet" data-test="open-about" onclick={onabout}>{$t("About")}</button>
  </Menu>
  <button class="quiet" onclick={() => picker.click()}>{$t("Import")}</button>
  <input
    bind:this={picker} hidden type="file" accept=".svg,.dxf,.png,.jpg,.jpeg,image/svg+xml,image/png,image/jpeg" data-test="file" onchange={chosen}
  />
  <button class="quiet icon" data-test="undo" title={$t("Undo")} aria-label={$t("Undo")} onclick={() => undo()} disabled={!$document?.canUndo}><Icon name="undo" /></button>
  <button class="quiet icon" data-test="redo" title={$t("Redo")} aria-label={$t("Redo")} onclick={() => redo()} disabled={!$document?.canRedo}><Icon name="redo" /></button>
  <span class="name" title={$document?.path ?? ""} data-test="title" data-dirty={String($document?.dirty ?? false)} data-revision={$document?.revision ?? 0}>
    {name}{$document?.dirty ? " *" : ""}
  </span>
  <Menu end>
    {#snippet label()}
      <span class="lamp" class:connected data-test="connection" data-state={$snapshot.connection.type}></span>{$snapshot.settings.name}, {$elsewhere ?? $t("this computer")}
    {/snippet}
    <!-- A job on this machine goes on without the window, so another computer may be chosen at any time. -->
    {#each $servers as server, index (server.address)}
      {#if index !== $chosenServer}
        <button class="quiet" title={server.address} onclick={() => { choose(index); void connectToServer(); }}>{$t("Go to")}: {index === 0 ? $t("this computer") : nameOf(server)}</button>
      {/if}
    {/each}
    <button class="quiet" data-test="open-calibration" onclick={oncalibrate}>{$t("Calibrate")}</button>
    <button class="quiet" data-test="disconnect" onclick={disconnectPort} disabled={!$buttons.canDisconnect}>{$t("Disconnect")}</button>
  </Menu>
  <button
    class="quiet icon" data-test="theme" title={$dark ? $t("Light look") : $t("Dark look")} aria-label={$dark ? $t("Light look") : $t("Dark look")}
    onclick={() => chooseLook($dark ? "light" : "dark")}
  ><Icon name={$dark ? "sun" : "moon"} /></button>
  <button class="quiet icon" data-test="open-settings" title={$t("Settings")} aria-label={$t("Settings")} onclick={onsettings}><Icon name="settings" /></button>
</header>

<style>
  header {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 8px 14px;
    border-bottom: 1px solid var(--line);
    background: var(--panel);
  }
  h1 {
    margin: 0 10px 0 0;
    font-size: 18px;
    font-weight: 600;
  }
  .name {
    flex: 1;
    min-width: 0;
    margin: 0 10px;
    overflow: hidden;
    color: var(--muted);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  p {
    margin: 8px 12px 2px;
    color: var(--muted);
    font-family: var(--label);
    font-size: 13px;
  }
  hr {
    width: 100%;
    margin: 6px 0;
    border: 0;
    border-top: 1px solid var(--line);
  }
  .lamp {
    width: 9px;
    height: 9px;
    border: 1px solid var(--muted);
    border-radius: 50%;
  }
  .connected {
    border-color: var(--good);
    background: var(--good);
  }
</style>
