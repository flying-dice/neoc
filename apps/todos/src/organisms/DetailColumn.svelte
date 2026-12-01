<!-- @organism DetailColumn — the open todo: its title and notes, kept as typed; Due (opens the Due sheet), Flagged and its list; Delete Todo in red. On a stack, the failed-change banner is over its foot -->
<script lang="ts">
  import { untrack } from 'svelte'
  import IconTile from '../atoms/IconTile.svelte'
  import { BlockFooter, BlockTitle, Link, List, ListItem, NavLeft, NavTitle, Navbar, Page } from 'framework7-svelte'
  import Banner from '../molecules/Banner.svelte'
  import StateMessage from '../molecules/StateMessage.svelte'
  import { dueLabel, isOverdue } from '../lib/dates'
  import { checkNotes, checkTitle } from '../lib/rules'
  import type { Todos } from '../lib/todos.svelte'

  interface Props {
    todos: Todos
    /** One column at a time: a back button to the todos, and the banner shows here too. */
    compact: boolean
  }

  let { todos, compact }: Props = $props()

  const todo = $derived(todos.todo)
  const list = $derived(todo ? todos.listOf(todo) : undefined)

  // what is typed, kept at once (decision 004): a pause in typing saves it, and so does leaving the field
  let title = $state('')
  let notes = $state('')
  // the field being typed in: a change from elsewhere (an agent, another window) reaches only the others
  let typing: 'title' | 'notes' | null = null
  let shownId: number | null = null
  let editing: VosApp.Todos.Todo | null = null
  let timer: ReturnType<typeof setTimeout> | undefined
  $effect.pre(() => {
    const id = todo?.id ?? null
    const next = { title: todo?.title ?? '', notes: todo?.notes ?? '' }
    untrack(() => {
      const other = id !== shownId
      // what was typed in the todo shown before is kept before its fields are let go
      if (other && timer !== undefined && editing) {
        clearTimeout(timer)
        timer = undefined
        void todos.rename(editing, title)
        void todos.annotate(editing, notes)
      }
      shownId = id
      editing = todo
      if (other || typing !== 'title') title = next.title
      if (other || typing !== 'notes') notes = next.notes
    })
  })

  const titleError = $derived(checkTitle(title))
  const notesError = $derived(checkNotes(notes))
  const titleBlank = $derived(title.trim() === '')

  const save = (): void => {
    clearTimeout(timer)
    timer = undefined
    if (!todo) return
    void todos.rename(todo, title)
    void todos.annotate(todo, notes)
  }
  const later = (): void => {
    clearTimeout(timer)
    timer = setTimeout(save, 600)
  }
  /** Leaving the title: saved, and a blank one gives way to the old title again. */
  const leaveTitle = (): void => {
    typing = null
    save()
    if (todo && (titleBlank || titleError !== null)) title = todo.title
  }
  const leaveNotes = (): void => {
    typing = null
    save()
  }
  $effect(() => () => clearTimeout(timer))

  /** Grow a text area with what it holds. */
  function grow(node: HTMLTextAreaElement, _value: string): { update(value: string): void } {
    const fit = (): void => {
      node.style.height = 'auto'
      node.style.height = `${node.scrollHeight}px`
    }
    queueMicrotask(fit)
    return { update: () => queueMicrotask(fit) }
  }
</script>

<Page name="detail" data-testid="todos-detail">
  <Navbar outline={false}>
    <NavLeft>
      {#if compact}
        <Link onClick={() => todos.back()} role="button" aria-label="Back to {todos.title}" data-testid="todos-detail-back">
          <i class="icon icon-back" aria-hidden="true"></i><span class="back-text">{todos.title}</span>
        </Link>
      {/if}
    </NavLeft>
    <NavTitle>{todo ? 'Details' : ''}</NavTitle>
  </Navbar>

  {#if todo}
    <div class="detail">
      <section>
        <div class="card">
          <textarea
            class="field title"
            class:invalid={titleError !== null}
            rows="1"
            placeholder="Title"
            aria-label="Title"
            aria-invalid={titleError !== null}
            aria-describedby="todos-title-footer"
            value={title}
            use:grow={title}
            onfocus={() => (typing = 'title')}
            oninput={(event) => {
              title = event.currentTarget.value
              later()
            }}
            onblur={leaveTitle}
            onkeydown={(event) => {
              if (event.key === 'Enter' && !event.shiftKey && !event.isComposing) {
                event.preventDefault()
                event.currentTarget.blur()
              }
            }}
            data-testid="todos-detail-title"
          ></textarea>
        </div>
        {#if titleError !== null || titleBlank}
          <BlockFooter id="todos-title-footer" class={titleError !== null ? 'error' : ''} data-testid="todos-title-footer"
            >{titleError ?? 'A todo needs a title. The old one comes back if you leave this blank.'}</BlockFooter
          >
        {/if}
      </section>

      <section aria-labelledby="todos-notes-header">
        <BlockTitle id="todos-notes-header">Notes</BlockTitle>
        <!-- long-form text on the primary background: the card is white in light, the row fill in dark -->
        <div class="card">
          <textarea
            class="field notes"
            class:invalid={notesError !== null}
            rows="1"
            placeholder="Add notes"
            aria-label="Notes"
            aria-invalid={notesError !== null}
            aria-describedby={notesError !== null ? 'todos-notes-footer' : undefined}
            value={notes}
            use:grow={notes}
            onfocus={() => (typing = 'notes')}
            oninput={(event) => {
              notes = event.currentTarget.value
              later()
            }}
            onblur={leaveNotes}
            data-testid="todos-detail-notes"
          ></textarea>
        </div>
        {#if notesError !== null}
          <BlockFooter id="todos-notes-footer" class="error" data-testid="todos-notes-footer">{notesError}</BlockFooter>
        {/if}
      </section>

      <section aria-labelledby="todos-details-header">
        <BlockTitle id="todos-details-header">Details</BlockTitle>
        <List inset strong dividersIos class="props">
          <ListItem link title="Due" onClick={() => todos.openDue(todo)} data-testid="todos-detail-due">
            <span slot="media"><IconTile color="red" icon="calendar" /></span>
            <span slot="after" class:overdue={!todo.done && isOverdue(todo.due, todos.today)}>
              {todo.due === '' ? 'None' : dueLabel(todo.due, todos.today, 'en-GB')}{#if !todo.done && isOverdue(todo.due, todos.today)}<span class="sr"
                  >, overdue</span
                >{/if}
            </span>
          </ListItem>
          <li class="flag">
            <div class="item-content">
              <div class="item-media"><IconTile color="orange" icon="flag_fill" /></div>
              <div class="item-inner">
                <label class="item-title" for="todos-flag">Flagged</label>
                <div class="item-after">
                  <label class="toggle switch">
                    <input
                      id="todos-flag"
                      type="checkbox"
                      role="switch"
                      checked={todo.flagged}
                      onchange={(event) => void todos.setFlag(todo, event.currentTarget.checked)}
                      data-testid="todos-detail-flag"
                    />
                    <span class="toggle-icon"></span>
                  </label>
                </div>
              </div>
            </div>
          </li>
          <li data-testid="todos-detail-list">
            <div class="item-content">
              <div class="item-media"><IconTile color={list?.color ?? 'blue'} icon="list_bullet" /></div>
              <div class="item-inner">
                <div class="item-title">List</div>
                <div class="item-after"><span class="list-name">{list?.name ?? ''}</span></div>
              </div>
            </div>
          </li>
        </List>
      </section>

      <List inset strong class="delete">
        <li><button type="button" class="list-button color-red" onclick={() => todos.remove(todo)} data-testid="todos-detail-delete">Delete Todo</button></li>
      </List>
    </div>
  {:else if todos.loaded}
    <StateMessage icon="list_bullet" title="No Todo Selected" message="Choose a todo to see its details." testid="todos-none-selected" />
  {/if}

  {#if compact && todos.failure !== null}
    <div class="float"><Banner message={todos.failure} onretry={() => void todos.retry()} /></div>
  {/if}
</Page>

<style>
  .detail {
    display: flex;
    flex-direction: column;
    gap: 24px;
    padding: 8px 16px 24px;
    min-width: 0;
  }
  section {
    min-width: 0;
  }
  .card {
    background: var(--todos-row);
    border-radius: 10px;
    overflow: hidden;
  }
  .field {
    display: block;
    box-sizing: border-box;
    width: 100%;
    min-height: 44px;
    padding: 11px 16px;
    border: 0;
    margin: 0;
    resize: none;
    overflow: hidden;
    background: transparent;
    font: inherit;
    font-size: 17px;
    line-height: 22px;
    color: var(--todos-label);
    overflow-wrap: anywhere;
  }
  .field::placeholder {
    color: var(--todos-label2);
  }
  .field.invalid {
    color: var(--todos-red);
  }
  .detail :global(.block-title) {
    margin: 0 16px 8px;
    font-size: 13px;
    line-height: 16px;
    font-weight: 400;
    text-transform: uppercase;
    color: var(--todos-label2);
  }
  .detail :global(.block-footer) {
    margin: 8px 0 0;
    font-size: 13px;
    line-height: 18px;
  }
  .detail :global(.block-footer.error) {
    color: var(--todos-red);
  }
  .detail :global(.list) {
    margin: 0;
    --f7-list-inset-side-margin: 0px;
    --f7-list-item-media-margin: 12px;
    --f7-list-item-padding-vertical: 7px;
  }
  .detail :global(.item-title) {
    flex: none;
  }
  .detail :global(.item-after) {
    min-width: 0;
    flex-shrink: 1;
  }
  .flag {
    --f7-list-item-padding-vertical: 6px;
  }
  .list-name {
    display: block;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .overdue {
    color: var(--todos-red);
    font-weight: 600;
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
  /* Framework7's switch, its native box kept reachable from the keyboard (Framework7 hides it) */
  .switch {
    position: relative;
  }
  .switch input[type='checkbox'] {
    display: block;
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    margin: 0;
    opacity: 0;
    z-index: 1;
    cursor: pointer;
  }
  .switch:focus-within {
    outline: 2px solid var(--f7-theme-color);
    outline-offset: 2px;
    border-radius: 16px;
  }
  /* Framework7's list button as a real button: reachable and pressable from the keyboard */
  .detail :global(.list-button) {
    display: block;
    width: 100%;
    border: 0;
    margin: 0;
    background: none;
    font: inherit;
    font-size: 17px;
    line-height: var(--f7-list-item-min-height);
    cursor: pointer;
  }
  .back-text {
    max-width: 160px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .float {
    position: absolute;
    left: 16px;
    right: 16px;
    bottom: 16px;
    z-index: 600;
  }
</style>
