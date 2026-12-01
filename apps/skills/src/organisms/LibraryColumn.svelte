<!-- @organism LibraryColumn — the sidebar: Skills as a large title, the Library (All Skills) and the tags found in front matter, each with how many skills it holds; the first screen of the stack when narrow -->
<script lang="ts">
  import Glyph from '../atoms/Glyph.svelte'
  import { BlockTitle, List, ListItem, Navbar, Page } from 'framework7-svelte'
  import StateMessage from '../molecules/StateMessage.svelte'
  import { markCurrent } from '../lib/a11y'
  import type { Skills } from '../lib/skills.svelte'

  interface Props {
    skills: Skills
    /** One column at a time: rows lead on, with a chevron, and none stays chosen. */
    compact: boolean
    /** A library was chosen (the overlay it is shown in closes). */
    onchoose: () => void
  }

  let { skills, compact, onchoose }: Props = $props()

  const choose = (library: string | null): void => {
    skills.chooseLibrary(library)
    onchoose()
  }
</script>

<Page name="library" data-testid="skills-library">
  <Navbar large title="Skills" titleLarge="Skills" />
  {#if skills.loadFailure}
    <StateMessage
      icon="exclamationmark_triangle"
      title="Skills Didn’t Load"
      message={skills.loadFailure}
      action="Try Again"
      onaction={() => void skills.load()}
      testid="skills-library-failure"
    />
  {:else}
    <div use:markCurrent>
      <BlockTitle>Library</BlockTitle>
      <List menuList={!compact} inset={compact} strong={compact} noChevron={!compact}>
        <ListItem
          link
          title="All Skills"
          after={String(skills.count(null))}
          selected={!compact && skills.library === null}
          onClick={() => choose(null)}
          data-testid="skills-library-all"
        >
          <span slot="media" class="glyph"><Glyph name="square_stack_3d_up_fill" size={20} /></span>
        </ListItem>
      </List>
      {#if skills.tags.length > 0}
        <BlockTitle>Tags</BlockTitle>
        <List menuList={!compact} inset={compact} strong={compact} noChevron={!compact}>
          {#each skills.tags as { tag, count } (tag)}
            <ListItem
              link
              title={tag}
              after={String(count)}
              selected={!compact && skills.library === tag}
              onClick={() => choose(tag)}
              data-testid="skills-tag-{tag}"
            >
              <span slot="media" class="glyph"><Glyph name="tag_fill" size={20} /></span>
            </ListItem>
          {/each}
        </List>
      {/if}
    </div>
  {/if}
</Page>

<style>
  .glyph {
    display: inline-flex;
    color: var(--f7-theme-color);
  }
  :global(.item-selected) .glyph {
    color: inherit;
  }
</style>
