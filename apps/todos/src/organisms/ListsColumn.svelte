<!-- @organism ListsColumn — the sidebar: Lists as a large title, the five smart lists as cards with their counts, My Lists with each list's colour and open todos, and New List at the foot; the first screen of the stack when narrow -->
<script lang="ts">
  import IconTile from '../atoms/IconTile.svelte'
  import Glyph from '../atoms/Glyph.svelte'
  import { Link, List, ListItem, Navbar, Page, Toolbar } from 'framework7-svelte'
  import SmartCard from '../molecules/SmartCard.svelte'
  import StateMessage from '../molecules/StateMessage.svelte'
  import { markCurrent } from '../lib/a11y'
  import { SMART, listView, sameView, smart } from '../lib/views'
  import type { Todos } from '../lib/todos.svelte'

  interface Props {
    todos: Todos
    /** One column at a time: rows lead on, with a chevron, and none stays chosen. */
    compact: boolean
    /** A list was chosen (the overlay it is shown in closes). */
    onchoose: () => void
    /** New List was pressed (the overlay it is shown in closes first). */
    onnewlist: () => void
  }

  let { todos, compact, onchoose, onnewlist }: Props = $props()

  const choose = (view: Parameters<Todos['choose']>[0]): void => {
    todos.choose(view)
    onchoose()
  }
</script>

<Page name="lists" class="todos-lists-page" data-testid="todos-lists">
  <Navbar large outline={false} title="Lists" titleLarge="Lists" />
  <!-- always there (Framework7 moves a page's toolbar, out of Svelte's reach), hidden when nothing loaded -->
  <Toolbar bottom class="foot {todos.loadFailure !== null && !todos.loaded ? 'absent' : ''}" outline>
    <Link onClick={onnewlist} class="new-list" role="button" data-testid="todos-new-list">
      <Glyph name="plus_circle_fill" size={22} /><span>New List</span>
    </Link>
  </Toolbar>
  {#if todos.loadFailure !== null && !todos.loaded}
    <StateMessage
      icon="exclamationmark_triangle"
      title="Todos Didn’t Load"
      message={todos.loadFailure}
      action="Try Again"
      onaction={() => void todos.retry()}
      testid="todos-lists-failure"
    />
  {:else}
    <div class="cards">
      {#each SMART as s (s.id)}
        <SmartCard
          name={s.name}
          icon={s.icon}
          tile={s.tile}
          count={todos.counts[s.id]}
          selected={!compact && sameView(todos.view, smart(s.id))}
          onchoose={() => choose(smart(s.id))}
          testid="todos-smart-{s.id}"
        />
      {/each}
    </div>
    {#if todos.loaded && todos.lists.length === 0}
      <p class="no-lists" data-testid="todos-no-lists">Add a list to keep todos in.</p>
    {:else if todos.lists.length > 0}
      <section class="mine" aria-labelledby="todos-my-lists" use:markCurrent>
        <h2 id="todos-my-lists">My Lists</h2>
        <List inset strong dividersIos noChevron={!compact}>
          {#each todos.lists as list (list.id)}
            {@const count = todos.remaining.get(list.id) ?? 0}
            <ListItem
              link
              title={list.name}
              after={String(count)}
              selected={!compact && sameView(todos.view, listView(list.id))}
              onClick={() => choose(listView(list.id))}
              data-testid="todos-list-{list.id}"
            >
              <span slot="media"><IconTile color={list.color} icon="list_bullet" /></span>
            </ListItem>
          {/each}
        </List>
      </section>
    {/if}
  {/if}
</Page>

<style>
  .cards {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: 10px;
    padding: 11px 16px 0;
  }
  .no-lists {
    margin: 22px 24px 0;
    font-size: 15px;
    line-height: 20px;
    color: var(--todos-label2);
  }
  .mine {
    margin-top: 22px;
    padding-bottom: 12px;
  }
  h2 {
    margin: 0 24px 8px;
    font-size: 17px;
    line-height: 20px;
    font-weight: 600;
    color: var(--todos-label);
  }
  .mine :global(.list) {
    margin-top: 0;
    margin-bottom: 0;
    --f7-list-item-padding-vertical: 7px;
    --f7-list-inset-side-margin: 16px;
    --f7-list-item-media-margin: 12px;
    --f7-list-item-min-height: 44px;
  }
  /* a name longer than the row is cut with an ellipsis */
  .mine :global(.item-title) {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .mine :global(.item-after) {
    font-variant-numeric: tabular-nums;
  }
  /* the open list: a full-width tint row with white text */
  .mine :global(a.item-link.item-selected) {
    background-color: var(--todos-selection);
  }
  .mine :global(a.item-selected :is(.item-title, .item-after)) {
    color: #fff;
  }
  :global(.todos-app .todos-lists-page .foot) {
    --f7-toolbar-height: 50px;
    --f7-toolbar-bg-color: var(--todos-grouped);
  }
  :global(.todos-app .todos-lists-page .foot.absent) {
    display: none;
  }
  :global(.todos-app .todos-lists-page .foot .toolbar-inner) {
    padding: 0 24px;
    justify-content: flex-start;
  }
  :global(.todos-app .todos-lists-page .new-list) {
    gap: 4px;
    color: var(--f7-theme-color);
    font-size: 17px;
    font-weight: 600;
    min-height: 44px;
  }
</style>
