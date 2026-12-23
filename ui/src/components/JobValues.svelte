<!-- The values of the next job, and what is known about it. A laser has none. -->
<script lang="ts">
  import { millJob, setMillJob, setWeeding, snapshot, weeding } from "../lib/app";
  import { t } from "../lib/i18n";
  import Field from "./Field.svelte";
  import MillFacts from "./MillFacts.svelte";

  const kind = $derived($snapshot.settings.kind);
</script>

{#if kind !== "grbl-laser"}
<section data-test="job">
  <h2>{$t("Job")}</h2>
  {#if kind === "hpgl-plotter"}
    <label class="check" title={$t("For the knife: a rectangle is cut around the shapes after them, so that the waste foil comes off easily")}>
      <input type="checkbox" data-test="weeding" checked={$weeding.on} onchange={(e) => setWeeding({ on: e.currentTarget.checked })} />
      {$t("Weeding frame")}
    </label>
    {#if $weeding.on}
      <Field label={$t("Margin mm")}>
        <input
          type="number" min="0" step="1" data-test="weeding-margin" class:bad={!($weeding.margin >= 0)} value={$weeding.margin}
          onchange={(e) => setWeeding({ margin: e.currentTarget.valueAsNumber })}
        />
      </Field>
      <label class="check" title={$t("Straight cuts across the frame wherever one crosses no shape")}>
        <input type="checkbox" data-test="weeding-divide" checked={$weeding.divide} onchange={(e) => setWeeding({ divide: e.currentTarget.checked })} />
        {$t("Dividing lines")}
      </label>
    {/if}
  {:else if kind === "grbl-mill"}
    <div class="row">
      <Field label={$t("Thickness mm")} title={$t("Of the material, for the warnings")}>
        <input
          type="number" min="0.1" step="0.5" data-test="thickness" class:bad={!($millJob.thickness > 0)} value={$millJob.thickness}
          onchange={(e) => setMillJob({ thickness: e.currentTarget.valueAsNumber })}
        />
      </Field>
      <Field label={$t("Safe height mm")} title={$t("Above the top of the material, at which the tool moves over it")}>
        <input
          type="number" min="1" step="1" data-test="safe-z" class:bad={!($millJob.safe_z > 0)} value={$millJob.safe_z}
          onchange={(e) => setMillJob({ safe_z: e.currentTarget.valueAsNumber })}
        />
      </Field>
    </div>
    <MillFacts />
  {/if}
</section>
{/if}

<style>
  section {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
</style>
