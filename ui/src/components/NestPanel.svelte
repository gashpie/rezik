<!-- Lays the parts out on a sheet or a roll. The solver works in the background, and the window stays usable. -->
<script lang="ts">
  import { cancelNesting, document, layOut, nesting, nestingOpen, nestingRun, selection, snapshot, usedSize } from "../lib/app";
  import { locale, t } from "../lib/i18n";
  import { invalidNesting, leastGap, type Goal, type Nesting, type NestingField, type Turn } from "../lib/nest";
  import { feedAxis } from "../lib/settings";
  import Field from "./Field.svelte";

  const least = $derived(leastGap($document, $snapshot.settings.kind, $snapshot.settings.tools));
  const bad = $derived(invalidNesting($nesting, least));
  const along = $derived(feedAxis($snapshot.settings));
  const nothing = $derived($document === null || $document.objects.size === 0);

  const TURNS: [Turn, string][] = [["not", "Not at all"], ["half", "By 180°"], ["quarter", "By 90°"], ["freely", "Freely"]];

  const GOALS: [Goal, string][] = [["area", "Smallest area"], ["length", "Shortest length"]];
  const mm = (value: number) => value.toLocaleString($locale, { minimumFractionDigits: 1, maximumFractionDigits: 1 });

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
  <Field {label}>
    <input
      type="number" min="0" step={name === "pieces" ? 1 : "any"} data-test="nest-{name}" class:bad={bad.includes(name)} {placeholder}
      value={$nesting[name]}
      onchange={(e) => {
        const value = e.currentTarget.valueAsNumber;
        // An empty length is a roll. What is no number at all is not empty.
        set({ [name]: name === "length" && Number.isNaN(value) && !e.currentTarget.validity.badInput ? null : value });
      }}
    />
  </Field>
{/snippet}

<section class="nest" data-test="nest">
  <h2>{$t("Lay out on the material")}</h2>
  <div class="pairs">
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
  </div>
  {#if least > 0}
    <p class={bad.includes("gap") ? "problem" : "muted"} data-test="nest-gap">{$t("The gap has to be at least the width of the widest tool that cuts around parts:")} {least.toLocaleString($locale)} mm</p>
  {/if}
  <Field label={$t("Parts may turn")}>
    <select data-test="nest-turn" value={$nesting.turn} onchange={(e) => set({ turn: e.currentTarget.value as Turn })}>
      {#each TURNS as [turn, label] (turn)}<option value={turn}>{$t(label)}</option>{/each}
    </select>
  </Field>
  <Field label={$t("Look for")} title={$t("The smallest area leaves the most of a sheet for later. The shortest length is for a roll that is cut off behind the parts")}>
    <select data-test="nest-goal" value={$nesting.goal} onchange={(e) => set({ goal: e.currentTarget.value as Goal })}>
      {#each GOALS as [goal, label] (goal)}<option value={goal}>{$t(label)}</option>{/each}
    </select>
  </Field>
  <label class="check" title={$t("For a text or a picture without an outline: otherwise every shape that lies in no other one is a part of its own")}>
    <input type="checkbox" data-test="nest-together" checked={$nesting.together} onchange={(e) => set({ together: e.currentTarget.checked })} />
    {$t("Keep everything together as one part")}
  </label>
  <p class="muted">
    {$selection.length > 0 ? $t("The selected objects are laid out from the origin, with the holes and the engraving inside them. The others stay where they are.") : $t("The whole drawing is laid out from the origin.")}
  </p>
</section>
<div class="foot">
  {#if $nestingRun === null}
    {#if $usedSize !== null}
      <p class="used" data-test="nest-length">{$t("Material used")} <strong>{mm($usedSize[0])} × {mm($usedSize[1])} mm</strong></p>
    {/if}
    <button onclick={() => nestingOpen.set(false)}>{$t("Close")}</button>
    <button class="primary" data-test="nest-start" disabled={bad.length > 0 || nothing} onclick={() => layOut()}>{$t("Lay out")}</button>
  {:else}
    <p class="used">
      <progress max={$nestingRun.seconds} value={Math.min(elapsed, $nestingRun.seconds)}></progress>
      {elapsed < $nestingRun.seconds ? `${Math.floor(elapsed)} / ${$nestingRun.seconds} s` : $t("Finishing")}
    </p>
    <button data-test="nest-cancel" onclick={cancelNesting}>{$t("Cancel")}</button>
  {/if}
</div>

<style>
  .nest {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 10px;
  }
  .pairs {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }
  .foot {
    position: sticky;
    bottom: 0;
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    padding: 12px 16px;
    border-top: 1px solid var(--line);
    background: var(--panel);
  }
  .foot button {
    flex: 1;
    min-height: 44px;
    font-size: 15px;
    font-weight: 600;
  }
  .used {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    width: 100%;
    margin: 0;
  }
  progress {
    flex: 1;
    accent-color: var(--accent);
  }
</style>
