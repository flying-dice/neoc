<!-- @molecule Composer — a field something new is named in, with the button that adds it, and under the field what is wrong with the name when it cannot be had (the footer of its section, in red) -->
<script lang="ts">
  interface Props {
    /** What the field is for: its accessible name. */
    label: string
    /** What is typed so far. */
    draft: string
    /** The hint in the field while it is empty: what to type, not the name again. */
    placeholder: string
    /** What the button does, for a screen reader. */
    action: string
    /** The test id of the field; the button's is this with `-add` in place of `-input`. */
    testid: string
    /** What is wrong with what is typed: said under the field, which is marked. It is the `footer` of the element whose test id is the field's with `-problem` in place of `-input`. */
    problem?: string | null
    ondraft: (text: string) => void
    onadd: () => void
    /** Escape: the person gave up naming it. */
    oncancel?: () => void
  }

  let { draft, label, placeholder, action, testid, problem = null, ondraft, onadd, oncancel }: Props = $props()

  /** A kit field: the text it holds, and the promise that its input is drawn. */
  type Field = HTMLElement & { value: string; updateComplete: Promise<boolean> }
  let field = $state<Field>()

  // it is there because the person asked for it: the focus moves into it (the kit's field holds its input in a shadow tree)
  $effect(() => {
    void field?.updateComplete.then(() => field?.shadowRoot?.querySelector('input')?.focus())
  })
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<form
  class="composer"
  onsubmit={(e) => {
    e.preventDefault()
    onadd()
  }}
  onkeydown={(e) => {
    if (e.key !== 'Escape' || !oncancel) return
    e.preventDefault()
    oncancel()
  }}
>
  <ui-list variant="inset" label={label}>
    <ui-section footer={problem ?? ''} footer-tone="error" data-testid="{testid}-problem">
      <ui-row>
        <ui-text-field
          bind:this={field}
          variant="bare"
          {label}
          {placeholder}
          enterkeyhint="done"
          autocomplete="off"
          invalid={problem !== null}
          description={problem ?? undefined}
          value={draft}
          oninput={(e) => ondraft((e.currentTarget as unknown as { value: string }).value)}
          data-testid="{testid}-input"
        ></ui-text-field>
        <ui-button slot="trailing" type="submit" square shape="circle" hit label={action} disabled={draft.trim() === ''} data-testid="{testid}-add">
          <ui-icon slot="icon" name="plus"></ui-icon>
        </ui-button>
      </ui-row>
    </ui-section>
  </ui-list>
</form>

<style>
  .composer {
    margin: 0 -12px;
  }
  ui-text-field {
    display: block;
    flex: 1;
    min-width: 0;
  }
  ui-section {
    margin-bottom: 0;
  }
</style>
