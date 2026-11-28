<!-- @organism SiteList — the sites that are hosted: how many there are, each with its addresses and its switch, and the way to add one; or, with none, what to do -->
<script lang="ts">
  type Settings = VosApp.Pages.Settings
  type Site = VosApp.Pages.Site
  import SiteRow from '../molecules/SiteRow.svelte'
  import { addressesOf, sitesSummary } from '../lib/format'

  interface Props {
    sites: readonly Site[]
    settings: Settings
    /** The name the machine the sites are served from is reached by. */
    machine: string
    /** A change is in flight: the server may be being made again. */
    working?: boolean
    /** Whether a call is in flight for a site. */
    busy: (site: Site) => boolean
    onadd: () => void
    onedit: (site: Site) => void
    onenable: (site: Site, enabled: boolean) => void
    onopen: (url: string) => void
  }

  let { sites, settings, machine, working = false, busy, onadd, onedit, onenable, onopen }: Props = $props()

  let section: HTMLElement | undefined

  /** Put the focus on the control with this test id (the row that opened the form), or on Add Site when it is gone. */
  export function focusOn(testid: string): void {
    const find = (id: string): HTMLElement | null | undefined => section?.querySelector<HTMLElement>(`[data-testid="${id}"]`)
    const target = find(testid) ?? find('pages-add')
    if (target && 'focusRow' in target) (target as HTMLElement & { focusRow(): void }).focusRow()
    else target?.shadowRoot?.querySelector('button')?.focus()
  }
</script>

<section class="sites" aria-label="Sites" bind:this={section}>
  <p class="summary" data-testid="pages-sites-summary">{sitesSummary(sites.length)}</p>
  <div class="scroll">
    {#if sites.length > 0}
      <ui-list variant="inset" label="Sites" data-testid="pages-sites">
        <ui-section>
          {#each sites as site (site.id)}
            <SiteRow
              {site}
              addresses={addressesOf(site, settings, machine)}
              busy={busy(site)}
              disabled={working}
              onenable={(enabled) => onenable(site, enabled)}
              {onopen}
              onedit={() => onedit(site)}
            />
          {/each}
          <ui-row
            heading="Add Site…"
            action
            tappable
            onpress={() => {
              if (!working) onadd()
            }}
            data-testid="pages-add"
          ></ui-row>
        </ui-section>
      </ui-list>
    {:else}
      <ui-empty-state
        icon="globe"
        heading="No Sites"
        message="Add a folder of this machine as a site, and it is served on a port of its own, under a name, or both."
        data-testid="pages-empty"
      >
        <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
        <ui-button slot="action" variant="filled" hit disabled={working} onclick={onadd} data-testid="pages-add">Add Site…</ui-button>
      </ui-empty-state>
    {/if}
  </div>
</section>

<style>
  .sites {
    height: 100%;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .summary {
    margin: 0;
    padding: 0 16px 4px;
    font: var(--type-footnote);
    letter-spacing: var(--tracking-footnote);
    color: var(--label-secondary);
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 4px 0 16px;
    --list-inset: 16px;
    /* a control the focus scrolls into view keeps its ring inside the box */
    scroll-padding: 16px;
  }
</style>
