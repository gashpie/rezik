<!-- Lays the parts out on a sheet or a roll. The solver works in the background, and the window stays usable. -->
<script lang="ts">
  import { cancelNesting, document, layOut, nesting, nestingOpen, nestingRun, selection, snapshot, usedLength } from "../lib/app";
  import { t } from "../lib/i18n";
  import { invalidNesting, leastGap, type Nesting, type NestingField, type Turn } from "../lib/nest";
  import { feedAxis } from "../lib/settings";

  const least = $derived(leastGap($document, $snapshot.settings.kind, $snapshot.settings.tools));
  const bad = $derived(invalidNesting($nesting, least));
  const along = $derived(feedAxis($snapshot.settings));
  const nothing = $derived($document === null || $document.objects.size === 0);

  const TURNS: [Turn, string][] = [["not", "Not at all"], ["half", "By 180°"], ["quarter", "By 90°"], ["freely", "Freely"]];

  let now = $state(Date.now());
  // The time runs only while something is laid out.
  $effect(() => {
    if ($nestingRun === null) return;
    now = Date.now();
    const timer = setInterval(() => (now = Date.now()), 200);
    return () => clearInterval(timer);
  });
  const elapsed = $derived($nestingRun === null ? 0 : (now - $nestingRun.started) / 1000);

  function set(patch: Partial<Nesting>) {
    nesting.update((current) => ({ ...current, ...patch }));
  }
</script>

{#snippet field(name: NestingField, label: string, placeholder = "")}
  <label>{label}
    <input
      type="number" min="0" step={name === "pieces" ? 1 : "any"} data-test="nest-{name}" class:bad={bad.includes(name)} {placeholder}
      value={$nesting[name]}
      onchange={(e) => {
        const value = e.currentTarget.valueAsNumber;
        // An empty length is a roll. What is no number at all is not empty.
        set({ [name]: name === "length" && Number.isNaN(value) && !e.currentTarget.validity.badInput ? null : value });
      }}
    />
  </label>
{/snippet}

<section>
  <details bind:open={$nestingOpen} data-test="nest">
    <summary>{$t("Lay out on the material")}</summary>
    <div class="fields">
      {#if along === "x"}
        {@render field("length", $t("Material along x mm"), $t("roll"))}
        {@render field("width", $t("Material along y mm"))}
      {:else}
        {@render field("width", $t("Material along x mm"))}
        {@render field("length", $t("Material along y mm"), $t("roll"))}
      {/if}
      {@render field("edge", $t("Free edge mm"))}
      {@render field("gap", $t("Gap between parts mm"))}
      {@render field("pieces", $t("Pieces of each part"))}
      {@render field("seconds", $t("Time to look for it s"))}
      <label>{$t("Parts may turn")}
        <select data-test="nest-turn" value={$nesting.turn} onchange={(e) => set({ turn: e.currentTarget.value as Turn })}>
          {#each TURNS as [turn, label] (turn)}<option value={turn}>{$t(label)}</option>{/each}
        </select>
      </label>
    </div>
    <label title={$t("For a text or a picture without an outline: otherwise every shape that lies in no other one is a part of its own")}>
      <input type="checkbox" data-test="nest-together" checked={$nesting.together} onchange={(e) => set({ together: e.currentTarget.checked })} />
      {$t("Keep everything together as one part")}
    </label>
    {#if bad.includes("gap") && least > 0}
      <p class="warn" data-test="nest-gap">{$t("The gap has to be at least the width of the widest tool that cuts around parts:")} {least} mm</p>
    {/if}
    <p class="muted">
      {$selection.length > 0 ? $t("The selected objects are laid out from the origin, the others stay where they are.") : $t("The whole drawing is laid out from the origin.")}
    </p>
    {#if $nestingRun === null}
      <button data-test="nest-start" disabled={bad.length > 0 || nothing} onclick={() => layOut()}>{$t("Lay out")}</button>
      {#if $usedLength !== null}<span data-test="nest-length">{$t("Length used")}: {$usedLength.toFixed(1)} mm</span>{/if}
    {:else}
      <progress max={$nestingRun.seconds} value={Math.min(elapsed, $nestingRun.seconds)}></progress>
      <span>{elapsed < $nestingRun.seconds ? `${Math.floor(elapsed)} / ${$nestingRun.seconds} s` : $t("Finishing")}</span>
      <button data-test="nest-cancel" onclick={cancelNesting}>{$t("Cancel")}</button>
    {/if}
  </details>
</section>

<style>
  section {
    margin-bottom: 0.75rem;
  }
  summary {
    cursor: pointer;
    font-weight: 600;
  }
  .fields {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0.3rem 1rem;
    margin: 0.4rem 0;
  }
  .fields label {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 0.5rem;
  }
  .fields input,
  .fields select {
    width: 5.5rem;
  }
  input.bad {
    outline: 2px solid var(--stop);
  }
  .muted {
    color: var(--muted);
    margin: 0.3rem 0;
    font-size: 0.9rem;
  }
  .warn {
    color: var(--stop);
    margin: 0.3rem 0;
  }
</style>
