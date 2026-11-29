<!-- @organism PageList — a project's pages, each followed by the pages under it and saying what it is under, and the field the next one is named in; a tap opens a page -->
<script lang="ts">
  import { Block, Icon, List, ListItem } from 'framework7-svelte'
  type Page = VosApp.Projects.Page
  import Composer from '../molecules/Composer.svelte'
  import type { Leaf } from '../lib/catalog'

  interface Props {
    pages: readonly Leaf[]
    /** What is typed as the title of the next page. */
    draft: string
    onopen: (page: Page) => void
    ondraft: (text: string) => void
    onadd: () => void
  }

  let { pages, draft, onopen, ondraft, onadd }: Props = $props()
</script>

<section class="pages" aria-label="Pages">
  <Composer {draft} label="New Page" action="Add the page" testid="projects-new-page" {ondraft} {onadd} />
  {#if pages.length > 0}
    <List inset strong dividers data-testid="projects-pages">
      {#each pages as leaf (leaf.page.id)}
        <ListItem
          link="#"
          title={leaf.page.title}
          footer={leaf.depth > 0 ? `In ${leaf.path.join(' › ')}` : undefined}
          onclick={() => onopen(leaf.page)}
          data-testid="projects-page-row-{leaf.page.id}"
        >
          {#snippet media()}
            <Icon f7="doc_text" size={22} color={leaf.depth > 0 ? 'gray' : 'orange'} aria-hidden="true" />
          {/snippet}
        </ListItem>
      {/each}
    </List>
  {:else}
    <Block class="empty" data-testid="projects-pages-empty">
      <p class="heading">No Pages</p>
      <p>Name one above, and write it.</p>
    </Block>
  {/if}
</section>

<style>
  .pages :global(.empty) {
    text-align: center;
    color: var(--f7-block-footer-text-color);
  }
  .pages :global(.empty .heading) {
    margin-bottom: 4px;
    font-size: 20px;
    font-weight: 600;
    color: var(--f7-text-color);
  }
</style>
