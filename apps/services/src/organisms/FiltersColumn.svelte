<!-- @organism FiltersColumn — the sidebar: Services as a large title, the Status filters (All Services, Running, Stopped, Failed) and Startup (Start Automatically), each with a state tile and how many services it holds; the first screen of the stack when narrow -->
<script lang="ts">
  import Glyph from '../atoms/Glyph.svelte'
  import StateTile from '../atoms/StateTile.svelte'
  import { BlockTitle, List, ListItem, Navbar, Page } from 'framework7-svelte'
  import { markCurrent } from '../lib/a11y'
  import { FILTERS, type FilterInfo } from '../lib/format'
  import type { Services } from '../lib/services.svelte'

  interface Props {
    services: Services
    /** One column at a time: rows lead on, with a chevron, and none stays chosen. */
    compact: boolean
    /** A filter was chosen (the overlay it is shown in closes). */
    onchoose: () => void
  }

  let { services, compact, onchoose }: Props = $props()

  const groups: readonly { title: string; filters: readonly FilterInfo[] }[] = [
    { title: 'Status', filters: FILTERS.filter((f) => f.id !== 'autostart') },
    { title: 'Startup', filters: FILTERS.filter((f) => f.id === 'autostart') }
  ]
</script>

<Page name="filters" class="services-filters-page" data-testid="services-filters">
  <Navbar large outline={false} title="Services" titleLarge="Services" />
  <div class="sections" class:compact use:markCurrent>
    {#each groups as group (group.title)}
      <BlockTitle>{group.title}</BlockTitle>
      <List menuList noChevron>
        {#each group.filters as filter (filter.id)}
          {@const count = services.count(filter.id)}
          <ListItem
            link
            title={filter.label}
            selected={!compact && services.filter === filter.id}
            onClick={() => {
              services.chooseFilter(filter.id)
              onchoose()
            }}
            data-testid="services-filter-{filter.id}"
          >
            <span slot="media"><StateTile tone={filter.tone} glyph={filter.glyph} /></span>
            <span slot="after" class="after"
              ><span class="count">{count}</span>{#if compact}<span class="chevron"><Glyph name="chevron_right" size={15} /></span>{/if}</span
            >
          </ListItem>
        {/each}
      </List>
    {/each}
  </div>
</Page>

<style>
  /* the design's sidebar: a 24-point margin, Headline group titles, Body rows 44 high with 2 between, a filled pill */
  :global(.services-app .services-filters-page) {
    --f7-menu-list-font-size: 17px;
    --f7-menu-list-item-title-font-size: 17px;
    --f7-menu-list-item-title-font-weight: 400;
    --f7-menu-list-item-after-font-size: 17px;
    --f7-menu-list-offset: 12px;
    --f7-menu-list-border-radius: 10px;
    --f7-menu-list-item-min-height: 44px;
    --f7-block-title-font-size: 17px;
    --f7-block-title-line-height: 22px;
    --f7-block-title-text-color: var(--f7-text-color);
  }
  .sections :global(.block-title) {
    margin: 20px 24px 3px;
  }
  .sections :global(.list) {
    margin: 0;
    --f7-list-item-padding-horizontal: 12px;
    --f7-list-item-padding-vertical: 7px;
    --f7-list-item-media-margin: 10px;
  }
  .sections :global(.menu-list li:not(.list-group-title)) {
    padding-top: 1px;
    padding-bottom: 1px;
  }
  .sections :global(.item-title) {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .after {
    display: inline-flex;
    align-items: center;
    gap: 12px;
  }
  .count {
    font-variant-numeric: tabular-nums;
  }
  .chevron {
    display: inline-flex;
    color: var(--services-label3);
  }
</style>
