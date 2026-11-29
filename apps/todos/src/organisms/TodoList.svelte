<!-- @organism TodoList — one list: its name, its todos, and the field the next one is typed in; a list of the person's own can be deleted from here, after an alert asks -->
<script lang="ts">
  import { tick, untrack } from 'svelte'
  type List = VosApp.Todos.List
  type Todo = VosApp.Todos.Todo
  import Composer from '../molecules/Composer.svelte'
  import TodoRow from '../molecules/TodoRow.svelte'
  import type { Who } from '@vos/kit/members'

  interface Props {
    /** The name of the list. */
    title: string
    todos: readonly Todo[]
    /** Today, as `2026-06-09`. */
    today: string
    /** The list itself when it is one of the person's own: it has a colour, and it can be deleted. */
    list?: List
    /** Whether it can be deleted: the last list cannot. */
    removable?: boolean
    /** The name of the list a todo is in, for a list that gathers todos from several; left out, none is shown. */
    listName?: (todo: Todo) => string
    /** The member a todo names by id, as they are now; undefined for nobody. */
    who?: (id: string | undefined) => Who | undefined
    /** The id of the todo whose details are open. */
    expanded?: number | null
    /** What is typed as the next todo. */
    draft: string
    /** Whether a todo can be added here. */
    addable?: boolean
    /** What the empty state says to do, when it is not `Type one below.` (or, where nothing can be added, that nothing is done). */
    empty?: string
    /** Show the way back to the lists (a window too narrow for both). */
    back?: boolean
    ontoggle: (todo: Todo) => void
    onflag: (todo: Todo) => void
    onexpand: (todo: Todo) => void
    onrename: (todo: Todo, title: string) => void
    onnotes: (todo: Todo, notes: string) => void
    ondue: (todo: Todo, due: string) => void
    onremove: (todo: Todo) => void
    ondraft: (text: string) => void
    onadd: () => void
    onremovelist?: (list: List) => void
    onback?: () => void
  }

  let {
    title,
    todos,
    today,
    list,
    removable = false,
    listName,
    who = () => undefined,
    expanded = null,
    draft,
    addable = true,
    empty,
    back = false,
    ontoggle,
    onflag,
    onexpand,
    onrename,
    onnotes,
    ondue,
    onremove,
    ondraft,
    onadd,
    onremovelist,
    onback
  }: Props = $props()

  // deleting a list deletes its todos: the id of the list the person has been asked about
  let asking = $state<number | null>(null)
  const confirming = $derived(list !== undefined && asking === list.id)

  let section: HTMLElement | undefined
  let deleteList = $state<HTMLElement>()

  /** Put the focus on the control a kit element holds (its button or its input), or on the element itself. */
  function focusIn(host: Element | null | undefined): void {
    const inner = host?.shadowRoot?.querySelector<HTMLElement>('button, input')
    ;(inner ?? (host as HTMLElement | null | undefined))?.focus()
  }

  /** Cancelling the alert puts the focus back on the button that asked. */
  async function kept(): Promise<void> {
    asking = null
    await tick()
    focusIn(deleteList)
  }

  // A todo leaves the list when it is ticked off, deleted, unflagged in Flagged or given no day in Today, and the focus
  // was on it (or in its details): it goes to the todo that takes its place, or to the field for the next one, never to
  // the page.
  let at: { id: number; index: number } | null = null
  function seen(e: FocusEvent): void {
    for (let el = e.target as Element | null; el && el !== section; el = el.parentElement) {
      const id = /^todos-item-(\d+)(-|$)/.exec(el.getAttribute('data-testid') ?? '')?.[1]
      if (id !== undefined) {
        at = { id: Number(id), index: todos.findIndex((t) => t.id === Number(id)) }
        return
      }
    }
  }
  function left(e: FocusEvent): void {
    if (e.relatedTarget instanceof Node && !section?.contains(e.relatedTarget)) at = null
  }
  $effect(() => {
    const ids = todos.map((t) => t.id)
    const was = untrack(() => at)
    if (!was || ids.includes(was.id)) return
    at = null
    void tick().then(() =>
      setTimeout(() => {
        const now = document.activeElement
        if (now && now !== document.body && now.isConnected) return // the person has gone elsewhere
        const next = ids[Math.min(was.index, ids.length - 1)]
        const target =
          next === undefined
            ? section?.querySelector('[data-testid="todos-new-input"]')
            : section?.querySelector(`[data-testid="todos-item-${next}-check"]`)
        focusIn(target)
      }, 0)
    )
  })
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<section class="list" aria-label={title} bind:this={section} onfocusin={seen} onfocusout={left}>
  <header class="bar">
    {#if back}
      <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <ui-button variant="plain" bar hit label="Back to the lists" onclick={onback} data-testid="todos-back">
        <ui-icon slot="icon" name="chevron.left"></ui-icon>
        Lists
      </ui-button>
    {/if}
    <span class="grow"></span>
    {#if list && removable}
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <ui-button bind:this={deleteList} variant="plain" bar destructive hit disabled={confirming} onclick={() => (asking = list.id)} data-testid="todos-delete-list">
        Delete List
      </ui-button>
    {/if}
  </header>
  <h1 class="ios-large-title" data-testid="todos-title">{title}</h1>
  <p class="count" data-testid="todos-count">{todos.length} {todos.length === 1 ? 'Todo' : 'Todos'}</p>
  {#if list && confirming}
    <ui-alert
      open
      destructive
      action-label="Delete"
      heading="Delete “{list.name}”?"
      message="Its todos are deleted with it."
      data-testid="todos-confirm"
      oncancel={() => void kept()}
      onconfirm={() => {
        asking = null
        onremovelist?.(list)
      }}
    ></ui-alert>
  {/if}
  <div class="scroll">
    {#if todos.length > 0}
      <ui-list variant="plain" label={title} data-testid="todos-items">
        <ui-section>
          {#each todos as todo (todo.id)}
            <TodoRow
              {todo}
              {today}
              listName={listName?.(todo)}
              addedBy={who(todo.added_by)}
              completedBy={who(todo.completed_by)}
              expanded={expanded === todo.id}
              ontoggle={() => ontoggle(todo)}
              onflag={() => onflag(todo)}
              onexpand={() => onexpand(todo)}
              onrename={(text) => onrename(todo, text)}
              onnotes={(notes) => onnotes(todo, notes)}
              ondue={(due) => ondue(todo, due)}
              onremove={() => onremove(todo)}
            />
          {/each}
        </ui-section>
      </ui-list>
    {:else}
      <ui-empty-state
        icon="checkmark"
        heading="No Todos"
        message={empty ?? (addable ? 'Type one below.' : 'Nothing has been completed yet.')}
        data-testid="todos-empty"
      ></ui-empty-state>
    {/if}
  </div>
  {#if addable}
    <div class="new">
      <Composer {draft} label="Todo Name" hint="New Todo" action="Add the todo" testid="todos-new" variant="inset" {ondraft} {onadd} />
    </div>
  {/if}
</section>

<style>
  .list {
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
    gap: 8px;
    min-height: 44px;
    padding: 0 12px;
  }
  .grow {
    flex: 1;
  }
  h1 {
    margin: 0;
    padding: 0 16px;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .count {
    margin: 0;
    padding: 0 16px 8px;
    font: var(--type-subheadline);
    letter-spacing: var(--tracking-subheadline);
    color: var(--label-secondary);
    font-variant-numeric: tabular-nums;
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    /* a focus ring on the last row, or on a control scrolled into view, is not cut by the edge */
    padding-bottom: 8px;
    scroll-padding-block: 8px;
  }
  .new {
    padding: 8px 0 12px;
    border-top: 1px solid var(--separator);
  }
</style>
