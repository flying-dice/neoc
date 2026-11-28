<!-- @molecule ItemRow — one item in the list: what the password is for and whose it is, with one button at its end that opens its details: the password (shown or hidden on request, or why it cannot be shown) and the way to delete the item -->
<script lang="ts">
  type Item = VosApp.Keychain.Item

  interface Props {
    item: Item
    /** The password, while it is shown. */
    password?: string | null
    /** Why the password could not be shown, or the item not deleted. */
    problem?: string | null
    /** A call is in flight for it: a spinner shows beside the button. */
    busy?: boolean
    /** The details are open. */
    expanded?: boolean
    onexpand: () => void
    onreveal: () => void
    onhide: () => void
    onremove: () => void
  }

  let { item, password = null, problem = null, busy = false, expanded = false, onexpand, onreveal, onhide, onremove }: Props = $props()

  const id = $derived(`keychain-item-${item.id}`)
  const shown = $derived(password !== null)
</script>

<ui-row heading={item.service} subheading={item.account} data-testid={id}>
  <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <ui-button
    slot="trailing"
    variant={expanded ? 'tinted' : 'plain'}
    square
    toggle
    pressed={expanded}
    hit
    label="Details: {item.account} for {item.service}"
    title="Details"
    onclick={onexpand}
    data-testid="{id}-details"
  >
    <ui-icon slot="icon" name="info.circle"></ui-icon>
  </ui-button>
</ui-row>
{#if expanded}
  <ui-row data-testid="{id}-password-row">
    <span class="text">
      <span class="key">Password</span>
      {#if password !== null}
        <span class="password" data-testid="{id}-password">{password}</span>
      {:else if problem !== null}
        <span class="problem" role="alert" data-testid="{id}-problem">{problem}</span>
      {/if}
    </span>
    <span class="act" slot="trailing">
      {#if busy}
        <ui-spinner label="Asking the keychain for {item.service}" data-testid="{id}-busy"></ui-spinner>
      {/if}
      <!-- one button for Show and Hide, so that the focus stays on it when it changes; while the keychain is asked it does nothing -->
      <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <ui-button
        variant="plain"
        hit
        label="{shown ? 'Hide' : 'Show'} the password of {item.account} for {item.service}"
        onclick={() => {
          if (busy) return
          if (shown) onhide()
          else onreveal()
        }}
        data-testid="{id}-{shown ? 'hide' : 'reveal'}"
      >
        {shown ? 'Hide' : 'Show'}
      </ui-button>
    </span>
  </ui-row>
  <ui-row heading="Delete Item" tappable destructive disabled={busy} onpress={onremove} data-testid="{id}-remove"></ui-row>
{/if}

<style>
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 8px 0;
  }
  /* a password is read character by character, and copied: every one of them is there, on as many lines as it takes */
  .password {
    font: var(--type-subheadline);
    letter-spacing: var(--tracking-subheadline);
    font-family: var(--font-mono);
    overflow-wrap: anywhere;
    user-select: all;
  }
  .problem {
    font: var(--type-footnote);
    letter-spacing: var(--tracking-footnote);
    color: var(--ios-red);
  }
  .act {
    flex: none;
    min-height: 44px;
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
