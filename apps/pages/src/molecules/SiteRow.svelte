<!-- @molecule SiteRow — one site in the list: its name and folder, each address it is reached at as a button that opens it, and one control at its end, the switch that turns it on and off; the row itself opens the site to change or remove it -->
<script lang="ts">
  type Site = VosApp.Pages.Site
  import type { Address } from '../lib/format'

  interface Props {
    site: Site
    /** Every way the site is reached. */
    addresses: readonly Address[]
    /** A call is in flight for it: a spinner shows beside the switch. */
    busy?: boolean
    /** Nothing can be changed just now (another change is in flight). */
    disabled?: boolean
    onenable: (enabled: boolean) => void
    onopen: (url: string) => void
    /** The row was chosen: the site is opened to be changed or removed. */
    onedit: () => void
  }

  let { site, addresses, busy = false, disabled = false, onenable, onopen, onedit }: Props = $props()

  const id = $derived(`pages-site-${site.id}`)
  // the row is a button, and its name holds all it shows (a voice says what it reads): the site, then what is under it
  const label = $derived(
    [site.name, site.folder, ...(site.problem ? [`Not served. ${site.problem}`] : []), ...addresses.map((a) => a.label)].join(', ')
  )

  // The switch flips itself when it is tapped. When the change did not happen (the call failed), what it shows is put
  // back to what is so, once the call is over.
  let toggle = $state<HTMLElement & { checked: boolean }>()
  $effect(() => {
    if (toggle && !busy && !disabled) toggle.checked = site.enabled
  })
</script>

<!-- the row is a button that opens the site; its text lets a tap through to it, and only the addresses take their own -->
<ui-row
  tappable
  {label}
  class:off={!site.enabled}
  onpress={() => {
    if (!busy && !disabled) onedit()
  }}
  data-testid={id}
>
  <div class="body">
    <span class="name" data-testid="{id}-name">{site.name}</span>
    <span class="folder" data-testid="{id}-folder">{site.folder}</span>
    {#if site.problem}
      <p class="problem" data-testid="{id}-problem">
        <ui-icon name="exclamationmark.triangle" size="15" aria-hidden="true"></ui-icon>
        <span>Not served. {site.problem}</span>
      </p>
    {/if}
    <div class="addresses">
      {#each addresses as address, at (address.url)}
        {#if site.enabled && !site.problem}
          <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
          <ui-button
            variant="tinted"
            size="small"
            shape="capsule"
            hit
            label="Open {address.label}"
            onclick={() => onopen(address.url)}
            data-testid="{id}-open-{at}"
          >
            {address.label}
          </ui-button>
        {:else}
          <span class="address" data-testid="{id}-address-{at}">{address.label}</span>
        {/if}
      {/each}
    </div>
  </div>
  <span class="trailing" slot="trailing">
    {#if busy}
      <ui-spinner label="Working on {site.name}" data-testid="{id}-busy"></ui-spinner>
    {/if}
    <ui-toggle
      bind:this={toggle}
      hit
      label="Serve {site.name}"
      checked={site.enabled}
      aria-busy={busy}
      onchange={(e) => {
        // not disabled while a call is in flight, so that the focus stays on it; a second tap does nothing
        if (busy || disabled) toggle!.checked = site.enabled
        else onenable(e.detail.checked)
      }}
      data-testid="{id}-enabled"
    ></ui-toggle>
  </span>
</ui-row>

<style>
  .body {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 0;
    /* a tap on the text is a tap on the row, which is under it */
    pointer-events: none;
  }
  .name,
  .folder {
    min-width: 0;
  }
  /* a row title: Body, one line, cut at its end */
  .name {
    font: var(--type-body);
    letter-spacing: var(--tracking-body);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  ui-row.off .name {
    color: var(--label-secondary);
  }
  /* a row's second line: Subheadline, secondary; a path folds where it must rather than being cut */
  .folder,
  .address {
    font: var(--type-subheadline);
    letter-spacing: var(--tracking-subheadline);
    color: var(--label-secondary);
    overflow-wrap: anywhere;
  }
  .trailing {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .problem {
    margin: 0;
    display: flex;
    align-items: flex-start;
    gap: 4px;
    font: var(--type-footnote);
    letter-spacing: var(--tracking-footnote);
    color: var(--label);
  }
  .problem ui-icon {
    flex: none;
    margin-top: 1px;
    color: var(--label-secondary);
  }
  .addresses {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    min-width: 0;
    margin-top: 8px;
  }
  .addresses:empty {
    display: none;
  }
  .addresses ui-button {
    pointer-events: auto;
  }
</style>
