<!-- Moves the head with arrows by the chosen step. With `aim` the raised head of a plotter, a step at a time. -->
<script lang="ts">
  import { buttons, goToOrigin, jogStep, jogZ, nudgeHead, snapshot, startJog, stopJog } from "../lib/app";
  import { locale, t } from "../lib/i18n";
  import { JOG_STEPS, type Direction } from "../lib/jog";
  import { jogNeeds } from "../lib/next";
  import Icon from "./Icon.svelte";

  const { aim = false }: { aim?: boolean } = $props();
  const press = (direction: Direction) => (aim ? nudgeHead(direction) : startJog(direction));

  const ARROWS: [Direction, string][] = [["up", "Up"], ["left", "Left"], ["right", "Right"], ["down", "Down"]];
  const needs = $derived(aim ? null : jogNeeds($snapshot, $buttons));

  /** A press of a key is one step; the pointer is served by its own events and may hold. */
  function byKey(event: MouseEvent, direction: Direction) {
    if (event.detail !== 0) return;
    press(direction);
    stopJog();
  }
</script>

<div class="jog" data-test="jog">
  <div class="pad">
    {#each ARROWS as [direction, label] (direction)}
      <button
        data-test="jog-{direction}" style:grid-area={direction} title={aim ? $t("Move the head") : $t("Move the head; hold to keep moving")} aria-label={$t(label)}
        disabled={!(aim ? $buttons.canAim : $buttons.canJog)} onclick={(e) => byKey(e, direction)}
        onpointerdown={() => press(direction)} onpointerup={stopJog} onpointerleave={stopJog} onpointercancel={stopJog}
      ><Icon name={direction} size={22} /></button>
    {/each}
    {#if !aim}<button data-test="go-to-origin" style:grid-area="middle" title={$t("Go to origin")} aria-label={$t("Go to origin")} disabled={!$buttons.canGoToOrigin} onclick={goToOrigin}><Icon name="origin" size={22} /></button>{/if}
  </div>
  {#if $snapshot.abilities.z}
    <div class="z">
      <button data-test="jog-z-up" title={$t("Move the tool up by a step")} aria-label={$t("Move the tool up by a step")} disabled={!$buttons.canZ} onclick={() => jogZ(1)}><Icon name="up" size={22} /></button>
      <strong>Z</strong>
      <button data-test="jog-z-down" title={$t("Move the tool down by a step")} aria-label={$t("Move the tool down by a step")} disabled={!$buttons.canZ} onclick={() => jogZ(-1)}><Icon name="down" size={22} /></button>
    </div>
  {/if}
</div>
{#if needs !== null}<p class="muted" data-test="jog-needs">{$t(needs)}</p>{/if}
<div class="steps" role="radiogroup" aria-label={$t("Step mm")}>
  <span class="label" aria-hidden="true">{$t("Step mm")}</span>
  <div class="choice">
    {#each JOG_STEPS as step (step)}
      <label class:on={$jogStep === step}><input type="radio" name="jog-step" data-test="jog-step-{step}" value={step} bind:group={$jogStep} />{step.toLocaleString($locale)}</label>
    {/each}
  </div>
</div>

<style>
  .jog {
    display: flex;
    justify-content: center;
    gap: 28px;
  }
  .pad {
    display: grid;
    grid-template-areas: ". up ." "left middle right" ". down .";
    gap: 6px;
  }
  .z {
    display: grid;
    grid-template-rows: repeat(3, 1fr);
    gap: 6px;
    place-items: center;
  }
  .jog button {
    width: 44px;
    height: 44px;
    padding: 0;
    touch-action: none;
  }
  @media (max-height: 760px) {
    .jog button {
      width: 38px;
      height: 38px;
    }
  }
  .steps {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .label {
    color: var(--muted);
    font-family: var(--label);
    font-size: 13px;
  }
  .choice {
    display: flex;
    flex: 1;
    padding: 3px;
    border-radius: var(--radius);
    background: var(--ground);
  }
  .choice label {
    flex: 1;
    padding: 4px 0;
    border-radius: 3px;
    font-weight: 500;
    text-align: center;
    cursor: pointer;
  }
  .choice label:focus-within {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }
  input {
    position: absolute;
    opacity: 0;
    pointer-events: none;
  }
  .on {
    background: var(--accent);
    color: var(--on-accent);
  }
</style>
