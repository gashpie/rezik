<script lang="ts">
  import {
    askStart, buttons, cancelStart, confirmStart, confirming, cutPossible, outline, pause, prepareJob, prepared, resume,
    snapshot, stop,
  } from "../lib/app";
  import { t } from "../lib/i18n";

  const job = $derived($snapshot.job);
  const plotter = $derived($snapshot.settings.kind === "hpgl-plotter");
</script>

<section>
  <h2>{$t("Job")}</h2>
  {#if plotter}
    <p data-test="plotter-note">{$t("The job starts at the origin that is set on the panel of the plotter. Keep your hands away from the head.")}</p>
  {:else}
    <p>{$t("The head must stand where the cross in the picture is, and nobody may be near the laser without eye protection.")}</p>
  {/if}
  <p>
    <button data-test="prepare" onclick={prepareJob} disabled={!$buttons.canPrepare}>{$t("Prepare job")}</button>
    {#if $prepared}
      <span data-test="prepared" class="ok">{$t("Prepared")}</span>
    {:else if $cutPossible}
      <span class="muted">{$t("The job is not prepared.")}</span>
    {:else}
      <span class="muted">{$t("Switch on a layer with valid values.")}</span>
    {/if}
  </p>

  {#if $confirming}
    <div class="confirm" data-test="confirm-box">
      <p>{$t(plotter ? "Start cutting? The plotter will move." : "Start cutting? The laser will move and switch on.")}</p>
      <button data-test="confirm" class="danger" onclick={confirmStart} disabled={!$buttons.canStart}>
        {$t("Start cutting")}
      </button>
      <button data-test="cancel" onclick={cancelStart}>{$t("Cancel")}</button>
    </div>
  {:else}
    <p>
      <button
        data-test="outline" title={$t(plotter ? "Runs the head around the job with the tool up, to show where it will be" : "Runs the head around the job with the laser off, to show where it will be")}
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
    background: #fde8e8;
    border: 1px solid #d62728;
    padding: 0.5rem;
  }
  .danger {
    background: #d62728;
    color: white;
  }
  .stop:not(:disabled) {
    background: #d62728;
    color: white;
    font-weight: 700;
  }
  .ok {
    color: #1a7f37;
  }
  .bad {
    color: #d62728;
  }
  .muted {
    color: #666;
    font-size: 0.85rem;
  }
  progress {
    width: 12rem;
  }
</style>
