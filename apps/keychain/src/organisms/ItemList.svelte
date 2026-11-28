<!-- @organism ItemList — the items of the keychain the app shows under the large title Keychain: each with the button that opens its details (its password, shown on request, and the way to delete it), and the way to add one -->
<script lang="ts">
  type Item = VosApp.Keychain.Item
  import ItemRow from '../molecules/ItemRow.svelte'
  import { itemsSummary } from '../lib/format'

  interface Props {
    items: readonly Item[]
    /** The password of an item, while it is shown. */
    password: (item: Item) => string | null
    /** Why the password of an item could not be shown. */
    problem: (item: Item) => string | null
    /** Whether a call is in flight for an item. */
    busy: (item: Item) => boolean
    /** Open the form that adds an item. */
    oncompose: () => void
    onreveal: (item: Item) => void
    onhide: (item: Item) => void
    onremove: (item: Item) => void
  }

  let { items, password, problem, busy, oncompose, onreveal, onhide, onremove }: Props = $props()

  // the items whose details are open; a password is forgotten when its details close
  let open = $state.raw<ReadonlySet<number>>(new Set())
  function toggle(item: Item): void {
    const next = new Set(open)
    if (next.delete(item.id)) onhide(item)
    else next.add(item.id)
    open = next
  }

  let section: HTMLElement | undefined

  /** Put the focus on the control with this test id (the row that opened the form), or on Add Item when it is gone. */
  export function focusOn(testid: string): void {
    const find = (id: string): HTMLElement | null | undefined => section?.querySelector<HTMLElement>(`[data-testid="${id}"]`)
    const target = find(testid) ?? find('keychain-add')
    if (target && 'focusRow' in target) (target as HTMLElement & { focusRow(): void }).focusRow()
    else target?.shadowRoot?.querySelector('button')?.focus()
  }
</script>

<section class="items" aria-label="Items" bind:this={section}>
  <div class="bar">
    <h1 class="ios-large-title">Keychain</h1>
    {#if items.length > 0}<p class="summary" data-testid="keychain-items-summary">{itemsSummary(items.length)}</p>{/if}
  </div>
  <div class="fields">
    {#if items.length > 0}
      <ui-list variant="inset" label="Items" data-testid="keychain-items">
        <ui-section>
          {#each items as item (item.id)}
            <ItemRow
              {item}
              password={password(item)}
              problem={problem(item)}
              busy={busy(item)}
              expanded={open.has(item.id)}
              onexpand={() => toggle(item)}
              onreveal={() => onreveal(item)}
              onhide={() => onhide(item)}
              onremove={() => onremove(item)}
            />
          {/each}
          <ui-row heading="Add Item…" action tappable onpress={oncompose} data-testid="keychain-add"></ui-row>
        </ui-section>
      </ui-list>
    {:else}
      <ui-empty-state
        icon="lock"
        heading="No Items"
        message="Items you add appear here: a password to keep, or one this machine has already."
        data-testid="keychain-empty"
      >
        <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
        <ui-button slot="action" variant="filled" hit onclick={oncompose} data-testid="keychain-add">Add Item…</ui-button>
      </ui-empty-state>
    {/if}
  </div>
</section>

<style>
  .items {
    box-sizing: border-box;
    height: 100%;
    /* the top clears the window's grabber, which the shell draws over the frame */
    padding-top: 28px;
    display: flex;
    flex-direction: column;
  }
  .bar {
    padding: 0 16px 8px;
  }
  h1 {
    margin: 0;
  }
  .summary {
    margin: 0;
    font: var(--type-footnote);
    letter-spacing: var(--tracking-footnote);
    color: var(--label-secondary);
  }
  .fields {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    --list-inset: 16px;
    padding: 8px 0 16px;
    /* a control the focus scrolls into view keeps its ring inside the box */
    scroll-padding: 16px;
  }
</style>
