<!-- @page NotesPage — the whole app: the folders, the notes of the one that is shown, and the note that is open, side by side; in a narrow window one of the three at a time; driven by one window's Notes state -->
<script lang="ts">
  import { tick } from 'svelte'
  import FolderSidebar from '../organisms/FolderSidebar.svelte'
  import NoteEditor from '../organisms/NoteEditor.svelte'
  import NoteList from '../organisms/NoteList.svelte'
  import type { Notes } from '../lib/notes.svelte'

  interface Props {
    /** This window's state; the composition root builds it with the real `rpc` and `events`, a story with a fake. */
    notes: Notes
    /** How long after the last key what is typed is saved, in milliseconds. */
    saveAfter?: number
  }

  let { notes, saveAfter = 600 }: Props = $props()

  // in a window too narrow for all three columns, the split view shows one: the kit says when, the same for every app
  let narrow = $state(false)
  // the pane in front, as the split view names its three columns
  const column = $derived(notes.pane === 'folders' ? 'sidebar' : notes.pane === 'list' ? 'content' : 'detail')

  // what is typed is saved a moment after the last key, when the text is left, and when the window goes
  let pending: ReturnType<typeof setTimeout> | undefined
  function typed(text: string): void {
    notes.text = text
    clearTimeout(pending)
    pending = setTimeout(() => void notes.save(), saveAfter)
  }
  function commit(): void {
    clearTimeout(pending)
    void notes.save()
  }

  let app: HTMLElement | undefined

  /**
   * Step back in a narrow window, and put the focus on the row the person came from (the note they had open, the folder
   * they had chosen): the kit moves it to the column that comes to the front, which is not where they were.
   */
  async function back(): Promise<void> {
    const from =
      notes.pane === 'note'
        ? `notes-item-${notes.note?.id}`
        : notes.view.kind === 'all'
          ? 'notes-all'
          : notes.view.kind === 'deleted'
            ? 'notes-deleted'
            : `notes-folder-${notes.view.id}`
    await notes.back()
    await tick()
    // after the kit has moved the focus to the column
    setTimeout(() => app?.querySelector<HTMLElement & { focusRow?: () => void }>(`[data-testid="${from}"]`)?.focusRow?.(), 0)
  }

  /**
   * Something was deleted, recovered or sent away: the row or button the person was on is gone, and with it the focus.
   * It goes to the first note of the list, or the search field when there is none.
   */
  async function gone(done: Promise<void>): Promise<void> {
    await done
    await tick()
    setTimeout(() => {
      const first = app?.querySelector<HTMLElement & { focusRow?: () => void }>('[data-testid="notes-items"] ui-row')
      if (first?.focusRow) first.focusRow()
      else app?.querySelector<HTMLElement>('[data-testid="notes-search"]')?.shadowRoot?.querySelector('input')?.focus()
    }, 0)
  }

  /** A note was started: the person types in it at once, as they do on starting one in Notes. */
  async function started(): Promise<void> {
    await notes.create()
    await tick()
    setTimeout(() => app?.querySelector<HTMLElement>('[data-testid="notes-text"]')?.shadowRoot?.querySelector('textarea')?.focus(), 0)
  }

  $effect(() => {
    void notes.load()
    const stop = notes.listen()
    return () => {
      stop()
      commit()
    }
  })
</script>

<main class="notes" bind:this={app} data-testid="notes-app">
  <ui-split-view {column} oncollapsedchange={(e) => (narrow = e.detail.collapsed)}>
    <div slot="sidebar">
      <FolderSidebar
        folders={notes.folders}
        counts={notes.counts}
        selected={narrow || notes.searching ? undefined : notes.view}
        draft={notes.folderDraft}
        problem={notes.folderProblem}
        onselect={(view) => void notes.select(view)}
        ondraft={(name) => (notes.folderDraft = name)}
        onadd={() => void notes.addFolder()}
      />
    </div>
    <div slot="content">
      <NoteList
        title={notes.title}
        sections={notes.sections}
        now={notes.now}
        changedBy={(note) => notes.who(note.edited_by)}
        selected={narrow ? undefined : notes.note?.id}
        query={notes.query}
        folder={notes.removable ? notes.folder : undefined}
        creatable={notes.creatable}
        back={narrow}
        deleted={notes.view.kind === 'deleted'}
        onopen={(note) => void notes.open(note)}
        onsearch={(query) => void notes.search(query)}
        oncreate={() => void started()}
        onremovefolder={(folder) => void gone(notes.removeFolder(folder))}
        onback={() => void back()}
      />
    </div>
    <div>
      <NoteEditor
        note={notes.note}
        author={notes.who(notes.note?.author)}
        changedBy={notes.who(notes.note?.edited_by)}
        text={notes.text}
        loaded={notes.loaded}
        folders={notes.folders}
        back={narrow}
        onedit={typed}
        oncommit={commit}
        onpin={(note) => void notes.pin(note)}
        onmove={(note, folder) => void notes.move(note, folder)}
        onremove={(note) => void gone(notes.remove(note))}
        onrestore={(note) => void gone(notes.restore(note))}
        onpurge={(note) => void gone(notes.purge(note))}
        onback={() => void back()}
      />
    </div>
  </ui-split-view>
  <!-- why the last call failed (the backend's own sentence, or the host's), whichever column is in front -->
  {#if notes.failure}
    <ui-banner tone="error" data-testid="notes-failure">{notes.failure}</ui-banner>
  {/if}
</main>

<style>
  .notes {
    display: flex;
    flex-direction: column;
    height: 100%;
    background: var(--bg);
    color: var(--label);
    font: var(--type-body);
  }
  ui-split-view {
    flex: 1;
  }
</style>
