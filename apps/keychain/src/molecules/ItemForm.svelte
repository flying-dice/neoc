<!-- @molecule ItemForm — the next item as it is typed, as a sheet of iPadOS is: Cancel, New Item and Add in its bar, then a row each for what the password is for, whose it is and the password itself, and what the keychain refused in the footer under the rows; Add cannot be pressed until there is something to add, Escape is Cancel, and the first field has the focus when it opens -->
<script lang="ts">
  import { onMount } from 'svelte'
  import type { ItemDraft } from '../lib/keychain.svelte'

  interface Props {
    /** What is typed so far. */
    draft: ItemDraft
    /** There is something to add: a service and an account. */
    ready: boolean
    /** The backend's word on the item that was sent and not added (the keychain has a password for it already). */
    refused?: string | null
    /** The item is being added: the machine may be asking its person. */
    busy?: boolean
    ondraft: (change: Partial<ItemDraft>) => void
    onadd: () => void
    /** Cancel, or Escape: the page leaves the form, or asks first when something was typed. */
    oncancel: () => void
  }

  let { draft, ready, refused = null, busy = false, ondraft, onadd, oncancel }: Props = $props()

  const valueOf = (e: Event): string => (e.currentTarget as unknown as { value: string }).value

  // the focus goes into the form when it opens: to its first field, once the kit has drawn it
  let service = $state<(HTMLElement & { updateComplete: Promise<unknown> }) | undefined>()
  onMount(async () => {
    await service?.updateComplete
    service?.shadowRoot?.querySelector('input')?.focus()
  })
</script>

<!-- Escape is Cancel while the focus is in the form (a modal's own Escape, the alert's or the sheet's, is not in it) -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<form
  class="item"
  novalidate
  aria-label="New Item"
  data-testid="keychain-form"
  onkeydown={(e) => {
    if (e.key === 'Escape' && !e.isComposing && !e.defaultPrevented) {
      e.preventDefault()
      oncancel()
    }
  }}
  onsubmit={(e) => {
    e.preventDefault()
    if (ready && !busy) onadd()
  }}
>
  <header class="bar">
    <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <ui-button id="keychain-cancel" variant="plain" bar hit onclick={oncancel} data-testid="keychain-new-cancel">Cancel</ui-button>
    <h1>New Item</h1>
    <span class="end">
      {#if busy}<ui-spinner label="Adding the item" data-testid="keychain-new-busy"></ui-spinner>{/if}
      <ui-button type="submit" variant="plain" bar confirm hit disabled={!ready} data-testid="keychain-new-add">Add</ui-button>
    </span>
  </header>
  <div class="fields">
  <ui-list variant="inset" label="A new item">
    <ui-section
      footer={refused ?? 'Leave the password empty for an item the keychain has already.'}
      footer-tone={refused ? 'error' : 'note'}
      data-testid="keychain-new-form"
    >
      <ui-row>
        <span class="key">Service</span>
        <ui-text-field
          variant="bare"
          label="Service"
          placeholder="router.home"
          autocomplete="off"
          autocapitalize="off"
          enterkeyhint="next"
          maxlength={200}
          bind:this={service}
          value={draft.service}
          oninput={(e) => ondraft({ service: valueOf(e) })}
          data-testid="keychain-new-service"
        ></ui-text-field>
      </ui-row>
      <ui-row>
        <span class="key">Account</span>
        <ui-text-field
          variant="bare"
          label="Account"
          placeholder="admin"
          autocomplete="off"
          autocapitalize="off"
          enterkeyhint="next"
          maxlength={200}
          value={draft.account}
          oninput={(e) => ondraft({ account: valueOf(e) })}
          data-testid="keychain-new-account"
        ></ui-text-field>
      </ui-row>
      <ui-row>
        <span class="key">Password</span>
        <ui-text-field
          variant="bare"
          type="password"
          label="Password"
          description={refused ?? undefined}
          placeholder="Optional"
          autocomplete="new-password"
          autocapitalize="off"
          enterkeyhint="done"
          maxlength={4000}
          invalid={refused !== null}
          value={draft.password}
          oninput={(e) => ondraft({ password: valueOf(e) })}
          data-testid="keychain-new-password"
        ></ui-text-field>
      </ui-row>
    </ui-section>
  </ui-list>
  </div>
</form>

<style>
  .item {
    box-sizing: border-box;
    height: 100%;
    /* the top clears the window's grabber, which the shell draws over the frame */
    padding-top: 28px;
    display: flex;
    flex-direction: column;
  }
  .bar {
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    align-items: center;
    gap: 8px;
    /* a bar item draws 4px inside its box: 12 + 4 keeps its text 16 from the edge */
    padding: 0 12px 8px;
    border-bottom: 1px solid var(--separator);
  }
  .bar > ui-button:first-child {
    justify-self: start;
  }
  .end {
    justify-self: end;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  h1 {
    margin: 0;
    min-width: 0;
    font: var(--type-headline);
    letter-spacing: var(--tracking-body);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .fields {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    --list-inset: 16px;
    padding: 16px 0;
    /* a field the focus scrolls into view keeps its ring inside the box */
    scroll-padding: 16px;
  }
  ui-row {
    --row-gap: 12px;
  }
  .key {
    flex: none;
    width: 5.5em;
  }
  ui-text-field {
    flex: 1;
    min-width: 0;
  }
</style>
