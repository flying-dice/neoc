<!-- @page TodosPage — the whole app: the lists beside the todos of the one that is shown, or one of the two in a narrow window; driven by one window's Todos state -->
<script lang="ts">
  import { tick } from 'svelte'
  import ListSidebar from '../organisms/ListSidebar.svelte'
  import TodoList from '../organisms/TodoList.svelte'
  import type { Todos } from '../lib/todos.svelte'
  import type { View } from '../lib/views'

  interface Props {
    /** This window's state; the composition root builds it with the real `api` and `host`, a story with a fake. */
    todos: Todos
  }

  let { todos }: Props = $props()

  // in a window too narrow for both, the split view shows one column: the kit says when, the same for every app
  let narrow = $state(false)
  // where several lists' todos are together, each says which list it is in
  const gathered = $derived(todos.view.kind === 'smart' && todos.lists.length > 1)

  // what the empty list says: where nothing can be added, either nothing is done yet, or there is no list to put a todo in
  const empty = $derived(
    todos.addable || (todos.view.kind === 'smart' && todos.view.id === 'completed') ? undefined : 'Add a list to keep todos in.'
  )

  let app: HTMLElement | undefined

  /** Put the focus on a row of the lists (the kit moves it to the column that comes to the front, not to the row). */
  async function focusRow(testid: string): Promise<void> {
    await tick()
    // after the kit has moved the focus to the column
    setTimeout(() => app?.querySelector<HTMLElement & { focusRow?: () => void }>(`[data-testid="${testid}"]`)?.focusRow?.(), 0)
  }
  const rowOf = (view: View): string => (view.kind === 'smart' ? `todos-smart-${view.id}` : `todos-list-${view.id}`)

  /** Step back in a narrow window, to the row the person came from. */
  function back(): void {
    const from = rowOf(todos.view)
    todos.back()
    void focusRow(from)
  }

  /** A list was deleted: the button the person was on is gone, and the window is on All. */
  async function removeList(list: VosApp.Todos.List): Promise<void> {
    await todos.removeList(list)
    void focusRow(rowOf(todos.view))
  }

  $effect(() => {
    void todos.load()
    return todos.listen()
  })
</script>

<main class="todos" bind:this={app} data-testid="todos-app">
  <ui-split-view column={todos.browsing ? 'sidebar' : 'detail'} oncollapsedchange={(e) => (narrow = e.detail.collapsed)}>
    <div slot="sidebar">
      <ListSidebar
        lists={todos.lists}
        counts={todos.counts}
        remaining={todos.remaining}
        selected={narrow ? undefined : todos.view}
        draft={todos.listDraft}
        onselect={(view) => todos.select(view)}
        ondraft={(name) => (todos.listDraft = name)}
        onadd={() => void todos.addList()}
      />
    </div>
    <div>
      <TodoList
        title={todos.title}
        todos={todos.todos}
        today={todos.today}
        list={todos.list}
        removable={todos.lists.length > 1}
        listName={gathered ? (todo) => todos.listName(todo) : undefined}
        who={(id) => todos.who(id)}
        expanded={todos.expanded}
        draft={todos.draft}
        addable={todos.addable}
        empty={empty}
        back={narrow}
        ontoggle={(todo) => void todos.toggle(todo)}
        onflag={(todo) => void todos.flag(todo)}
        onexpand={(todo) => todos.expand(todo)}
        onrename={(todo, title) => void todos.rename(todo, title)}
        onnotes={(todo, notes) => void todos.annotate(todo, notes)}
        ondue={(todo, due) => void todos.schedule(todo, due)}
        onremove={(todo) => void todos.remove(todo)}
        ondraft={(text) => (todos.draft = text)}
        onadd={() => void todos.add()}
        onremovelist={(list) => void removeList(list)}
        onback={back}
      />
    </div>
  </ui-split-view>
  <!-- why the last call failed (the backend's own sentence, or the host's), whichever column is in front -->
  {#if todos.failure}
    <ui-banner tone="error" data-testid="todos-failure">
      {todos.failure}
      <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <ui-button slot="action" variant="plain" size="small" hit onclick={() => void todos.load()} data-testid="todos-retry">Retry</ui-button>
    </ui-banner>
  {/if}
</main>

<style>
  .todos {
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
