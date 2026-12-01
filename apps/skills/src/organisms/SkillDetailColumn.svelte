<!-- @organism SkillDetailColumn — the open skill, or one of its files: Copy, Edit and More; Preview and Source; Properties with tag chips; the Files with Add File; the rendered SKILL.md. Nothing here can be typed into -->
<script lang="ts">
  import Glyph from '../atoms/Glyph.svelte'
  import { BlockFooter, BlockTitle, Button, Chip, Link, List, ListItem, NavLeft, NavRight, NavTitle, Navbar, Page, Popover, Segmented } from 'framework7-svelte'
  import SourceLines from '../atoms/SourceLines.svelte'
  import MarkdownView from '../molecules/MarkdownView.svelte'
  import StateMessage from '../molecules/StateMessage.svelte'
  import { SKILL_MD, breakable, frontMatter, glyphOf, isMarkdown, keyLabel, linesOf, middleCut, othersOf, tagsOf } from '../lib/skill'
  import { drive } from '../lib/modals'
  import type { Skills } from '../lib/skills.svelte'

  interface Props {
    skills: Skills
    /** One column at a time: a back button to the list, and Copy in the More menu. */
    compact: boolean
    oncopy: (text: string) => void
  }

  let { skills, compact, oncopy }: Props = $props()

  let menuOpen = $state(false)
  let menu = $state<Popover | undefined>()
  $effect(() => drive(menu, menuOpen, '.skills-more'))

  const skill = $derived(skills.skill)
  const file = $derived(skills.file)
  const isSkill = $derived(file?.path === SKILL_MD)
  const readable = $derived(file !== null && (isSkill || isMarkdown(file.path)))
  const source = $derived(!readable || skills.tab === 'source')
  const fm = $derived(file && isSkill ? frontMatter(file.text) : null)

  let width = $state(typeof window === 'undefined' ? 980 : window.innerWidth)
  const title = $derived(skill && file ? (isSkill ? skill.name : file.path) : '')
  /**
   * The back button names where it goes, unless that would squeeze the title: then it is just Back (NAV-09, the
   * design's rule: the title keeps room for up to 22 characters beside the bar's items).
   */
  function backLabel(to: string): string {
    if (!compact) return to
    const items = (n: number): number => n * 9.5 + 8
    const space = width - (32 + items(to.length + 1) + items(4) + 44 + 8)
    return space < Math.min(title.length, 22) * 9.5 ? 'Back' : to
  }

  /** Close the menu, then do what its item says. */
  const fromMenu = (act: () => void) => (): void => {
    menuOpen = false
    act()
  }
</script>

<svelte:window bind:innerWidth={width} />

<Page name="skill" data-testid="skills-detail">
  <Navbar outline={false}>
    <NavLeft>
      {#if skill && file && !isSkill}
        <Link onClick={() => skills.open(SKILL_MD)} role="button" aria-label="Back to {skill.name}" data-testid="skills-detail-back">
          <i class="icon icon-back" aria-hidden="true"></i><span class="back-text">{backLabel(skill.name)}</span>
        </Link>
      {:else if compact}
        <Link onClick={() => skills.back()} role="button" aria-label="Back to {skills.title}" data-testid="skills-detail-back">
          <i class="icon icon-back" aria-hidden="true"></i><span class="back-text">{backLabel(skills.title)}</span>
        </Link>
      {/if}
    </NavLeft>
    <NavTitle>
      {#if file && !isSkill}
        {@const cut = middleCut(title)}
        <span class="cut"><span class="head">{cut.head}</span><span class="tail">{cut.tail}</span></span>
      {:else}
        {title}
      {/if}
    </NavTitle>
    <NavRight>
      {#if skill && file}
        {#if !compact}
          <Link iconOnly onClick={() => oncopy(file.text)} role="button" aria-label="Copy" data-testid="skills-copy">
            <Glyph name="doc_on_doc" size={22} />
          </Link>
        {/if}
        <Link onClick={() => skills.startEdit()} role="button" data-testid="skills-edit">Edit</Link>
        <Link
          iconOnly
          class="skills-more"
          onClick={() => (menuOpen = true)}
          role="button"
          aria-haspopup="menu"
          aria-expanded={menuOpen}
          aria-label={isSkill ? 'More for skill' : 'More for file'}
          data-testid="skills-more"
        >
          <Glyph name="ellipsis_circle" size={24} />
        </Link>
      {/if}
    </NavRight>
  </Navbar>

  {#if skill && file}
    <div class="detail">
      <!-- the cards on the grouped background: the switch, Properties and Files -->
      <div class="cards">
        {#if readable}
          <!-- a block around it: the switch spans the column, as the design has it -->
          <div>
            <Segmented strong tag="div" role="group" aria-label={isSkill ? 'Show the skill as' : 'Show the file as'}>
              <Button
                type="button"
                active={skills.tab === 'preview'}
                aria-pressed={skills.tab === 'preview'}
                onClick={() => (skills.tab = 'preview')}
                data-testid="skills-tab-preview">Preview</Button
              >
              <Button
                type="button"
                active={skills.tab === 'source'}
                aria-pressed={skills.tab === 'source'}
                onClick={() => (skills.tab = 'source')}
                data-testid="skills-tab-source">Source</Button
              >
            </Segmented>
          </div>
        {/if}
        {#if isSkill && fm && !source}
          <section aria-labelledby="skills-properties" data-testid="skills-properties">
            <BlockTitle id="skills-properties">Properties</BlockTitle>
            {#if fm.props.length > 0}
              <List inset strong dividersIos>
                {#each fm.props as [key, value], i (i)}
                  <li>
                    <div class="item-content">
                      <div class="item-inner prop">
                        <span class="key">{keyLabel(key)}</span>
                        {#if key === 'tags'}
                          <span class="value chips">
                            {#each tagsOf(file.text) as tag (tag)}<Chip text={tag} />{/each}
                          </span>
                        {:else}
                          <span class="value">{#each breakable(key === 'version' && value ? `v${value}` : value) as part, k (k)}{part}<wbr />{/each}</span>
                        {/if}
                      </div>
                    </div>
                  </li>
                {/each}
              </List>
            {:else}
              <BlockFooter data-testid="skills-no-front-matter">SKILL.md has no front matter. Add a description there to show it in the list.</BlockFooter>
            {/if}
          </section>
        {/if}
        {#if isSkill}
          <section aria-labelledby="skills-files" data-testid="skills-files">
            <BlockTitle id="skills-files">Files</BlockTitle>
            <List inset strong dividersIos>
              {#each othersOf(skill) as other (other.path)}
                {@const cut = middleCut(other.path)}
                <ListItem link footer={linesOf(other)} onClick={() => skills.open(other.path)} data-testid="skills-file-{other.path}">
                  <span slot="media" class="glyph"><Glyph name={glyphOf(other.path)} size={22} /></span>
                  <!-- a file name is cut in the middle, so its ending shows (decision 009) -->
                  <span slot="title" class="cut"><span class="head">{cut.head}</span><span class="tail">{cut.tail}</span></span>
                </ListItem>
              {/each}
              <ListItem link noChevron title="Add File…" class="add-file" onClick={() => skills.openSheet('new-file')} data-testid="skills-add-file">
                <span slot="media" class="glyph"><Glyph name="plus_circle_fill" size={22} /></span>
              </ListItem>
            </List>
            <BlockFooter>Agents given this skill earlier keep their copy.</BlockFooter>
          </section>
        {/if}
      </div>
      <!-- the long-form text on the primary background, as a note is read -->
      <div class="body" data-testid="skills-body">
        {#if source}
          <SourceLines text={file.text} label="Source of {file.path}" />
        {:else}
          <MarkdownView text={isSkill && fm ? fm.body : file.text} />
        {/if}
      </div>
    </div>
  {:else if skills.loaded && skills.skills.length > 0}
    <StateMessage icon="bolt" title="No Skill Selected" message="Choose a skill to read it." testid="skills-none-selected" />
  {/if}

  <Popover bind:this={menu} containerEl=".skills-app" closeOnEscape class="skills-menu" onPopoverClosed={() => (menuOpen = false)} aria-label="More" data-testid="skills-menu">
    {#if skill && file}
      <List>
        <ListItem link noChevron title="Copy" onClick={fromMenu(() => oncopy(file.text))} data-testid="skills-menu-copy">
          <span slot="after"><Glyph name="doc_on_doc" size={20} /></span>
        </ListItem>
        {#if isSkill}
          <ListItem link noChevron title="Add File…" onClick={fromMenu(() => skills.openSheet('new-file'))} data-testid="skills-menu-add-file">
            <span slot="after"><Glyph name="plus" size={20} /></span>
          </ListItem>
          <ListItem link noChevron title="Rename Skill…" onClick={fromMenu(() => skills.openSheet('rename-skill'))} data-testid="skills-menu-rename">
            <span slot="after"><Glyph name="pencil" size={20} /></span>
          </ListItem>
          <ListItem link noChevron title="Delete Skill" class="danger" onClick={fromMenu(() => skills.askDeleteSkill())} data-testid="skills-menu-delete">
            <span slot="after"><Glyph name="trash" size={20} /></span>
          </ListItem>
        {:else}
          <ListItem link noChevron title="Rename File…" onClick={fromMenu(() => skills.openSheet('rename-file'))} data-testid="skills-menu-rename">
            <span slot="after"><Glyph name="pencil" size={20} /></span>
          </ListItem>
          <ListItem link noChevron title="Delete File" class="danger" onClick={fromMenu(() => skills.askDeleteFile())} data-testid="skills-menu-delete">
            <span slot="after"><Glyph name="trash" size={20} /></span>
          </ListItem>
        {/if}
      </List>
    {/if}
  </Popover>
</Page>

<style>
  /* the cards on the grouped background, then the body on the primary background down to the foot of the column */
  .detail {
    display: flex;
    flex-direction: column;
    min-height: 100%;
    min-width: 0;
  }
  .cards {
    padding: 8px 16px 24px;
    display: flex;
    flex-direction: column;
    gap: 24px;
    min-width: 0;
  }
  .body {
    flex: 1;
    min-width: 0;
    padding: 0 16px 32px;
    overflow-wrap: anywhere;
  }
  .cards > :global(*) {
    min-width: 0;
  }
  .detail :global(.list),
  .detail :global(.block-title),
  .detail :global(.block-footer) {
    margin-left: 0;
    margin-right: 0;
  }
  .detail :global(.list) {
    margin-top: 0;
    margin-bottom: 0;
  }
  .detail :global(.list.inset) {
    --f7-list-inset-side-margin: 0px;
  }
  /* an inset-grouped section's header, as iOS draws it: Footnote, upper case, secondary, over the row text */
  .detail {
    --f7-block-title-font-size: 13px;
    --f7-block-title-font-weight: 400;
    --f7-block-title-line-height: 18px;
    --f7-block-title-text-color: var(--f7-list-item-text-text-color);
    --f7-block-title-margin-bottom: 6px;
    --f7-list-item-footer-font-size: 15px;
    --f7-list-item-footer-line-height: 20px;
    --f7-chip-font-size: 13px;
    --f7-chip-height: 24px;
    --f7-chip-padding-horizontal: 10px;
    --f7-chip-bg-color: rgba(118, 118, 128, 0.12);
    --f7-chip-text-color: var(--f7-text-color);
  }
  :global(html.dark) .detail {
    --f7-chip-bg-color: rgba(118, 118, 128, 0.24);
  }
  .detail :global(.block-title) {
    margin: 0 16px 7px;
    text-transform: uppercase;
  }
  .detail :global(.block-footer) {
    margin: 0;
  }
  .chips :global(.chip) {
    margin: 0;
  }
  .detail :global(.list + .block-footer) {
    margin-top: 8px;
  }
  .detail :global(.item-footer) {
    margin-top: 1px;
  }
  .prop {
    display: flex;
    align-items: baseline;
    gap: 12px;
    padding-top: 10px;
    padding-bottom: 10px;
    min-height: 44px;
    box-sizing: border-box;
    line-height: 20px;
  }
  .key {
    flex: none;
    width: 112px;
    color: var(--f7-list-item-text-text-color);
  }
  .value {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    min-width: 0;
  }
  /* a tag longer than the card is cut short with an ellipsis (Framework7's chip label truncates) */
  .chips :global(.chip) {
    max-width: 100%;
  }
  .glyph {
    display: inline-flex;
    color: var(--f7-theme-color);
  }
  .cut {
    display: inline-flex;
    max-width: 100%;
    min-width: 0;
    white-space: nowrap;
  }
  .head {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .tail {
    flex: none;
  }
  .back-text {
    max-width: 160px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .detail :global(.add-file .item-title) {
    color: var(--f7-theme-color);
  }
  :global(.skills-app .skills-menu .danger :is(.item-title, .item-after)) {
    color: var(--skills-red);
  }
</style>
