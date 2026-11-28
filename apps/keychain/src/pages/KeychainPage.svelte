<!-- @page KeychainPage — the whole app: the items of this machine's keychain, or the form that adds one, with the question before one is deleted, or why there is no keychain to show; driven by one window's Keychain state -->
<script lang="ts">
  import { tick } from 'svelte'
  import ItemForm from '../molecules/ItemForm.svelte'
  import ItemList from '../organisms/ItemList.svelte'
  import type { Keychain } from '../lib/keychain.svelte'

  interface Props {
    /** This window's state; the composition root builds it with the real `api` and `host`, a story with a fake. */
    keychain: Keychain
  }

  let { keychain }: Props = $props()

  $effect(() => {
    void keychain.load()
    return keychain.listen()
  })

  // the focus goes back to Add Item when the form closes (the form puts it in its first field)
  let list = $state<ItemList | undefined>()
  let opened = false
  $effect(() => {
    const open = keychain.form
    if (opened && !open) void tick().then(() => list?.focusOn('keychain-add'))
    opened = open
  })

  /** Delete the item the person was asked about; the focus goes to the item beside it, or to Add Item. */
  async function remove(): Promise<void> {
    const items = keychain.items
    const at = items.findIndex((item) => item.id === keychain.asking?.id)
    const beside = items[at + 1] ?? items[at - 1]
    const removed = await keychain.remove()
    await tick()
    list?.focusOn(removed && beside ? `keychain-item-${beside.id}-details` : removed ? 'keychain-add' : `keychain-item-${items[at]?.id}-remove`)
  }
</script>

<main class="app" data-testid="keychain-app">
  {#if !keychain.loaded}
    <div class="waiting">
      {#if !keychain.failure}<ui-spinner size="large" label="Opening the keychain" data-testid="keychain-loading"></ui-spinner>{/if}
    </div>
  {:else if !keychain.store.available}
    <div class="waiting">
      <ui-empty-state icon="lock" heading="No Keychain" message={keychain.store.problem} data-testid="keychain-unavailable"></ui-empty-state>
    </div>
  {:else if keychain.form}
    <ItemForm
      draft={keychain.draft}
      ready={keychain.ready}
      refused={keychain.refused}
      busy={keychain.adding}
      ondraft={(change) => keychain.edit(change)}
      onadd={() => void keychain.add()}
      oncancel={() => keychain.cancel()}
    />
  {:else}
    <div class="rest">
      <ItemList
        bind:this={list}
        items={keychain.items}
        password={(item) => keychain.password(item)}
        problem={(item) => keychain.problem(item)}
        busy={(item) => keychain.busy(item)}
        oncompose={() => keychain.compose()}
        onreveal={(item) => void keychain.reveal(item)}
        onhide={(item) => keychain.hide(item)}
        onremove={(item) => keychain.ask(item)}
      />
    </div>
  {/if}
  {#if keychain.asking}
    <ui-alert
      open
      destructive
      action-label="Delete"
      heading="Delete “{keychain.asking.service}”?"
      message="The password of “{keychain.asking.account}” is deleted from the keychain of this machine."
      data-testid="keychain-confirm"
      onconfirm={() => void remove()}
      oncancel={() => keychain.keep()}
    ></ui-alert>
  {/if}
  {#if keychain.form}
    <!-- the form's own question: with something typed, Cancel and Escape ask first (the kit puts the focus back on Cancel) -->
    <ui-action-sheet
      open={keychain.leaving}
      anchor="keychain-cancel"
      heading="You have unsaved changes."
      options={[
        { value: 'discard', label: 'Discard Changes', destructive: true },
        { value: 'keep', label: 'Keep Editing' }
      ]}
      onchoose={(e: CustomEvent<{ value: string }>) => (e.detail.value === 'discard' ? keychain.close() : (keychain.leaving = false))}
      oncancel={() => (keychain.leaving = false)}
      data-testid="keychain-discard"
    ></ui-action-sheet>
  {/if}
  <!-- why the last call failed (the host's sentence), whatever is in front; what the keychain refused is said at the form or the item -->
  {#if keychain.failure}
    <ui-banner tone="error" data-testid="keychain-failure">
      {keychain.failure}
      <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <ui-button slot="action" variant="plain" size="small" hit onclick={() => void keychain.load()} data-testid="keychain-retry">Retry</ui-button>
    </ui-banner>
  {/if}
</main>

<style>
  .app {
    display: flex;
    flex-direction: column;
    height: 100%;
    background: var(--bg);
    color: var(--label);
    font: var(--type-body);
  }
  .rest {
    flex: 1;
    min-height: 0;
  }
  .waiting {
    flex: 1;
    display: grid;
    place-items: center;
    padding: 16px;
  }
</style>
