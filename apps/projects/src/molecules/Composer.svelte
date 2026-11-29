<!-- @molecule Composer — a field something new is named in, with the button that adds it: the next issue of a project, or its next page -->
<script lang="ts">
  import { Button, Icon, List, ListInput } from 'framework7-svelte'

  interface Props {
    /** What is typed so far. */
    draft: string
    /** What the field is for: its name, shown in it while it is empty. */
    label: string
    /** What the button does, for a screen reader. */
    action: string
    /** The test id of the field; the button's is this with `-add` in place of `-input`. */
    testid: string
    ondraft: (text: string) => void
    onadd: () => void
  }

  let { draft, label, action, testid, ondraft, onadd }: Props = $props()
</script>

<List
  inset
  strong
  form
  class="composer"
  onsubmit={(e?: SubmitEvent) => {
    e?.preventDefault()
    onadd()
  }}
>
  <ListInput
    type="text"
    placeholder={label}
    autocomplete="off"
    enterkeyhint="done"
    value={draft}
    oninput={(e?: Event) => ondraft((e!.target as HTMLInputElement).value)}
    data-testid="{testid}-input"
  >
    {#snippet contentEnd()}
      <Button
        type="submit"
        round
        fill
        small
        aria-label={action}
        title={action}
        disabled={draft.trim() === ''}
        aria-disabled={draft.trim() === ''}
        data-testid="{testid}-add"
      >
        <Icon f7="plus" size={18} aria-hidden="true" />
      </Button>
    {/snippet}
  </ListInput>
</List>

<style>
  :global(.composer) {
    margin-block: 12px;
  }
  :global(.composer .item-content) {
    gap: 8px;
    padding-right: 12px;
  }
  /* the button is round and keeps its size; the field takes the rest of the row */
  :global(.composer .item-content > .button) {
    flex: none;
    width: 30px;
    height: 30px;
    padding: 0;
  }
</style>
