<!-- A new text, or the text of an object that is changed. -->
<script lang="ts">
  import { document, fonts, loadFonts, saveText, textEdit, textOutline } from "../lib/app";
  import { t } from "../lib/i18n";
  import { formOf, invalidText, textOf, type TextEdit, type TextForm, type TextOutline } from "../lib/text";
  import Field from "./Field.svelte";

  const { edit }: { edit: TextEdit } = $props();
  // The panel is made anew for every text.
  // svelte-ignore state_referenced_locally
  let form = $state<TextForm>({ ...edit.form });
  const text = $derived(textOf(form));
  const bad = $derived(invalidText(text));
  const away = $derived($fonts !== null && !$fonts.includes(form.font));
  void loadFonts().then((first) => (form.font ||= first));

  /** The text as the core makes it, or why it does not. */
  let shown = $state.raw<TextOutline | string | null>(null);
  $effect(() => {
    const wanted = text;
    if (bad.length > 0 || $fonts === null || away) {
      shown = null;
      return;
    }
    // Not at every key: a long text whose letters overlap takes a while.
    const wait = setTimeout(() => {
      void textOutline(wanted).then((got) => {
        if (wanted === text) shown = got;
      });
    }, 150);
    return () => clearTimeout(wait);
  });
  const outline = $derived(typeof shown === "object" ? shown : null);
  const box = $derived.by(() => {
    if (outline === null) return "0 0 1 1";
    const [x0, y0, x1, y1] = outline.bounds;
    const edge = Math.max(x1 - x0, y1 - y0) * 0.03;
    return `${x0 - edge} ${y0 - edge} ${x1 - x0 + 2 * edge} ${y1 - y0 + 2 * edge}`;
  });

  // An undo took the object away.
  $effect(() => {
    if ("id" in edit && $document?.objects.get(edit.id)?.text == null) close();
  });
  const close = () => textEdit.set(null);

  function save(event: SubmitEvent) {
    event.preventDefault();
    if (outline !== null) void saveText(edit, text);
  }
</script>

<form data-test="text" onsubmit={save}>
  <section>
    <h2>{$t("id" in edit ? "Change the text" : "New text")}</h2>
    <Field label={$t("Text")}>
      <!-- svelte-ignore a11y_autofocus -->
      <textarea autofocus rows="3" data-test="text-content" spellcheck="false" bind:value={form.content}></textarea>
    </Field>
    <Field label={$t("Font")}>
      <select data-test="text-font" bind:value={form.font} disabled={$fonts === null}>
        {#if away || $fonts === null}<option value={form.font}>{form.font}</option>{/if}
        {#each $fonts ?? [] as font (font)}<option value={font}>{font}</option>{/each}
      </select>
    </Field>
    {#if $fonts?.length === 0}
      <p class="problem">{$t("This computer has no fonts.")}</p>
    {:else if away}
      <p class="problem" data-test="text-away">{$t("This computer does not have the font. The text is cut as it is; to change it, choose another font.")}</p>
    {/if}
    <div class="pairs">
      <Field label={$t("Height mm")} title={$t("Of a capital letter")}><input inputmode="decimal" data-test="text-height" class:bad={bad.includes("height")} bind:value={form.height} /></Field>
      <Field label={$t("Alignment")}>
        <select data-test="text-align" bind:value={form.align}>
          <option value="left">{$t("Left")}</option>
          <option value="center">{$t("Centre")}</option>
          <option value="right">{$t("Right")}</option>
        </select>
      </Field>
      <Field label={$t("Letters apart %")} title={$t("Added between the letters, in percent of the height. Less than 0 moves them closer, and those that touch are joined.")}>
        <input inputmode="decimal" data-test="text-spacing" class:bad={bad.includes("spacing")} bind:value={form.spacing} />
      </Field>
      <Field label={$t("Lines apart %")}><input inputmode="decimal" data-test="text-lines" class:bad={bad.includes("line_spacing")} bind:value={form.line_spacing} /></Field>
    </div>
    {#if outline !== null}
      <svg data-test="text-shown" viewBox={box} role="img" aria-label={text.content}><path d={outline.d} fill-rule="evenodd" /></svg>
      {#if outline.missing !== ""}<p class="problem" data-test="text-missing">{$t("The font does not have these letters:")} {outline.missing}</p>{/if}
    {:else if typeof shown === "string"}
      <p class="problem" data-test="text-problem">{shown}</p>
    {/if}
  </section>
  <div class="foot">
    <button type="button" data-test="text-cancel" onclick={close}>{$t("Cancel")}</button>
    <button class="primary" data-test="text-save" disabled={outline === null}>{$t("id" in edit ? "Change" : "Add")}</button>
  </div>
</form>

<style>
  form {
    display: flex;
    flex: 1;
    flex-direction: column;
  }
  section {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 10px;
    padding: 14px 16px;
  }
  textarea {
    width: 100%;
    resize: vertical;
  }
  .pairs {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }
  svg {
    width: 100%;
    max-height: 180px;
    fill: var(--ink);
  }
  .foot {
    position: sticky;
    bottom: 0;
    display: flex;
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
</style>
