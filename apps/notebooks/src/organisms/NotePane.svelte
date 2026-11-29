<!-- @organism NotePane — one note: its title (typed over to rename it, with what is wrong with a title said under it), who created it and who changed it last, whether it is written or read, its bookmark, the way to delete it after an alert asks, its text as Markdown to write or as it reads, and the notes that link to it -->
<script lang="ts">
  type Backlink = VosApp.Notebooks.Backlink
  type Note = VosApp.Notebooks.Note
  import Markdown from '../molecules/Markdown.svelte'
  import type { Who } from '@vos/kit/members'
  import type { Mode, Status } from '../lib/notebooks.svelte'

  interface Props {
    note: Note
    /** Who created it and who changed it last, as they are now; left out for nobody. */
    createdBy?: Who
    changedBy?: Who
    /** Its text as it is being written. */
    body: string
    mode: Mode
    /** Whether the backend has what is written. */
    status: Status
    /** What is wrong with the title that was typed. */
    titleProblem?: string | null
    backlinks: readonly Backlink[]
    /** Whether a link's title names a note. */
    resolves?: (title: string) => boolean
    /** Show the way back to the list (a window too narrow for both). */
    back?: boolean
    onedit: (text: string) => void
    /** The writing was left: send it now. */
    onflush: () => void
    onmode: (mode: Mode) => void
    /** A title is being typed. */
    onretitle: (title: string) => void
    /** A title was committed. */
    onrename: (title: string) => void
    onpin: () => void
    onremove: () => void
    /** A link to a note was pressed: its title. */
    onfollow: (title: string) => void
    /** A link out of the app was pressed. */
    onlink: (url: string) => void
    ontag: (tag: string) => void
    /** A task was ticked: its line. */
    ontick: (line: number) => void
    /** A note that links here was pressed. */
    onopen: (id: number) => void
    onback?: () => void
  }

  let {
    note,
    createdBy,
    changedBy,
    body,
    mode,
    status,
    titleProblem = null,
    backlinks,
    resolves,
    back = false,
    onedit,
    onflush,
    onmode,
    onretitle,
    onrename,
    onpin,
    onremove,
    onfollow,
    onlink,
    ontag,
    ontick,
    onopen,
    onback
  }: Props = $props()

  const MODES = [
    { value: 'edit', label: 'Write' },
    { value: 'read', label: 'Read' }
  ]
  const STATUS: Record<Status, string> = { saved: 'Saved', saving: 'Saving…', edited: 'Edited' }

  /** A kit field: the text it holds. */
  type Field = HTMLElement & { value: string }

  // the id of the note the person has been asked about: another note opened under the alert is not the one it asked for
  let asking = $state<number | null>(null)
  const confirming = $derived(asking === note.id)

  /** Escape in the title: the title the note has again, whatever was typed. */
  function gaveUp(event: KeyboardEvent): void {
    if (event.key !== 'Escape') return
    const field = event.currentTarget as Field
    if (field.value === note.title) return
    event.preventDefault()
    field.value = note.title
    onretitle(note.title)
  }

  /** Enter in the title: commit it, and stay in the field. */
  function entered(event: SubmitEvent): void {
    event.preventDefault()
    const field = (event.currentTarget as HTMLFormElement).querySelector<Field>('ui-text-field')
    if (field) onrename(field.value)
  }
</script>

<section class="pane" aria-label={note.title}>
  <header class="bar">
    {#if back}
      <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <ui-button variant="plain" bar hit label="Back to the notes" onclick={onback} data-testid="notebooks-back">
        <ui-icon slot="icon" name="chevron.left"></ui-icon>
        Notes
      </ui-button>
    {/if}
    <p class="status" role="status" data-testid="notebooks-status">{STATUS[status]}</p>
    <ui-segmented
      label="How the note is shown"
      options={MODES}
      value={mode}
      onchange={(e) => onmode((e.currentTarget as Field).value === 'read' ? 'read' : 'edit')}
      data-testid="notebooks-mode"
    ></ui-segmented>
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <ui-button
      variant="plain"
      bar
      square
      hit
      toggle
      pressed={note.pinned}
      label="Bookmark"
      onclick={onpin}
      data-testid="notebooks-pin"
    >
      <ui-icon slot="icon" name="star"></ui-icon>
    </ui-button>
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <ui-button variant="plain" bar square hit label="Delete the note" onclick={() => (asking = note.id)} data-testid="notebooks-delete">
      <ui-icon slot="icon" name="trash"></ui-icon>
    </ui-button>
  </header>
  <div class="title">
    <form onsubmit={entered}>
      <ui-list variant="plain" label="Title">
        <ui-section footer={titleProblem ?? ''} footer-tone="error" data-testid="notebooks-title-problem">
          <ui-row>
            {#key note.id}
              <!-- the keys are the field's, a kit element that is an input -->
              <!-- svelte-ignore a11y_no_static_element_interactions -->
              <ui-text-field
                variant="bare"
                label="Title"
                autocomplete="off"
                enterkeyhint="done"
                maxlength={120}
                invalid={titleProblem !== null}
                description={titleProblem ?? undefined}
                value={note.title}
                oninput={(e) => onretitle((e.currentTarget as unknown as Field).value)}
                onchange={(e) => onrename((e.currentTarget as Field).value)}
                onkeydown={gaveUp}
                data-testid="notebooks-title"
              ></ui-text-field>
            {/key}
          </ui-row>
        </ui-section>
      </ui-list>
    </form>
    {#if createdBy || changedBy}
      <p class="by">
        {#if createdBy}<span data-testid="notebooks-created-by">Created by <ui-member name={createdBy.name} avatar={createdBy.avatar} agent={createdBy.agent} state={createdBy.state} size={16}></ui-member></span>{/if}
        {#if changedBy}<span data-testid="notebooks-changed-by">Changed by <ui-member name={changedBy.name} avatar={changedBy.avatar} agent={changedBy.agent} state={changedBy.state} size={16}></ui-member></span>{/if}
      </p>
    {/if}
  </div>
  <div class="content" class:writing={mode === 'edit'}>
    {#if mode === 'edit'}
      <ui-text-area
        label="The note, in Markdown"
        placeholder={'Write in Markdown. [[Another note]] links to it, #tag tags this one.'}
        maxlength={200000}
        value={body}
        oninput={(e) => onedit((e.currentTarget as unknown as { value: string }).value)}
        onblur={onflush}
        data-testid="notebooks-editor"
      ></ui-text-area>
    {:else if body.trim() === ''}
      <ui-empty-state icon="doc" heading="Nothing Written" message="Choose Write to start the note." data-testid="notebooks-blank"></ui-empty-state>
    {:else}
      <Markdown {body} testid="notebooks-reading" {resolves} {onfollow} {onlink} {ontag} {ontick} />
    {/if}
  </div>
  {#if backlinks.length > 0}
    <aside class="backlinks" data-testid="notebooks-backlinks">
      <ui-list variant="plain" label="Linked from">
        <ui-section header="Linked from">
          {#each backlinks as from (from.id)}
            <ui-row
              tappable
              chevron
              heading={from.title}
              subheading={from.excerpt || undefined}
              onpress={() => onopen(from.id)}
              data-testid="notebooks-backlink-{from.id}"
            ></ui-row>
          {/each}
        </ui-section>
      </ui-list>
    </aside>
  {/if}
  {#if confirming}
    <ui-alert
      open
      destructive
      action-label="Delete"
      heading="Delete {note.title}?"
      message="The links to it stay, and lead to a new note."
      data-testid="notebooks-confirm"
      oncancel={() => (asking = null)}
      onconfirm={() => {
        asking = null
        onremove()
      }}
    ></ui-alert>
  {/if}
</section>

<style>
  .pane {
    box-sizing: border-box;
    min-width: 0;
    height: 100%;
    /* the top clears the window's grabber, which the shell draws over the frame */
    padding-top: 28px;
    display: flex;
    flex-direction: column;
  }
  .bar {
    display: flex;
    align-items: center;
    min-height: 44px;
    padding: 0 8px 0 16px;
  }
  .bar > :global(ui-button[bar]:first-child) {
    margin-inline: -8px 8px;
  }
  .status {
    margin: 0 auto 0 0;
    font: var(--type-footnote);
    color: var(--label-secondary);
    white-space: nowrap;
  }
  ui-segmented {
    margin-inline: 8px;
  }
  .title ui-text-field {
    display: block;
    /* the big title is taller than the row's line: the row takes the field's own height, and the ring stays inside it */
    margin-block: 0;
  }
  .title ui-text-field::part(input) {
    font: var(--type-title1);
    font-weight: 700;
    letter-spacing: var(--tracking-title1);
  }
  .by {
    margin: 2px 0 0;
    display: flex;
    flex-wrap: wrap;
    gap: 2px 12px;
    font: var(--type-caption1);
    color: var(--label-secondary);
  }
  .by span {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    max-width: 100%;
  }
  .content {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 8px 16px 16px;
  }
  /* the writing fills the pane and scrolls in itself */
  .content.writing {
    display: flex;
    overflow: hidden;
    padding-bottom: 12px;
  }
  ui-text-area {
    flex: 1;
  }
  /* Markdown is written in the fixed-width face, so that its marks line up */
  ui-text-area::part(input) {
    font: var(--type-subheadline);
    font-family: var(--font-mono);
  }
  /* what links here: a short list under the note, scrolling in itself */
  .backlinks {
    flex: none;
    max-height: 30%;
    overflow-y: auto;
    border-top: 1px solid var(--separator);
  }
  .backlinks ui-section {
    margin-bottom: 0;
  }
</style>
