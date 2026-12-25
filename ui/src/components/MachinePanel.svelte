<!-- The machine and its job: what is wrong, what can be done in the state that it is in, and the button for what comes next. -->
<script lang="ts">
  import { askHome, buttons, cancelHome, confirmHome, confirmingHome, serverDown, serverUp, snapshot, unlock } from "../lib/app";
  import { alarmText } from "../lib/alarms";
  import { faultText } from "../lib/faults";
  import { locale, t } from "../lib/i18n";
  import { jogNeeds } from "../lib/next";
  import { duration } from "../lib/status";
  import Adjust from "./Adjust.svelte";
  import ConnectPanel from "./ConnectPanel.svelte";
  import GoOn from "./GoOn.svelte";
  import JobValues from "./JobValues.svelte";
  import JogPad from "./JogPad.svelte";
  import MainButton from "./MainButton.svelte";
  import Steps from "./Steps.svelte";

  const { connection, job, time, abilities: able, settings, alarm } = $derived($snapshot);
  const connected = $derived($serverUp && connection.type === "Connected");
  const tool = $derived(job.type === "ToolChange" ? settings.tools.find(({ number }) => number === job.tool) : undefined);
  // By the time and not by the lines, of which some take long and some nothing.
  const done = $derived(time !== null ? time.worked / Math.max(1, time.worked + time.left) : job.type === "Running" ? job.acked / Math.max(1, job.total) : 0);
</script>

{#snippet took(text: string)}
  {#if time !== null}
    <p data-test="took" data-seconds={time.worked}>{$t(text)} <strong>{duration(time.worked)}</strong>{#if time.waited > 0}, {$t("and it stood")} {duration(time.waited)}{/if}.</p>
  {/if}
{/snippet}

<!-- One element that is always there says the state of the job. -->
<div class="panel" data-test="job-state" data-state={job.type} data-lines={job.type === "Loaded" ? job.lines : undefined}>
  {#if !$serverUp}
    <section class="wrong" role="alert" data-test="server-down">
      <h2>{$t("No server")}</h2>
      <p>{$t($serverDown.text)}</p>
      {#if $serverDown.detail !== null}<p class="muted">{$serverDown.detail}</p>{/if}
    </section>
  {:else if connection.type === "Lost"}
    <section class="wrong" role="alert">
      <h2>{$t("The machine is lost")}</h2>
      <p data-test="lost-reason">{$t(faultText(connection.fault) ?? connection.reason)}</p>
      {#if settings.kind === "grbl-mill"}<p>{$t("The spindle may still turn: switch it off at the machine.")}</p>{/if}
      {#if faultText(connection.fault) !== null}
        <details><summary>{$t("Details")}</summary><p data-test="lost-detail">{connection.reason}</p></details>
      {/if}
    </section>
  {:else if alarm !== null || $buttons.canUnlock}
    <section class="wrong" role="alert">
      <h2>{alarm === null ? $t("The machine is locked") : `${$t("Alarm")} ${alarm}`}</h2>
      {#if alarm !== null}<p data-test="alarm" data-code={alarm}>{$t(alarmText(alarm))}</p>{/if}
      {#if $buttons.canUnlock}<button data-test="unlock" onclick={unlock}>{$t("Unlock")}</button>{/if}
    </section>
  {/if}

  {#if job.type === "Failed" && connection.type !== "Lost"}
    <section class="wrong" role="alert"><h2>{$t("The job failed")}</h2><p>{job.reason}</p></section>
  {:else if job.type === "Stopped" && connected}
    <section class="note"><h2>{$t("The job was stopped")}</h2><p>{$t("Start does it again from its beginning.")}</p>{@render took("It ran for")}</section>
  {:else if job.type === "Finished" && connected}
    <section class="done"><h2>{$t("The job is finished")}</h2>{@render took("It took")}</section>
  {:else if job.type === "ToolChange"}
    <section class="note" role="alert" data-test="tool-change" data-tool={job.tool}>
      <h2>{$t("Change the tool")}</h2>
      <p>{$t("Put in the tool")} <strong>{job.tool}{tool === undefined ? "" : `, ${tool.name}`}</strong> {$t("and set its zero of Z.")}</p>
      <p>{$t("Next is the part")} {job.next} / {job.parts}.</p>
      {#if time !== null}<p>{$t("The rest takes about")} {duration(time.left)}.</p>{/if}
    </section>
  {/if}

  {#if $snapshot.broken !== null && job.type !== "Running" && job.type !== "ToolChange"}
    <GoOn broken={$snapshot.broken} />
  {/if}

  {#if !connected}
    <ConnectPanel />
    <JobValues />
  {:else if job.type === "Running"}
    <section>
      <div class="head"><h2>{job.paused ? $t("Paused") : $t("Progress")}</h2><span>{Math.floor(100 * done)} %</span></div>
      <progress max={1} value={done} aria-label={$t("Progress")}></progress>
      {#if time !== null}
        <div class="head"><span>{$t("Time left")}</span><strong class="left" data-test="time-left" data-seconds={time.left}>{duration(time.left)}</strong></div>
        <div class="head muted"><span>{$t("Running for")}</span><span>{duration(time.worked)}</span></div>
      {/if}
      <Adjust />
      {#if able.jog}<p class="muted" data-test="jog-needs">{$t(jogNeeds($snapshot, $buttons) ?? "")}</p>{/if}
    </section>
  {:else}
    {#if able.jog}
      <section>
        <h2 class="obvious">{$t("Machine")}</h2>
        <JogPad />
        {#if $snapshot.homing_allowed}
          {#if $confirmingHome}
            <p>{$t("Home the machine? It will move to its limit switches.")}</p>
            <div class="row">
              <button data-test="cancel-home" onclick={cancelHome}>{$t("Cancel")}</button>
              <button data-test="confirm-home" class="go" onclick={confirmHome} disabled={!$buttons.canHome}>{$t("Home")}</button>
            </div>
          {:else}
            <button data-test="home" onclick={askHome} disabled={!$buttons.canHome}>{$t("Home")}</button>
          {/if}
        {/if}
      </section>
    {:else}
      <section data-test="panel-note">
        <h2>{$t("On the panel of the plotter")}</h2>
        {#if settings.speed_control}
          <p>{$t("Set the origin there.")} {$t("Rezik cannot read it from the plotter, so check it yourself.")}</p>
        {:else}
          <p>{$t("Set the origin there, and the speed")} <strong>{settings.speed.toLocaleString($locale)} mm/s</strong>. {$t("Rezik cannot read them from the plotter, so check them yourself.")}</p>
        {/if}
      </section>
    {/if}
    <section>
      {#if job.type !== "ToolChange"}<h2>{$t("Before the start")}</h2>{/if}
      <Steps changing={job.type === "ToolChange"} />
    </section>
    {#if job.type !== "ToolChange"}<JobValues />{/if}
  {/if}
  <MainButton />
</div>

<style>
  .panel {
    display: flex;
    flex: 1 0 auto;
    flex-direction: column;
  }
  .panel > :global(section) {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 14px 16px;
    border-bottom: 1px solid var(--line);
  }
  .panel > :global(section:nth-last-child(2)) {
    border-bottom: 0;
  }
  @media (max-height: 760px) {
    .panel > :global(section) {
      gap: 8px;
      padding: 10px 16px;
    }
    .obvious {
      display: none;
    }
  }
  .panel p {
    margin: 0;
    overflow-wrap: anywhere;
  }
  .wrong {
    background: var(--error);
  }
  .note {
    background: var(--notice);
  }
  .wrong,
  .note,
  .done {
    gap: 6px;
  }
  .done h2 {
    color: var(--good);
  }
  .wrong button {
    align-self: flex-start;
  }
  summary {
    cursor: pointer;
  }
  .head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
  }
  .left {
    font-size: 22px;
    font-variant-numeric: tabular-nums;
  }
  progress {
    width: 100%;
    height: 10px;
    overflow: hidden;
    border: 0;
    border-radius: 5px;
    background: var(--ground);
    appearance: none;
  }
  progress::-webkit-progress-bar {
    background: var(--ground);
  }
  progress::-webkit-progress-value {
    background: var(--accent);
  }
  .row button {
    flex: 1;
  }
</style>
