<!-- @molecule Composer — a field something new is named in, with the button that adds it, and under it what is wrong with the name: the next folder -->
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
    /** What is wrong with what is typed; nothing can be added while there is something. */
    problem?: string | null
    /** The test id of the field; the button's is this with `-add` in place of `-input`, the problem's (the footer of its section) with `-problem`. */
    testid: string
    ondraft: (text: string) => void
    onadd: () => void
  }

  let { draft, label, hint, action, problem = null, testid, ondraft, onadd }: Props = $props()
</script>

<form
  class="composer"
  onsubmit={(e) => {
    e.preventDefault()
    if (!problem) onadd()
  }}
>
  <!-- said where the mistake was made, as the section's footer, and gone the moment the name is right -->
  <ui-list {label}>
    <ui-section footer={problem ?? undefined} footer-tone={problem ? 'error' : 'note'} data-testid="{testid}-problem">
      <ui-row>
        <ui-text-field
          variant="bare"
          {label}
          placeholder={hint}
          description={problem ?? undefined}
          invalid={problem !== null}
          enterkeyhint="done"
          autocomplete="off"
          maxlength={60}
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
          disabled={draft.trim() === '' || problem !== null}
          data-testid="{testid}-add"
        >
          <ui-icon slot="icon" name="plus"></ui-icon>
        </ui-button>
      </ui-row>
    </ui-section>
  </ui-list>
</form>
