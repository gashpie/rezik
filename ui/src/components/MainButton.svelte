<!-- The one button that takes the job a step further, and in its place the question before the machine moves. -->
<script lang="ts">
  import {
    askStart, buttons, cancelStart, confirming, confirmReady, confirmStart, connectPort, continueJob, pause, prepared, prepareJob, resume, selectedPort, snapshot,
  } from "../lib/app";
  import { t } from "../lib/i18n";
  import { nextStep, type Step } from "../lib/next";
  import Elsewhere from "./Elsewhere.svelte";

  const next = $derived(nextStep($snapshot, $buttons, $prepared, $selectedPort));
  const kind = $derived($snapshot.settings.kind);
  const plotter = $derived(kind === "hpgl-plotter");
  const mill = $derived(kind === "grbl-mill");

  const STEPS: Record<Step, [string, string, () => unknown]> = {
    connect: ["Connect", "primary", connectPort],
    prepare: ["Prepare job", "primary", prepareJob],
    start: ["Start", "go", askStart],
    pause: ["Pause", "", pause],
    resume: ["Resume", "go", resume],
    continue: ["Continue", "go", continueJob],
  };
  const [label, look, act] = $derived(STEPS[next.step]);
  const run = $derived(mill ? "Start milling" : "Start cutting");
</script>

{#if $confirming !== null}
  <div class="foot confirm" role="alertdialog" aria-labelledby="question" aria-describedby="danger" data-test="confirm-box">
    <h2 id="question">{$t($confirming !== "Start" ? "Go on with the job?" : mill ? "Start milling?" : "Start cutting?")}</h2>
    <p id="danger">{$t(plotter
      ? "The plotter moves. Keep your hands away from the head."
      : mill
        ? "The spindle starts and the mill moves. Wear eye protection and keep your hands away from the spindle."
        : "The laser moves and switches on. Nobody may be near it without eye protection.")}</p>
    <Elsewhere />
    <div class="answers">
      <!-- svelte-ignore a11y_autofocus -->
      <button autofocus data-test="cancel" onclick={cancelStart}>{$t("Cancel")}</button>
      <button class="go" data-test="confirm" onclick={confirmStart} disabled={!$confirmReady}>{$t($confirming === "Start" ? run : "Continue")}</button>
    </div>
  </div>
{:else}
  <div class="foot">
    {#if next.needs !== null}
      <p class="muted" data-test={next.step === "start" ? "start-needs" : "needs"}>{$t(next.needs)}</p>
    {:else if next.step === "pause"}
      <p class="muted" data-test="stop-note">{$t(plotter
        ? "Stop and Pause end the sending. The plotter still finishes the moves that it has already got."
        : "Pause holds the movement and the job can go on. Stop ends the job.")}</p>
    {/if}
    <button class="main {look}" data-test={next.step} onclick={() => act()} disabled={!next.enabled}>{$t(label)}</button>
  </div>
{/if}

<style>
  .foot {
    position: sticky;
    bottom: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
    margin-top: auto;
    padding: 12px 16px;
    border-top: 1px solid var(--line);
    background: var(--panel);
  }
  .main {
    height: 52px;
    font-size: 19px;
    font-weight: 600;
  }
  .confirm {
    background: var(--notice);
  }
  .confirm h2 {
    font-size: 18px;
  }
  .confirm p,
  .confirm :global(p) {
    margin: 0;
  }
  .answers {
    display: flex;
    gap: 10px;
  }
  .answers button {
    flex: 1;
    min-height: 48px;
    font-size: 16px;
    font-weight: 600;
  }
  .answers .go {
    flex: 1.7;
  }
</style>
