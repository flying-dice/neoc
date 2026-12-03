<!-- @page TodosPage — the whole app: Lists, todos and the todo side by side when wide (Lists behind a button at 700–899 points, a stack below 700), the New List and Due sheets on top, the question before a list is deleted, and Undo after a todo is; driven by one window's Todos state -->
<script lang="ts">
  import { tick } from 'svelte'
  import { f7, f7ready, Panel, View, Views } from 'framework7-svelte'
  import DetailColumn from '../organisms/DetailColumn.svelte'
  import DueSheet from '../organisms/DueSheet.svelte'
  import ListSheet from '../organisms/ListSheet.svelte'
  import ListsColumn from '../organisms/ListsColumn.svelte'
  import TodosColumn from '../organisms/TodosColumn.svelte'
  import StateMessage from '../molecules/StateMessage.svelte'
  import { escapeHtml, pressWithSpace } from '../lib/a11y'
  import { drive } from '../lib/modals'
  import { manageModalFocus, type ModalEvents, type ModalFocus } from '../lib/focus'
  import { plural } from '../lib/rules'
  import type { Todos } from '../lib/todos.svelte'

  interface Props {
    /** This window's state; the composition root builds it with the real `rpc` and `events`. */
    todos: Todos
  }

  let { todos }: Props = $props()

  /** Three columns from here up (decision 007). */
  const WIDE = 900
  /** One column below here. */
  const REGULAR = 700

  let width = $state(typeof window === 'undefined' ? 980 : window.innerWidth)
  const compact = $derived(width < REGULAR)
  const medium = $derived(width >= REGULAR && width < WIDE)
  let listsShown = $state(false)
  let sidebar = $state<Panel | undefined>()
  $effect(() => {
    if (medium) drive(sidebar, listsShown)
  })
  // the Lists overlay belongs to the in-between width only
  $effect(() => {
    if (!medium) listsShown = false
  })
  let modals: ModalFocus | undefined

  $effect(() => {
    void todos.load()
    const stop = todos.listen()
    // "Today" and the overdue days follow the local day while the window is open
    const clock = setInterval(() => todos.tick(), 60_000)
    // a delete still offered for Undo is sent when the window goes away
    const leave = (): void => void todos.flush()
    window.addEventListener('pagehide', leave)
    return () => {
      stop()
      clearInterval(clock)
      window.removeEventListener('pagehide', leave)
    }
  })

  f7ready(() => {
    modals = manageModalFocus(f7 as unknown as ModalEvents, document, () =>
      document.querySelector<HTMLElement>('[data-testid="todos-new-input"], [data-testid="todos-list-back"]')
    )
  })
  $effect(() => {
    const space = pressWithSpace(document.body)
    return () => {
      space.destroy()
      modals?.stop()
    }
  })

  // Framework7 centres an iOS bar's title by measuring it: measure again when a title, a column or the width changes
  $effect(() => {
    void [todos.title, todos.todo?.id, todos.column, width, todos.canDeleteList, todos.loaded]
    void tick().then(() => {
      if (!f7) return
      for (const navbar of document.querySelectorAll('.todos-app .navbar')) f7.navbar.size(navbar as HTMLElement)
    })
  })

  // the question before a list is deleted: an alert naming it, Cancel leading, Delete trailing and red
  $effect(() => {
    const id = todos.deleting
    if (id === null || !f7) return
    const list = todos.lists.find((l) => l.id === id)
    if (!list) return
    const n = todos.holds(id)
    const dialog = f7.dialog.create({
      title: `Delete “${escapeHtml(list.name)}”?`,
      text: n === 0 ? 'This list has no todos.' : `Its ${plural(n, 'todo', 'todos')} will be deleted with it.`,
      cssClass: 'todos-confirm',
      destroyOnClose: true,
      buttons: [
        { text: 'Cancel', cssClass: 'todos-confirm-cancel' },
        { text: 'Delete', color: 'red', cssClass: 'todos-confirm-delete', onClick: () => void todos.confirmDeleteList() }
      ],
      on: {
        closed: () => {
          if (todos.deleting === id) todos.deleting = null
        }
      }
    })
    dialog.el.dataset.testid = 'todos-confirm'
    dialog.el.querySelector('.todos-confirm-cancel')?.setAttribute('data-testid', 'todos-confirm-cancel')
    dialog.el.querySelector('.todos-confirm-delete')?.setAttribute('data-testid', 'todos-confirm-delete')
    dialog.open()
  })

  // the Undo offer after a delete: Framework7's toast over the foot of the todos, held while it is hovered or focused
  interface ToastLike {
    el: HTMLElement
    open(): unknown
    close(): unknown
    destroy(): unknown
  }
  let toast: ToastLike | undefined
  $effect(() => {
    const pending = todos.pending
    if (!f7) return
    toast?.close()
    toast = undefined
    if (!pending) return
    const made = f7.toast.create({
      text: `Deleted “${escapeHtml(pending.title)}”`,
      closeButton: true,
      closeButtonText: 'Undo Delete',
      position: 'bottom',
      containerEl: '.todos-list-page',
      cssClass: 'todos-undo',
      destroyOnClose: true,
      on: {
        closeButtonClick: () => todos.undo()
      }
    }) as unknown as ToastLike
    const el = made.el
    el.dataset.testid = 'todos-toast'
    el.setAttribute('role', 'group')
    el.setAttribute('aria-label', 'Deleted')
    const undo = el.querySelector<HTMLElement>('.toast-button')
    if (undo) {
      undo.setAttribute('role', 'button')
      undo.tabIndex = 0
      undo.dataset.testid = 'todos-undo'
      undo.addEventListener('keydown', (event) => {
        if (event.key === 'Enter' || event.key === ' ') {
          event.preventDefault()
          undo.click()
        }
      })
    }
    el.addEventListener('pointerenter', () => todos.hold(true))
    el.addEventListener('pointerleave', () => todos.hold(false))
    el.addEventListener('focusin', () => todos.hold(true))
    el.addEventListener('focusout', () => todos.hold(false))
    made.open()
    toast = made
  })
  $effect(() => () => toast?.destroy())

  /** The keyboard: Escape answers the modal on top or closes the Lists overlay, ⌘Z undoes a delete, ⌘⇧N adds a list. */
  function onkeydown(event: KeyboardEvent): void {
    const top = modals?.top() ?? null
    if (event.key === 'Escape') {
      if (top?.type === 'dialog') {
        event.preventDefault()
        f7.dialog.close()
      } else if (top?.el.classList.contains('todos-list-sheet')) {
        event.preventDefault()
        todos.closeListForm()
      } else if (top?.el.classList.contains('todos-due-sheet')) {
        event.preventDefault()
        todos.cancelDue()
      } else if (!top && listsShown) listsShown = false
      return
    }
    if (event.key === 'Enter' && top?.el.classList.contains('todos-due-sheet') && !(event.target as HTMLElement).matches('.calendar-day, [role="button"], button, a')) {
      event.preventDefault()
      void todos.saveDue()
      return
    }
    if (!(event.metaKey || event.ctrlKey) || event.altKey) return
    const key = event.key.toLowerCase()
    const typing = event.target instanceof HTMLElement && event.target.matches('input[type="text"], textarea')
    if (key === 'z' && !event.shiftKey && !top && todos.pending && !typing) {
      event.preventDefault()
      todos.undo()
    } else if (key === 'n' && event.shiftKey && !top && todos.loaded && (!medium || listsShown)) {
      event.preventDefault()
      listsShown = false
      todos.openListForm()
    }
  }

  const newList = (): void => {
    listsShown = false
    todos.openListForm()
  }
</script>

<svelte:window bind:innerWidth={width} {onkeydown} />

{#if todos.loadFailure !== null && !todos.loaded && !compact}
  <!-- a failed first read is one state for the whole window -->
  <div class="whole-failure">
    <StateMessage
      icon="exclamationmark_triangle"
      title="Todos Didn’t Load"
      message={todos.loadFailure}
      action="Try Again"
      onaction={() => void todos.retry()}
      testid="todos-window-failure"
    />
  </div>
{/if}

{#if !compact}
  <Panel
    left
    cover
    backdrop
    visibleBreakpoint={WIDE}
    bind:this={sidebar}
    onPanelClosed={() => (listsShown = false)}
    class="todos-sidebar {medium ? 'overlay' : ''}"
    data-testid="todos-sidebar"
  >
    <View>
      <ListsColumn {todos} compact={false} onchoose={() => (listsShown = false)} onnewlist={newList} />
    </View>
  </Panel>
{/if}

<Views class="todos-columns {compact ? 'compact' : 'regular'} {medium ? 'medium' : ''} show-{todos.column}">
  {#if compact}
    <View class="todos-col todos-col-lists">
      <ListsColumn {todos} compact onchoose={() => {}} onnewlist={newList} />
    </View>
  {/if}
  <View class="todos-col todos-col-list">
    <TodosColumn {todos} {compact} sidebarButton={medium} onshowlists={() => (listsShown = true)} />
  </View>
  <View class="todos-col todos-col-detail">
    <DetailColumn {todos} {compact} />
  </View>
</Views>

<ListSheet {todos} />
<DueSheet {todos} />

<div class="announce" role="status" aria-live="polite" data-testid="todos-announce">{todos.announcement}</div>

<style>
  :global(.todos-app .todos-columns) {
    display: flex;
  }
  :global(.todos-app .todos-col) {
    flex: 1 1 0;
    min-width: 0;
  }
  /* the shared column widths: todos min(340, max(280, w × 0.34)); 320 when Lists is behind its button */
  :global(.todos-app .todos-columns.regular .todos-col-list) {
    flex: 0 0 clamp(280px, 34vw, 340px);
    border-right: 0.5px solid var(--todos-hairline);
  }
  :global(.todos-app .todos-columns.medium .todos-col-list) {
    flex-basis: 320px;
  }
  :global(.todos-app .todos-columns.compact .todos-col) {
    display: none;
  }
  :global(.todos-app .todos-columns.compact.show-lists .todos-col-lists),
  :global(.todos-app .todos-columns.compact.show-todos .todos-col-list),
  :global(.todos-app .todos-columns.compact.show-detail .todos-col-detail) {
    display: block;
  }
  /* Lists min(280, max(200, w × 0.286)); the overlay 280 */
  :global(.todos-app .todos-sidebar) {
    --f7-panel-left-width: clamp(200px, 28.6vw, 280px);
    border-right: 0.5px solid var(--todos-hairline);
  }
  :global(.todos-app .todos-sidebar.overlay) {
    --f7-panel-left-width: 280px;
  }
  /* the Undo offer: one line, above the new-todo field, at most 420 wide */
  :global(.todos-app .todos-undo.toast) {
    --f7-toast-font-size: 15px;
    --f7-toast-bg-color: var(--todos-elevated);
    --f7-toast-text-color: var(--todos-label);
    --f7-toast-border-radius: 14px;
    --f7-toast-padding-vertical: 0px;
    left: 16px;
    right: 16px;
    width: auto;
    max-width: 420px;
    margin: 0 auto;
    bottom: 66px;
    border: 0.5px solid var(--todos-hairline);
    box-shadow: 0 4px 24px rgba(0, 0, 0, 0.2);
  }
  :global(.todos-app .todos-undo .toast-content) {
    min-height: 44px;
    padding: 0 4px 0 16px;
  }
  :global(.todos-app .todos-undo .toast-text) {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  :global(.todos-app .todos-undo .toast-button) {
    flex: none;
    min-height: 44px;
    margin: 0;
    font-size: 15px;
    font-weight: 600;
    text-transform: none;
    color: var(--f7-theme-color);
  }
  .whole-failure {
    position: absolute;
    inset: 0;
    z-index: 7000;
    background: var(--todos-grouped);
  }
  .announce {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
</style>
