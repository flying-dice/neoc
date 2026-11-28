<!-- @molecule Switcher — the quick switcher: a field a note's name is typed in over the window, the notes it could mean under it (the arrow keys move through them, Return opens the one marked), and a last row that makes a note of that name when there is none -->
<script lang="ts">
  type Summary = VosApp.Notebooks.Summary
  import { matching, named } from '../lib/library'

  interface Props {
    /** The notes of the notebook, as its list has them. */
    notes: readonly Summary[]
    /** The switcher's test id; the field's is this with `-input`, a note's with `-note-<id>`, the row that makes one with `-create`. */
    testid: string
    onopen: (id: number) => void
    /** Make a note with the name that was typed, and open it. */
    oncreate: (title: string) => void
    onclose: () => void
  }

  let { notes, testid, onopen, oncreate, onclose }: Props = $props()

  const SHOWN = 8

  /** A kit field: the text it holds, and the promise that its input is drawn. */
  type Field = HTMLElement & { value: string; updateComplete: Promise<boolean> }

  let dialog = $state<HTMLDialogElement>()
  let field = $state<Field>()
  let typed = $state('')
  // which row is marked, counted through the notes and then the row that makes one
  let marked = $state(0)

  const found = $derived(matching(notes, typed).slice(0, SHOWN))
  // a name no note has can be made into one
  const creatable = $derived(typed.trim() !== '' && named(notes, notes[0]?.notebook ?? null, typed) === undefined)
  const rows = $derived(found.length + (creatable ? 1 : 0))

  /** The element with the focus, through every shadow root on the way to it. */
  function focused(): HTMLElement | null {
    let at: Element | null = document.activeElement
    while (at?.shadowRoot?.activeElement) at = at.shadowRoot.activeElement
    return at instanceof HTMLElement ? at : null
  }

  $effect(() => {
    // what had the focus when the switcher opened has it again when it closes: a dialog that is taken out of the page
    // gives none back
    const opener = focused()
    dialog?.showModal()
    // the kit's field holds its input in a shadow tree, and has no focus() of its own
    void field?.updateComplete.then(() => field?.shadowRoot?.querySelector('input')?.focus())
    return () => {
      dialog?.close()
      if (opener?.isConnected && opener !== document.body) opener.focus()
    }
  })

  function choose(row: number): void {
    const note = found[row]
    if (note) onopen(note.id)
    else if (creatable && row === found.length) oncreate(typed.trim())
  }

  function keyed(event: KeyboardEvent): void {
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault()
      if (rows > 0) marked = (marked + (event.key === 'ArrowDown' ? 1 : rows - 1)) % rows
    } else if (event.key === 'Enter') {
      event.preventDefault()
      choose(marked)
    } else if (event.key === 'Escape') {
      event.preventDefault()
      onclose()
    }
  }
</script>

<!-- a tap on the dimmed window around the switcher closes it, as Escape does -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<dialog
  bind:this={dialog}
  class="switcher"
  aria-label="Open a note"
  onclick={(e) => {
    if (e.target === dialog) onclose()
  }}
  oncancel={(e) => {
    e.preventDefault()
    onclose()
  }}
  data-testid={testid}
>
  <div class="box">
    <div class="field">
      <!-- the keys are the field's, a kit element that is an input -->
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <ui-text-field
        bind:this={field}
        type="search"
        label="Note Name"
        placeholder="Find or make a note"
        autocomplete="off"
        enterkeyhint="go"
        maxlength={120}
        value={typed}
        oninput={(e) => {
          typed = (e.currentTarget as unknown as Field).value
          marked = 0
        }}
        onkeydown={keyed}
        data-testid="{testid}-input"
      ></ui-text-field>
    </div>
    <div class="rows">
      {#if rows > 0}
        <!-- the keys are the field's: a row is pressed, or chosen from the field with Return -->
        <ui-list variant="plain" selection="single" label="Notes">
          <ui-section>
            {#each found as note, row (note.id)}
              <ui-row
                heading={note.title}
                subheading={note.excerpt || undefined}
                selected={row === marked}
                onpress={() => choose(row)}
                data-testid="{testid}-note-{note.id}"
              ></ui-row>
            {/each}
            {#if creatable}
              <ui-row
                action
                heading="Make “{typed.trim()}”"
                subheading="A new note"
                selected={marked === found.length}
                onpress={() => choose(found.length)}
                data-testid="{testid}-create"
              ></ui-row>
            {/if}
          </ui-section>
        </ui-list>
      {:else}
        <ui-empty-state icon="doc" heading="No Notes" message="Type a name to make one."></ui-empty-state>
      {/if}
    </div>
  </div>
</dialog>

<style>
  .switcher {
    box-sizing: border-box;
    width: min(480px, calc(100vw - 32px));
    /* one height whatever is found: the field stays where it is as the rows under it change */
    height: min(360px, calc(100vh - 64px));
    padding: 0;
    border: 0;
    border-radius: var(--radius-xl);
    background: var(--bg-elevated);
    color: var(--label);
    box-shadow: var(--shadow-popover);
    overflow: hidden;
  }
  .switcher::backdrop {
    background: var(--dimming);
  }
  .box {
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  .field {
    padding: 8px 16px 4px;
  }
  ui-text-field {
    display: block;
  }
  .rows {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
  }
  ui-section {
    margin-bottom: 0;
  }
</style>
