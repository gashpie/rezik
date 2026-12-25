<!-- What of the drawing is cut and where, the values of the next job, and what is known about it. -->
<script lang="ts">
  import { jobCount, jobScope, millJob, printMarks, setJobScope, setMillJob, setWeeding, snapshot, weeding } from "../lib/app";
  import { t } from "../lib/i18n";
  import Field from "./Field.svelte";
  import MillFacts from "./MillFacts.svelte";
  import PrintMarks from "./PrintMarks.svelte";

  const kind = $derived($snapshot.settings.kind);
</script>

<section data-test="job">
  <h2>{$t("Job")}</h2>
  <label class="check" title={$t("Of the selected objects those are cut whose layer is on. The others are grey on the drawing")}>
    <input type="checkbox" data-test="only-selected" checked={$jobScope.only} onchange={(e) => setJobScope({ only: e.currentTarget.checked })} />
    {$t("Only the selected objects")}
  </label>
  {#if $jobScope.only}<p class="muted" data-test="job-count">{$t("Selected for the job:")} {$jobCount.cut} / {$jobCount.all}</p>{/if}
  {#if $printMarks === null}
    <Field label={$t("At the origin of the machine lies")} title={$t("The cross on the drawing shows the place. A mill and a lead-in of the laser reach a little past the corner")}>
      <select data-test="job-start" value={$jobScope.corner ? "corner" : "origin"} onchange={(e) => setJobScope({ corner: e.currentTarget.value === "corner" })}>
        <option value="origin">{$t("the origin of the drawing")}</option>
        <option value="corner">{$t("the corner of what is cut")}</option>
      </select>
    </Field>
  {/if}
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
    <PrintMarks />
  {:else if kind === "grbl-mill"}
    <Field label={$t("Safe height mm")} title={$t("Above the top of the material, at which the tool moves over it")}>
      <input
        type="number" min="1" step="1" data-test="safe-z" class:bad={!($millJob.safe_z > 0)} value={$millJob.safe_z}
        onchange={(e) => setMillJob({ safe_z: e.currentTarget.valueAsNumber })}
      />
    </Field>
    <MillFacts />
  {/if}
</section>

<style>
  section {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  p {
    margin: 0;
  }
</style>
