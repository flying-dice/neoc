<!-- @organism SkillListColumn — the skills of the chosen library: Add, the search, a count, and a rich row per skill (tile, name, version, tags and files, two lines of description), the open one highlighted -->
<script lang="ts">
  import Glyph from '../atoms/Glyph.svelte'
  import { Link, List, ListItem, NavLeft, NavRight, NavTitle, Navbar, Page, Preloader, Searchbar } from 'framework7-svelte'
  import SkillTile from '../atoms/SkillTile.svelte'
  import StateMessage from '../molecules/StateMessage.svelte'
  import { labelField, markCurrent } from '../lib/a11y'
  import { breakable, metaOf, versionOf } from '../lib/skill'
  import type { Skills } from '../lib/skills.svelte'

  interface Props {
    skills: Skills
    /** One column at a time: a back button to the Library, rows lead on with a chevron. */
    compact: boolean
    /** The Library is hidden behind a button (700–899 points wide). */
    sidebarButton: boolean
    onshowlibrary: () => void
  }

  let { skills, compact, sidebarButton, onshowlibrary }: Props = $props()

  const visible = $derived(skills.visible)
  const count = $derived(`${visible.length} ${visible.length === 1 ? 'skill' : 'skills'}`)
</script>

<Page name="skills" data-testid="skills-list">
  <Navbar outline={false}>
    <NavLeft>
      {#if compact}
        <Link onClick={() => skills.back()} role="button" aria-label="Back to Skills" data-testid="skills-list-back">
          <i class="icon icon-back" aria-hidden="true"></i><span>Skills</span>
        </Link>
      {:else if sidebarButton}
        <Link iconOnly onClick={onshowlibrary} role="button" aria-label="Show Library" data-testid="skills-show-library">
          <Glyph name="sidebar_left" size={22} />
        </Link>
      {/if}
    </NavLeft>
    <NavTitle>{skills.title}</NavTitle>
    <NavRight>
      {#if skills.loaded}
        <Link iconOnly onClick={() => skills.openSheet('new-skill')} role="button" aria-label="Add Skill" data-testid="skills-add">
          <Glyph name="plus" size={24} />
        </Link>
      {/if}
    </NavRight>
  </Navbar>

  {#if skills.loadFailure}
    <StateMessage
      icon="exclamationmark_triangle"
      title="Skills Didn’t Load"
      message={skills.loadFailure}
      action="Try Again"
      onaction={() => void skills.load()}
      testid="skills-failure"
    />
  {:else if !skills.loaded}
    <div class="loading" role="status" aria-live="polite" data-testid="skills-loading">
      <Preloader aria-hidden="true" /><span class="label">Loading skills</span>
    </div>
  {:else if skills.skills.length === 0}
    <StateMessage
      icon="bolt"
      title="No Skills"
      message="Skills you add appear here, each a SKILL.md and the files beside it."
      action="Add Skill…"
      onaction={() => skills.openSheet('new-skill')}
      testid="skills-empty"
    />
  {:else}
    <div class="search" use:labelField={'Search skills'}>
      <Searchbar
        inline
        customSearch
        disableButton={false}
        placeholder="Search"
        value={skills.query}
        onSearchbarSearch={(_bar: unknown, query: string) => (skills.query = query)}
        onSearchbarClear={() => (skills.query = '')}
        data-testid="skills-search"
      />
    </div>
    {#if visible.length === 0}
      <StateMessage icon="search" title="No Results" message="No skill matches “{skills.query.trim()}”." testid="skills-no-results" />
    {:else}
      <p class="count" role="status" data-testid="skills-count">{count}</p>
      <div class="rows" use:markCurrent>
        <List mediaList inset strong dividersIos noChevron={!compact}>
          {#each visible as skill (skill.id)}
            {@const version = versionOf(skill.text)}
            {@const selected = !compact && skills.skill?.id === skill.id}
            <ListItem
              link
              title={skill.name}
              after={version ? `v${version}` : undefined}
              subtitle={metaOf(skill)}
              {selected}
              onClick={() => skills.choose(skill.id)}
              data-testid="skills-skill-{skill.id}"
            >
              <span slot="media"><SkillTile name={skill.name} /></span>
              <span slot="text">{#each breakable(skill.description) as part, k (k)}{part}<wbr />{/each}</span>
            </ListItem>
          {/each}
        </List>
      </div>
    {/if}
  {/if}
</Page>

<style>
  /* the design's search field: 36 high, Body text, radius 10 */
  .search {
    padding: 0 16px 8px;
    --f7-searchbar-input-height: 36px;
    --f7-searchbar-input-font-size: 17px;
    --f7-searchbar-input-border-radius: 10px;
    --f7-searchbar-input-padding-horizontal: 30px;
  }
  .search :global(.searchbar) {
    height: auto;
  }
  .count {
    margin: 0 32px 8px;
    font-size: 13px;
    color: var(--f7-list-item-text-text-color);
  }
  /*
   * The design's rich row: the name in Body (regular), the version and the tags and files in Footnote, two lines of
   * description in Subheadline, the tile at the top beside the name, a hairline inset to the text.
   */
  .rows {
    --f7-list-media-item-title-font-weight: 400;
    --f7-list-media-item-padding-vertical: 10px;
    --f7-list-item-subtitle-font-size: 13px;
    --f7-list-item-subtitle-line-height: 18px;
    --f7-list-item-subtitle-text-color: var(--f7-list-item-text-text-color);
    --f7-list-item-text-font-size: 15px;
    --f7-list-item-text-line-height: 19px;
    --f7-list-item-title-line-height: 22px;
  }
  .rows :global(.list) {
    margin-top: 0;
  }
  .rows :global(.item-media) {
    align-self: flex-start;
    padding-top: 12px;
  }
  .rows :global(.item-after) {
    font-size: 13px;
    font-variant-numeric: tabular-nums;
  }
  /* the open skill: a full-width tint row with white text (the list's selection) */
  .rows :global(a.item-link.item-selected) {
    background-color: var(--skills-selection);
  }
  .rows :global(a.item-selected :is(.item-title, .item-subtitle, .item-text, .item-after)) {
    color: #fff;
  }
  .loading {
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    color: var(--f7-list-item-text-text-color);
  }
  .label {
    font-size: 15px;
  }
</style>
