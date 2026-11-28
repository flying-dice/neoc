<!-- @organism SkillForm — the form a skill is added or changed in, as a sheet: its name, its SKILL.md and its other files, with the way to delete it; Escape is Cancel, and its first field has the focus when it opens -->
<script lang="ts">
  import { onMount, tick } from 'svelte'
  import { blankFile, type SkillDraft } from '../lib/form'

  interface Props {
    form: SkillDraft
    /** Why the backend refused the form, shown over the fields. */
    failure?: string | null
    savable: boolean
    onsave: () => void
    /** Cancel, or Escape: the page leaves the form, or asks first when something was typed. */
    oncancel: () => void
    onremove: () => void
  }

  let { form = $bindable(), failure = null, savable, onsave, oncancel, onremove }: Props = $props()

  const valueOf = (e: Event): string => (e.currentTarget as unknown as { value: string }).value
  const adding = $derived(form.skill === null)

  // a file added takes the focus at its path, the one thing it needs
  let formEl: HTMLFormElement | undefined
  async function addFile(): Promise<void> {
    form.files.push(blankFile())
    await tick()
    const path = formEl?.querySelector<HTMLElement & { updateComplete: Promise<unknown> }>(`[data-testid="skills-form-file-${form.files.length - 1}-path"]`)
    await path?.updateComplete
    path?.shadowRoot?.querySelector('input')?.focus()
  }

  // a file deleted takes the row with the focus: it goes to Add File
  async function dropFile(key: number): Promise<void> {
    form.files = form.files.filter((f) => f.key !== key)
    await tick()
    formEl?.querySelector<HTMLElement & { focusRow(): void }>('[data-testid="skills-form-add-file"]')?.focusRow()
  }

  // the focus goes into the form when it opens: to its first field, once the kit has drawn it
  let name = $state<(HTMLElement & { updateComplete: Promise<unknown> }) | undefined>()
  onMount(async () => {
    await name?.updateComplete
    name?.shadowRoot?.querySelector('input')?.focus()
  })
</script>

<!-- Escape is Cancel while the focus is in the form (a modal's own Escape, the alert's or the sheet's, is not in it) -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<form
  bind:this={formEl}
  class="form"
  aria-label={adding ? 'New Skill' : 'Edit Skill'}
  data-testid="skills-form"
  onkeydown={(e) => {
    if (e.key === 'Escape' && !e.isComposing && !e.defaultPrevented) {
      e.preventDefault()
      oncancel()
    }
  }}
  onsubmit={(e) => {
    e.preventDefault()
    onsave()
  }}
>
  <header class="bar">
    <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <ui-button id="skills-cancel" variant="plain" bar hit onclick={oncancel} data-testid="skills-form-cancel">Cancel</ui-button>
    <h1>{adding ? 'New Skill' : form.skill?.name}</h1>
    <ui-button type="submit" variant="plain" bar confirm hit disabled={!savable} data-testid="skills-form-save">{adding ? 'Add' : 'Save'}</ui-button>
  </header>
  <div class="fields">
    {#if failure}
      <ui-banner tone="error" data-testid="skills-form-failure">{failure}</ui-banner>
    {/if}
    <ui-list variant="inset" label="The skill">
      <ui-section header="Skill" footer="The name of its folder where an agent is given it: letters, digits, ., _ and -.">
        <ui-row>
          <span class="key">Name</span>
          <ui-text-field
            bind:this={name}
            class="mono"
            label="Name"
            placeholder="review"
            maxlength={64}
            autocapitalize="off"
            autocomplete="off"
            variant="bare"
            value={form.name}
            oninput={(e: Event) => (form.name = valueOf(e))}
            data-testid="skills-form-name"
          ></ui-text-field>
        </ui-row>
      </ui-section>
      <ui-section header="Instructions" footer="The text of its SKILL.md.">
        <ui-row>
          <ui-text-area
            label="SKILL.md"
            placeholder={'---\nname: review\ndescription: When to use it.\n---'}
            rows={10}
            maxlength={200000}
            variant="bare"
            value={form.text}
            oninput={(e: Event) => (form.text = valueOf(e))}
            data-testid="skills-form-text"
          ></ui-text-area>
        </ui-row>
      </ui-section>
      {#each form.files as file, i (file.key)}
        <ui-section header="File" data-testid="skills-form-file-{i}">
          <ui-row>
            <span class="key">Path</span>
            <ui-text-field
              class="mono"
              label="File path"
              placeholder="scripts/check.sh"
              maxlength={500}
              autocapitalize="off"
              autocomplete="off"
              variant="bare"
              value={file.path}
              oninput={(e: Event) => (form.files[i]!.path = valueOf(e))}
              data-testid="skills-form-file-{i}-path"
            ></ui-text-field>
          </ui-row>
          <ui-row>
            <ui-text-area
              label="File text"
              rows={6}
              maxlength={200000}
              variant="bare"
              value={file.text}
              oninput={(e: Event) => (form.files[i]!.text = valueOf(e))}
              data-testid="skills-form-file-{i}-text"
            ></ui-text-area>
          </ui-row>
          <ui-row
            heading="Delete File"
            destructive
            tappable
            onpress={() => dropFile(file.key)}
            data-testid="skills-form-file-{i}-remove"
          ></ui-row>
        </ui-section>
      {/each}
      <ui-section footer="Other files of the skill, by their path in its folder.">
        <ui-row heading="Add File" action tappable onpress={addFile} data-testid="skills-form-add-file"></ui-row>
      </ui-section>
      {#if !adding}
        <ui-section footer="An agent given it before keeps its copy.">
          <ui-row heading="Delete Skill" destructive tappable onpress={onremove} data-testid="skills-form-remove"></ui-row>
        </ui-section>
      {/if}
    </ui-list>
  </div>
</form>

<style>
  .form {
    box-sizing: border-box;
    height: 100%;
    /* the top clears the window's grabber, which the shell draws over the frame */
    padding-top: 28px;
    display: flex;
    flex-direction: column;
  }
  .bar {
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    align-items: center;
    gap: 8px;
    /* a bar item draws 4px inside its box: 12 + 4 keeps its text 16 from the edge */
    padding: 0 12px 8px;
    border-bottom: 1px solid var(--separator);
  }
  .bar > ui-button:first-child {
    justify-self: start;
  }
  .bar > ui-button:last-child {
    justify-self: end;
  }
  h1 {
    margin: 0;
    min-width: 0;
    font: var(--type-headline);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .fields {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    --list-inset: 16px;
    padding: 16px 0;
    /* a field the focus scrolls into view keeps its ring inside the box */
    scroll-padding: 16px;
  }
  ui-banner {
    display: block;
    margin: 0 16px 12px;
  }
  ui-row {
    --row-gap: 12px;
  }
  .key {
    flex: none;
    width: 5.5em;
  }
  ui-text-field {
    flex: 1;
    min-width: 0;
  }
  /* a name and a path are machine values: the kit's input draws its own font, so the family goes on its part */
  .mono::part(input) {
    font-family: var(--font-mono);
  }
  ui-text-area {
    flex: 1;
    min-width: 0;
  }
  /* the text is Markdown and code: Subheadline in the mono family, as code is drawn elsewhere */
  ui-text-area::part(input) {
    font: var(--type-subheadline);
    letter-spacing: var(--tracking-subheadline);
    font-family: var(--font-mono);
  }
</style>
