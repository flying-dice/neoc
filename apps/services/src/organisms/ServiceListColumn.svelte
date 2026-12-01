<!-- @organism ServiceListColumn — the services of the chosen filter: Register, the search, a summary, and a rich row per service (state tile, name, the state in words, description, the manager's detail), the open one highlighted; loading, failed, empty and no-manager states -->
<script lang="ts">
  import Glyph from '../atoms/Glyph.svelte'
  import StateTile from '../atoms/StateTile.svelte'
  import StateWord from '../atoms/StateWord.svelte'
  import { Link, List, ListItem, NavLeft, NavRight, NavTitle, Navbar, Page, Preloader, Searchbar } from 'framework7-svelte'
  import StateMessage from '../molecules/StateMessage.svelte'
  import { labelField, markCurrent } from '../lib/a11y'
  import { emptyFilterMessage, glyphOf, metaOf, toneOf } from '../lib/format'
  import type { Services } from '../lib/services.svelte'

  interface Props {
    services: Services
    /** One column at a time: a back button to the filters, rows lead on with a chevron. */
    compact: boolean
    /** The filters are hidden behind a button (700–899 points wide). */
    sidebarButton: boolean
    onshowfilters: () => void
  }

  let { services, compact, sidebarButton, onshowfilters }: Props = $props()

  const visible = $derived(services.visible)
</script>

<Page name="services" data-testid="services-list">
  <Navbar outline={false}>
    <NavLeft>
      {#if compact}
        <Link onClick={() => services.back()} role="button" aria-label="Back to Filters" data-testid="services-list-back">
          <i class="icon icon-back" aria-hidden="true"></i><span>Filters</span>
        </Link>
      {:else if sidebarButton}
        <Link iconOnly onClick={onshowfilters} role="button" aria-label="Show Filters" data-testid="services-show-filters">
          <Glyph name="sidebar_left" size={22} />
        </Link>
      {/if}
    </NavLeft>
    <NavTitle>{services.title}</NavTitle>
    <NavRight>
      <Link
        iconOnly
        class={services.canRegister ? '' : 'disabled'}
        onClick={() => services.openRegister()}
        role="button"
        aria-label="Register Service"
        aria-disabled={!services.canRegister}
        data-testid="services-register"
      >
        <Glyph name="plus" size={24} />
      </Link>
    </NavRight>
  </Navbar>

  {#if services.phase === 'loading'}
    <div class="loading" role="status" aria-live="polite" data-testid="services-loading">
      <Preloader size={28} aria-hidden="true" /><span class="label">Asking the service manager</span>
    </div>
  {:else if services.phase === 'failed'}
    <StateMessage
      icon="exclamationmark_triangle"
      title="Services Didn’t Load"
      message="The host didn’t answer. Check that it is running, then try again."
      action="Try Again"
      onaction={() => void services.load()}
      testid="services-failure"
    />
  {:else if !services.manager.available}
    <StateMessage icon="gear_alt" title="No Service Manager" message={services.manager.problem} testid="services-no-manager" />
  {:else if services.all.length === 0}
    <StateMessage
      icon="gear_alt"
      title="No Services"
      message="Services you register appear here, along with any the machine already has."
      action="Register Service…"
      onaction={() => services.openRegister()}
      testid="services-empty"
    />
  {:else}
    <div class="search" use:labelField={'Search services'}>
      <Searchbar
        inline
        customSearch
        disableButton={false}
        placeholder="Search"
        value={services.query}
        onSearchbarSearch={(_bar: unknown, query: string) => (services.query = query)}
        onSearchbarClear={() => (services.query = '')}
        data-testid="services-search"
      />
    </div>
    {#if visible.length === 0}
      <StateMessage
        icon="search"
        title="No Matching Services"
        message={services.query.trim() === '' ? emptyFilterMessage(services.filter) : `No service matches “${services.query.trim()}”.`}
        testid="services-no-results"
      />
    {:else}
      <p class="summary" role="status" data-testid="services-summary">{services.summary}</p>
      <div class="rows" use:markCurrent>
        <List mediaList inset strong dividersIos noChevron={!compact}>
          {#each visible as service (service.label)}
            {@const selected = !compact && services.service?.label === service.label}
            {@const busy = services.busy(service.label)}
            {@const meta = metaOf(service)}
            <ListItem link title={service.label} {selected} onClick={() => services.choose(service.label)} data-testid="services-item-{service.label}">
              <span slot="media"><StateTile tone={toneOf(service.state)} glyph={glyphOf(service.state)} /></span>
              <span slot="after" class="after">
                {#if busy}
                  <Preloader size={20} class="spinner" /><span class="hidden">Waiting for the operating system</span>
                {:else}
                  <StateWord state={service.state} />
                {/if}
              </span>
              <span slot="text">{service.description ?? ''}</span>
              <span slot="footer">{meta}</span>
            </ListItem>
          {/each}
        </List>
      </div>
    {/if}
  {/if}
</Page>

<style>
  /* the design's search field: 36 high, Body text, radius 10, on fill-quaternary */
  .search {
    padding: 0 16px 8px;
    --f7-searchbar-inline-input-height: 36px;
    --f7-searchbar-inline-input-font-size: 17px;
    --f7-searchbar-inline-input-border-radius: 10px;
    --f7-searchbar-inline-input-padding-horizontal: 30px;
    --f7-searchbar-input-bg-color: var(--services-search-fill);
    --f7-searchbar-placeholder-color: var(--services-label2);
    --f7-searchbar-search-icon-color: var(--services-label2);
  }
  .search :global(.searchbar) {
    height: auto;
  }
  .summary {
    margin: 0 32px 8px;
    font-size: 13px;
    line-height: 18px;
    color: var(--services-label2);
  }
  /*
   * The design's rich row: the name in Body (regular) with the state in Footnote beside it, two lines of description
   * in Subheadline, the manager's detail in Footnote on one line, the tile at the top beside the name, a hairline inset
   * to the text.
   */
  .rows {
    --f7-list-media-item-title-font-weight: 400;
    --f7-list-media-item-padding-vertical: 10px;
    --f7-list-item-title-font-size: 17px;
    --f7-list-item-title-line-height: 21px;
    --f7-list-item-text-font-size: 15px;
    --f7-list-item-text-line-height: 19px;
    --f7-list-item-text-max-lines: 2;
    --f7-list-item-footer-font-size: 13px;
    --f7-list-item-footer-line-height: 17px;
    --f7-list-item-after-font-size: 13px;
    --f7-list-item-media-margin: 12px;
    --f7-list-media-item-title-row-gap: 4px;
  }
  .rows :global(.list) {
    margin-top: 0;
  }
  .rows :global(.item-media) {
    align-self: flex-start;
    padding-top: 12px;
  }
  .rows :global(.item-title) {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .rows :global(.item-text) {
    overflow-wrap: anywhere;
  }
  .rows :global(.item-footer) {
    margin-top: 2px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .rows :global(.item-after) {
    flex: none;
    padding-left: 4px;
  }
  .after {
    display: inline-flex;
    align-items: center;
  }
  /* the open service: a full-width tint row with white text, its dot white too */
  .rows :global(a.item-link.item-selected) {
    background-color: var(--services-selection);
  }
  .rows :global(a.item-selected :is(.item-title, .item-text, .item-footer, .item-after)) {
    color: #fff;
  }
  .rows :global(a.item-selected .dot) {
    background-color: #fff;
  }
  .rows :global(a.item-selected .spinner) {
    --f7-preloader-color: #fff;
  }
  .hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
  .loading {
    height: calc(100% - var(--f7-navbar-height));
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    color: var(--services-label2);
  }
  .label {
    font-size: 15px;
  }
</style>
