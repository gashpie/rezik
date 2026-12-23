<script lang="ts">
  import {
    askStart, buttons, cancelStart, confirmStart, confirming, continueJob, cutPossible, millJob, millWarningsShown, outline, pause, prepareJob,
    prepared, resume, setMillJob, setWeeding, shownMillPreview, snapshot, stop, weeding,
  } from "../lib/app";
  import { t } from "../lib/i18n";
  import Elsewhere from "./Elsewhere.svelte";

  const job = $derived($snapshot.job);
  const plotter = $derived($snapshot.settings.kind === "hpgl-plotter");
  const mill = $derived($snapshot.settings.kind === "grbl-mill");
  /** The name of a tool of the mill, by its number. */
  function toolName(number: number): string {
    const tool = $snapshot.settings.tools.find((tool) => tool.number === number);
    return tool === undefined ? `${number}` : `${number} (${tool.name})`;
  }
</script>

<section>
  <h2>{$t("Job")}</h2>
  {#if plotter}
    <p data-test="plotter-note">{$t("The job starts at the origin that is set on the panel of the plotter. Keep your hands away from the head.")}</p>
    <p class="frame" title={$t("For the knife: a rectangle is cut around the shapes after them, so that the waste foil comes off easily")}>
      <label>
        <input type="checkbox" data-test="weeding" checked={$weeding.on} onchange={(e) => setWeeding({ on: e.currentTarget.checked })} />
        {$t("Weeding frame")}
      </label>
      {#if $weeding.on}
        <label>{$t("Margin mm")}
          <input
            type="number" min="0" step="1" data-test="weeding-margin" value={$weeding.margin}
            onchange={(e) => setWeeding({ margin: e.currentTarget.valueAsNumber })}
          />
        </label>
        <label title={$t("Straight cuts across the frame wherever one crosses no shape")}>
          <input type="checkbox" data-test="weeding-divide" checked={$weeding.divide} onchange={(e) => setWeeding({ divide: e.currentTarget.checked })} />
          {$t("Dividing lines")}
        </label>
      {/if}
    </p>
  {:else if mill}
    <p>{$t("The tool must stand where the cross in the picture is, with its zero of Z set. Wear eye protection and keep your hands away from the spindle.")}</p>
    <p class="frame">
      <label title={$t("Of the material, for the warnings")}>{$t("Thickness mm")}
        <input
          type="number" min="0.1" step="0.5" data-test="thickness" value={$millJob.thickness}
          onchange={(e) => setMillJob({ thickness: e.currentTarget.valueAsNumber })}
        />
      </label>
      <label title={$t("Above the top of the material, at which the tool moves over it")}>{$t("Safe height mm")}
        <input
          type="number" min="1" step="1" data-test="safe-z" value={$millJob.safe_z}
          onchange={(e) => setMillJob({ safe_z: e.currentTarget.valueAsNumber })}
        />
      </label>
    </p>
  {:else}
    <p>{$t("The head must stand where the cross in the picture is, and nobody may be near the laser without eye protection.")}</p>
  {/if}
  <p>
    <button data-test="prepare" onclick={prepareJob} disabled={!$buttons.canPrepare}>{$t("Prepare job")}</button>
    {#if $prepared}
      <span data-test="prepared" class="ok">{$t("Prepared")}</span>
      {#if $shownMillPreview !== null}
        <span data-test="estimate" title={$t("Without the changes of the tool")}>
          · {$t("about")} {Math.max(1, Math.round($shownMillPreview.seconds / 60))} min
        </span>
        {#if $shownMillPreview.first_tool !== null}
          <span data-test="first-tool">· {$t("starts with the tool")} {toolName($shownMillPreview.first_tool)}</span>
        {/if}
      {/if}
    {:else if $cutPossible}
      <span class="muted">{$t("The job is not prepared.")}</span>
    {:else}
      <span class="muted">{$t("Switch on a layer with valid values.")}</span>
    {/if}
  </p>

  {#each $millWarningsShown as warning (warning.text)}
    <p class="warning" data-test="mill-warning">⚠ {$t(warning.text)}: {warning.layers.join(", ")}</p>
  {/each}

  {#if $confirming !== null}
    <div class="confirm" data-test="confirm-box">
      <Elsewhere />
      <p>{$t($confirming !== "Start" ? "Go on with the job? The machine will move." : plotter ? "Start cutting? The plotter will move." : mill ? "Start milling? The spindle will start and the mill will move." : "Start cutting? The laser will move and switch on.")}</p>
      <button data-test="confirm" class="danger" onclick={confirmStart}>
        {$t($confirming === "Start" ? "Start cutting" : "Continue")}
      </button>
      <button data-test="cancel" onclick={cancelStart}>{$t("Cancel")}</button>
      <!-- A paused job can be stopped also while the question waits. -->
      <button data-test="stop" class="stop" onclick={stop} disabled={!$buttons.canStop}>{$t("Stop")}</button>
    </div>
  {:else}
    <p>
      <button
        data-test="outline"
        title={$t(
          plotter
            ? "Runs the head around the job with the tool up, to show where it will be"
            : mill
              ? "Runs the tool around the job at the safe height with the spindle off, to show where it will be"
              : "Runs the head around the job with the laser off, to show where it will be",
        )}
        onclick={outline} disabled={!$buttons.canStart}
      >{$t("Outline")}</button>
      <button data-test="start" onclick={askStart} disabled={!$buttons.canStart}>{$t("Start")}</button>
      <button data-test="pause" onclick={pause} disabled={!$buttons.canPause}>{$t("Pause")}</button>
      <button data-test="resume" onclick={resume} disabled={!$buttons.canResume}>{$t("Resume")}</button>
      <button data-test="stop" class="stop" onclick={stop} disabled={!$buttons.canStop}>{$t("Stop")}</button>
    </p>
    {#if plotter && job.type === "Running"}
      <p class="muted" data-test="stop-note">{$t("Stop and Pause end the sending. The plotter still finishes the moves that it has already got.")}</p>
    {/if}
    {#if $buttons.startNeeds !== null}
      <p class="muted" data-test="start-needs">{$t($buttons.startNeeds)}</p>
    {/if}
  {/if}

  <p data-test="job-state" data-state={job.type}>
    {#if job.type === "Running"}
      <progress max={job.total} value={job.acked}></progress>
      {job.acked} / {job.total}
      {#if job.paused}<strong>{$t("Paused")}</strong>{/if}
    {:else if job.type === "ToolChange"}
      <span data-test="tool-change">
        <strong>{$t("Change the tool")}</strong> ({$t("part")} {job.next} / {job.parts}):
        {$t("put in the tool")} {toolName(job.tool)}, {$t("then set its zero of Z.")}
      </span>
      <button data-test="continue" onclick={continueJob} disabled={!$buttons.canContinue}>{$t("Continue")}</button>
    {:else if job.type === "Loaded"}
      {$t("Loaded")}: {job.lines} {$t("lines")}
    {:else if job.type === "Finished"}
      <strong class="ok">{$t("Finished")}</strong>
    {:else if job.type === "Stopped"}
      <strong>{$t("Stopped")}</strong>
    {:else if job.type === "Failed"}
      <!-- A job that failed because the machine is gone: the panel of the machine explains it. -->
      <strong class="bad">{$t("Failed")}</strong>: {$snapshot.connection.type === "Lost" ? $t("The machine is lost") : job.reason}
    {/if}
  </p>
</section>

<style>
  .confirm {
    background: var(--error);
    border: 1px solid var(--stop);
    padding: 0.5rem;
  }
  .danger {
    background: var(--stop);
    color: var(--on-accent);
  }
  .stop:not(:disabled) {
    background: var(--stop);
    color: var(--on-accent);
    font-weight: 700;
  }
  .ok {
    color: var(--go);
  }
  .warning {
    color: var(--stop);
    font-size: 0.85rem;
  }
  .bad {
    color: var(--stop);
  }
  .muted {
    color: var(--muted);
    font-size: 0.85rem;
  }
  progress {
    width: 12rem;
  }
</style>
