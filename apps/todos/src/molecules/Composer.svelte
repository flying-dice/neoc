<!-- @molecule Composer — a field something new is named in, with the button that adds it: the next todo of a list, or the next list -->
<script lang="ts">
  interface Props {
    /** What is typed so far. */
    draft: string
    /** What the field is for: its accessible name. */
    label: string
    /** The hint shown while it is empty: it says what to type, and is not the name. */
    hint: string
    /** What the button does, for a screen reader. */
    action: string
    /** The test id of the field; the button's is this with `-add` in place of `-input`. */
    testid: string
    /** How the one row is drawn: on the sidebar's grouped background, or on the plain pane. */
    variant?: 'insetGrouped' | 'inset'
    ondraft: (text: string) => void
    onadd: () => void
  }

  let { draft, label, hint, action, testid, variant = 'insetGrouped', ondraft, onadd }: Props = $props()
</script>

<form
  class="composer"
  onsubmit={(e) => {
    e.preventDefault()
    onadd()
  }}
>
  <ui-list {variant} {label}>
    <ui-section>
      <ui-row>
        <ui-text-field
          variant="bare"
          {label}
          placeholder={hint}
          enterkeyhint="done"
          autocomplete="off"
          value={draft}
          oninput={(e) => ondraft((e.currentTarget as unknown as { value: string }).value)}
          data-testid="{testid}-input"
        ></ui-text-field>
        <ui-button
          slot="trailing"
          type="submit"
          variant="plain"
          square
          hit
          label={action}
          title={action}
          disabled={draft.trim() === ''}
          data-testid="{testid}-add"
        >
          <ui-icon slot="icon" name="plus"></ui-icon>
        </ui-button>
      </ui-row>
    </ui-section>
  </ui-list>
</form>

<style>
  /* the section's own gap below it is the bar's padding here */
  .composer :global(ui-section) {
    margin-bottom: 0;
  }
</style>
