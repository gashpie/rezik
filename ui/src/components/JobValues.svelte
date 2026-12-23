<!-- The values of the next job, and what is known about the one that is prepared. -->
<script lang="ts">
  import { buttons, millJob, millWarningsShown, prepared, prepareJob, setMillJob, setWeeding, shownMillPreview, snapshot, weeding } from "../lib/app";
  import { t } from "../lib/i18n";
  import Field from "./Field.svelte";

  const kind = $derived($snapshot.settings.kind);
  const connected = $derived($snapshot.connection.type === "Connected");
  const first = $derived($snapshot.settings.tools.find((tool) => tool.number === $shownMillPreview?.first_tool));
</script>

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
  {/if}
  {#each $millWarningsShown as warning (warning.text)}
    <p class="problem" data-test="mill-warning">{$t(warning.text)}: {warning.layers.join(", ")}</p>
  {/each}
  {#if $prepared}
    <p class="muted" data-test="prepared">{$t("The job is prepared.")}
      {#if $shownMillPreview !== null}
        <span data-test="estimate" title={$t("Without the changes of the tool")}>{$t("It takes about")} {Math.max(1, Math.round($shownMillPreview.seconds / 60))} min.</span>
        {#if first !== undefined}<span data-test="first-tool" data-tool={first.number}>{$t("It starts with the tool")} {first.number}, {first.name}.</span>{/if}
      {/if}
    </p>
  {:else if !connected}
    <!-- With a machine connected this is the main button. -->
    <button data-test="prepare" onclick={prepareJob} disabled={!$buttons.canPrepare}>{$t("Prepare job")}</button>
  {/if}
</section>

<style>
  section {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
</style>
