<!-- @organism TodosColumn — the todos of the chosen list: its name as a large title with a count, the rows on one inset card, the new-todo field at the foot, More (Delete List…) inside a list, and the failed-change banner over the foot -->
<script lang="ts">
  import Glyph from '../atoms/Glyph.svelte'
  import { Link, List, ListItem, Navbar, Page, Popover, Preloader, Toolbar } from 'framework7-svelte'
  import Banner from '../molecules/Banner.svelte'
  import StateMessage from '../molecules/StateMessage.svelte'
  import TodoRow from '../molecules/TodoRow.svelte'
  import { dueLabel, isOverdue } from '../lib/dates'
  import { drive } from '../lib/modals'
  import { plural } from '../lib/rules'
  import type { Todos } from '../lib/todos.svelte'

  interface Props {
    todos: Todos
    /** One column at a time: a back button to the Lists, rows lead on with a chevron. */
    compact: boolean
    /** The Lists are hidden behind a button (700–899 points wide). */
    sidebarButton: boolean
    onshowlists: () => void
  }

  let { todos, compact, sidebarButton, onshowlists }: Props = $props()

  let menuOpen = $state(false)
  let menu = $state<Popover | undefined>()
  $effect(() => drive(menu, menuOpen, '.todos-more'))
  // the menu belongs to a list that can be deleted: it goes when that changes
  $effect(() => {
    if (!todos.canDeleteList) menuOpen = false
  })

  const visible = $derived(todos.todos)
  const showsComposer = $derived(todos.loaded && todos.addable)

  /** Return adds from the field. */
  const onkeydown = (event: KeyboardEvent): void => {
    if (event.key === 'Enter' && !event.isComposing) {
      event.preventDefault()
      void todos.add()
    }
  }
</script>

<Page name="todos" class="todos-list-page {showsComposer ? 'composing' : ''}" data-testid="todos-todos">
  <Navbar large outline={false} title={todos.loaded ? todos.title : ''} titleLarge={todos.loaded ? todos.title : ''}>
    <!-- in the bar's own slots, so they come before the title as Framework7 lays a bar out -->
    <svelte:fragment slot="left">
      {#if compact}
        <Link onClick={() => todos.back()} role="button" aria-label="Back to Lists" data-testid="todos-list-back">
          <i class="icon icon-back" aria-hidden="true"></i><span>Lists</span>
        </Link>
      {:else if sidebarButton}
        <Link iconOnly onClick={onshowlists} role="button" aria-label="Show Lists" data-testid="todos-show-lists">
          <Glyph name="sidebar_left" size={22} />
        </Link>
      {/if}
    </svelte:fragment>
    <svelte:fragment slot="right">
      {#if todos.canDeleteList}
        <Link
          iconOnly
          class="todos-more"
          onClick={() => (menuOpen = true)}
          role="button"
          aria-haspopup="menu"
          aria-expanded={menuOpen}
          aria-label="More for list"
          data-testid="todos-more"
        >
          <Glyph name="ellipsis_circle" size={22} />
        </Link>
      {/if}
    </svelte:fragment>
  </Navbar>

  <!-- always there (Framework7 moves a page's toolbar, out of Svelte's reach), hidden where nothing can be added -->
  <Toolbar bottom class="composer {showsComposer ? '' : 'absent'}" outline>
    <span class="plus" class:ready={todos.canAdd}><Glyph name="plus_circle_fill" size={22} /></span>
    <input
      type="text"
      class="draft"
      class:invalid={todos.draftError !== null}
      placeholder="New Todo in {todos.target?.name ?? ''}"
      aria-label="New Todo in {todos.target?.name ?? ''}"
      aria-invalid={todos.draftError !== null}
      aria-describedby={todos.draftError !== null ? 'todos-draft-error' : undefined}
      value={todos.draft}
      oninput={(event) => (todos.draft = event.currentTarget.value)}
      {onkeydown}
      data-testid="todos-new-input"
    />
    <Link
      class="add {todos.canAdd ? '' : 'disabled'}"
      onClick={() => void todos.add()}
      role="button"
      aria-label="Add todo"
      aria-disabled={!todos.canAdd}
      data-testid="todos-add">Add</Link
    >
  </Toolbar>

  {#if todos.loadFailure !== null && !todos.loaded}
    <StateMessage
      icon="exclamationmark_triangle"
      title="Todos Didn’t Load"
      message={todos.loadFailure}
      action="Try Again"
      onaction={() => void todos.retry()}
      testid="todos-failure"
    />
  {:else if !todos.loaded}
    <div class="loading" role="status" data-testid="todos-loading">
      <Preloader aria-hidden="true" /><span class="label">Loading todos</span>
    </div>
  {:else}
    <p class="count" data-testid="todos-count">{plural(visible.length, 'Todo', 'Todos')}</p>
    {#if visible.length === 0}
      <div class="empty">
        <StateMessage
          icon={todos.lists.length === 0 ? 'list_bullet' : 'checkmark_circle'}
          title={todos.lists.length === 0 ? 'No Lists' : 'No Todos'}
          message={todos.emptyMessage}
          testid="todos-empty"
        />
      </div>
    {:else}
      <div class="rows">
        <List inset strong dividersIos>
          {#each visible as todo (todo.id)}
            <TodoRow
              {todo}
              listName={todos.mixed ? todos.listName(todo) : ''}
              day={dueLabel(todo.due, todos.today, 'en-GB')}
              overdue={!todo.done && isOverdue(todo.due, todos.today)}
              selected={!compact && todos.selected === todo.id}
              {compact}
              ontoggle={() => void todos.toggle(todo)}
              onopen={() => todos.open(todo)}
            />
          {/each}
        </List>
      </div>
    {/if}
  {/if}

  {#if todos.failure !== null || todos.draftError !== null}
    <div class="float">
      {#if todos.draftError !== null}
        <p class="draft-error" id="todos-draft-error" data-testid="todos-draft-error">{todos.draftError}</p>
      {/if}
      {#if todos.failure !== null}
        <Banner message={todos.failure} onretry={() => void todos.retry()} />
      {/if}
    </div>
  {/if}

  <Popover bind:this={menu} containerEl=".todos-app" closeOnEscape class="todos-menu" onPopoverClosed={() => (menuOpen = false)} data-testid="todos-menu">
    <List>
      <ListItem
        link
        noChevron
        title="Delete List…"
        class="danger"
        onClick={() => {
          menuOpen = false
          todos.askDeleteList()
        }}
        data-testid="todos-menu-delete-list"
      >
        <span slot="after"><Glyph name="trash" size={20} /></span>
      </ListItem>
    </List>
  </Popover>
</Page>

<style>
  :global(.todos-app .todos-list-page .title-large-text) {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .count {
    margin: 0 24px 7px;
    font-size: 13px;
    line-height: 18px;
    color: var(--todos-label2);
  }
  .rows {
    padding-bottom: 16px;
  }
  .rows :global(.list) {
    margin-top: 0;
    margin-bottom: 0;
    --f7-list-inset-side-margin: 16px;
  }
  .empty {
    height: calc(100% - 100px);
  }
  .loading {
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    color: var(--todos-label2);
  }
  .label {
    font-size: 15px;
  }
  /* the new-todo field: on the primary background at the foot, Add trailing */
  :global(.todos-app .todos-list-page .composer) {
    --f7-toolbar-height: 50px;
    --f7-toolbar-bg-color: var(--todos-elevated);
  }
  :global(.todos-app .todos-list-page .composer.absent) {
    display: none;
  }
  :global(.todos-app .todos-list-page .composer .toolbar-inner) {
    padding: 0 16px;
    gap: 8px;
    justify-content: flex-start;
  }
  .plus {
    flex: none;
    display: inline-flex;
    color: var(--todos-label3);
  }
  .plus.ready {
    color: var(--f7-theme-color);
  }
  .draft {
    flex: 1;
    min-width: 0;
    height: 44px;
    border: 0;
    padding: 0;
    background: none;
    font: inherit;
    font-size: 17px;
    color: var(--todos-label);
    text-overflow: ellipsis;
  }
  .draft::placeholder {
    color: var(--todos-label2);
  }
  .draft.invalid {
    color: var(--todos-red);
  }
  :global(.todos-app .todos-list-page .composer .add) {
    flex: none;
    min-width: 44px;
    min-height: 44px;
    justify-content: center;
    font-size: 17px;
    font-weight: 600;
    color: var(--f7-theme-color);
  }
  :global(.todos-app .todos-list-page .composer .add.disabled) {
    opacity: 1;
    color: var(--todos-label3);
  }
  /* the banner (and a too-long title's sentence) over the foot of the column, above the field */
  .float {
    position: absolute;
    left: 16px;
    right: 16px;
    bottom: 16px;
    z-index: 600;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  :global(.todos-app .todos-list-page.composing) .float {
    bottom: 66px;
  }
  .draft-error {
    margin: 0;
    padding: 8px 14px;
    border-radius: 10px;
    background: var(--todos-row);
    color: var(--todos-red);
    font-size: 13px;
    line-height: 18px;
  }
  :global(.todos-app .todos-menu .danger :is(.item-title, .item-after)) {
    color: var(--todos-red);
  }
</style>
