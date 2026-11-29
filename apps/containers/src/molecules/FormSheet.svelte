<!-- @molecule FormSheet — a view that takes over the window as a sheet of iPadOS does: Cancel, its title and the confirming item in a bar, and its rows under it; Escape is Cancel, Cancel or Escape with something changed asks first (Discard Changes, Keep Editing), the first field has the focus when it opens, and nothing can be changed while it saves -->
<script lang="ts">
  import { onMount, tick, type Snippet } from 'svelte'
  import { focusOn } from '../lib/focus'

  interface Props {
    /** What it is, for a screen reader. */
    label: string
    /** The test id; the bar's items follow from it (`-cancel`, `-title`, `-saving`, `-save`) and so does the question (`-discard`). */
    testid: string
    title: string
    /** The word of the confirming item (Create, Save, Add); none for a sheet that only asks. */
    confirm?: string
    /** The confirming item can be pressed. */
    savable?: boolean
    /** It is being saved: nothing in it can be changed, and the way to scroll it stays. */
    saving?: boolean
    /** Something was changed: leaving would lose it, so Cancel and Escape ask first. */
    changed?: boolean
    /** The element that scrolls the rows, for a form that scrolls to what it says. */
    fields?: HTMLElement
    onsave?: () => void
    oncancel: () => void
    children: Snippet
  }

  let { label, testid, title, confirm, savable = false, saving = false, changed = false, fields = $bindable(), onsave, oncancel, children }: Props = $props()

  let leaving = $state(false)
  function cancel(): void {
    if (saving) return
    if (changed) leaving = true
    else oncancel()
  }

  // the focus goes into the sheet when it opens: to its first field, or else its first control, once the kit has drawn it
  let sheet = $state<HTMLElement>()
  function enter(): void {
    const first = fields?.querySelector(
      'ui-text-field:not([disabled]), ui-text-area:not([disabled]), ui-toggle:not([disabled]), ui-row[tappable]:not([disabled])'
    )
    void focusOn(first ?? document.getElementById(`${testid}-cancel-button`))
  }
  onMount(enter)

  // a call that disables what the focus was on (the one that saves) leaves it on the page's body: it goes back into the
  // sheet when the call is over and the sheet is still there, to what the person came to change
  let was = false
  $effect(() => {
    const now = saving
    if (was && !now) {
      void tick().then(() => {
        const at = document.activeElement
        if (sheet && (at === null || at === document.body || !sheet.contains(at))) enter()
      })
    }
    was = now
  })
</script>

<!-- Escape is Cancel while the focus is in the sheet (the question's own Escape, and a picker's, are not in it) -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<form
  class="sheet"
  bind:this={sheet}
  novalidate
  aria-label={label}
  data-testid={testid}
  onkeydown={(e) => {
    if (e.key === 'Escape' && !e.isComposing && !e.defaultPrevented) {
      e.preventDefault()
      cancel()
    }
  }}
  onsubmit={(e) => {
    e.preventDefault()
    if (savable && !saving) onsave?.()
  }}
>
  <header class="bar">
    <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <ui-button id="{testid}-cancel-button" variant="plain" bar hit disabled={saving} onclick={cancel} data-testid="{testid}-cancel">Cancel</ui-button>
    <h1 data-testid="{testid}-title">{title}</h1>
    <span class="end">
      {#if saving}<ui-spinner label="Saving" data-testid="{testid}-saving"></ui-spinner>{/if}
      {#if confirm}
        <ui-button type="submit" variant="plain" bar confirm hit disabled={!savable} data-testid="{testid}-save">{confirm}</ui-button>
      {/if}
    </span>
  </header>
  <!-- while it saves every control is disabled: the keyboard reaches the rows themselves, to scroll them -->
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <div class="fields" bind:this={fields} tabindex={saving ? 0 : undefined} aria-label={saving ? 'What is being saved' : undefined}>
    {@render children()}
  </div>
</form>
<!-- the question about what was typed: Cancel and Escape ask it, and the kit puts the focus back on Cancel -->
<ui-action-sheet
  open={leaving}
  anchor="{testid}-cancel-button"
  heading="You have unsaved changes."
  options={[
    { value: 'discard', label: 'Discard Changes', destructive: true },
    { value: 'keep', label: 'Keep Editing' }
  ]}
  onchoose={(e: CustomEvent<{ value: string }>) => {
    leaving = false
    if (e.detail.value === 'discard') oncancel()
  }}
  oncancel={() => (leaving = false)}
  data-testid="{testid}-discard"
></ui-action-sheet>

<style>
  .sheet {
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
  .end {
    justify-self: end;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  h1 {
    margin: 0;
    min-width: 0;
    font: var(--type-headline);
    letter-spacing: var(--tracking-body);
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
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .fields > :global(ui-banner) {
    margin: 0 16px;
  }
  .fields:focus-visible {
    outline: 2px solid var(--focus-ring);
    outline-offset: -2px;
  }
</style>
