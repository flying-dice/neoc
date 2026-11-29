<!-- @organism ChannelSheet — starting a channel or renaming the open one, as a sheet of iPadOS is, in the channel's column: Cancel, New Channel (or Rename Channel) and Create (or Save) in its bar, then the name (letters, digits and dashes, 1 to 80 characters, that no other channel has) and what is wrong with it in the footer; Escape is Cancel, Cancel or Escape with a name typed asks first (Discard Changes, Keep Editing), and the name has the focus when it opens -->
<script lang="ts">
  import { onMount } from 'svelte'
  import { focusOn } from '../lib/focus'

  interface Props {
    mode: 'new' | 'rename'
    name: string
    /** What is wrong with the name as it is typed. */
    problem: string | null
    /** The backend's word on the name that was sent (another channel has it). */
    refused: string | null
    /** There is a name, and nothing wrong with it. */
    ready: boolean
    /** It is being sent: nothing more is sent until it is answered. */
    busy?: boolean
    /** A name was typed that leaving would lose: Cancel and Escape ask first. */
    changed?: boolean
    /** The window is compact (the split view shows one column): the question rises from the bottom, with Cancel. */
    compact?: boolean
    /** Why the last call failed, when the backend could not be reached (a refused name is the footer's). */
    failure?: string | null
    onname: (name: string) => void
    onsave: () => void
    oncancel: () => void
  }

  let { mode, name, problem, refused, ready, busy = false, changed = false, compact = false, failure = null, onname, onsave, oncancel }: Props = $props()

  const wrong = $derived(problem ?? refused)

  let leaving = $state(false)
  function cancel(): void {
    if (busy) return
    if (changed) leaving = true
    else oncancel()
  }

  // the sheet gives its field the focus as it opens, once the kit has drawn it: `autofocus` is refused in an app's frame
  let field = $state<HTMLElement>()
  onMount(() => void focusOn(field))
</script>

<!-- Escape is Cancel while the focus is in the sheet (the question's own Escape is not in it) -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<form
  class="sheet"
  novalidate
  aria-labelledby="teams-sheet-title"
  data-testid="teams-sheet"
  onkeydown={(e) => {
    if (e.key === 'Escape' && !e.isComposing && !e.defaultPrevented) {
      e.preventDefault()
      cancel()
    }
  }}
  onsubmit={(e) => {
    e.preventDefault()
    if (ready && !busy) onsave()
  }}
>
  <header class="bar">
    <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <ui-button id="teams-sheet-cancel-button" variant="plain" bar hit disabled={busy} onclick={cancel} data-testid="teams-sheet-cancel">Cancel</ui-button>
    <h1 id="teams-sheet-title">{mode === 'new' ? 'New Channel' : 'Rename Channel'}</h1>
    <span class="end">
      {#if busy}<ui-spinner label={mode === 'new' ? 'Creating the channel' : 'Renaming the channel'} data-testid="teams-sheet-busy"></ui-spinner>{/if}
      <ui-button type="submit" variant="plain" bar confirm hit disabled={!ready} data-testid="teams-sheet-save">{mode === 'new' ? 'Create' : 'Save'}</ui-button>
    </span>
  </header>
  <div class="fields">
    <!-- why the last call failed: Create (or Save) tries again -->
    {#if failure}<ui-banner tone="error" data-testid="teams-failure">{failure}</ui-banner>{/if}
    <ui-list variant="inset" label="The channel’s name">
      <ui-section
        footer={wrong ?? 'Letters, digits and dashes, like design-review.'}
        footer-tone={wrong ? 'error' : 'note'}
        data-testid="teams-sheet-form"
      >
        <ui-row>
          <span class="label" aria-hidden="true">Name</span>
          <ui-text-field
            bind:this={field}
            variant="bare"
            label="Name"
            description={wrong ?? undefined}
            placeholder="design-review"
            autocomplete="off"
            autocapitalize="off"
            enterkeyhint="done"
            maxlength={80}
            invalid={wrong !== null}
            value={name}
            oninput={(e) => onname((e.currentTarget as unknown as { value: string }).value)}
            data-testid="teams-sheet-name"
          ></ui-text-field>
        </ui-row>
      </ui-section>
    </ui-list>
  </div>
</form>
<!-- the question about what was typed: Cancel and Escape ask it, and the kit puts the focus back on Cancel -->
<ui-action-sheet
  open={leaving}
  {compact}
  anchor="teams-sheet-cancel-button"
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
  data-testid="teams-sheet-discard"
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
  }
  .label {
    flex: none;
    width: 4em;
  }
  ui-text-field {
    flex: 1;
    min-width: 0;
  }
  .fields > ui-banner {
    margin: 0 16px 16px;
  }
</style>
