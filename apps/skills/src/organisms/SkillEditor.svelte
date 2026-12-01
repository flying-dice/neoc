<!-- @organism SkillEditor — the full-window editor of one file: Cancel, the path, Save; Write and Preview for Markdown; a monospace text area; a footer with counts that says why Save is not there; the refusal of a save above the text; and the question before changes are discarded -->
<script lang="ts">
  import Glyph from '../atoms/Glyph.svelte'
  import {
    Actions,
    ActionsButton,
    ActionsGroup,
    ActionsLabel,
    Button,
    Input,
    Link,
    List,
    ListItem,
    NavLeft,
    NavRight,
    NavTitle,
    Navbar,
    Page,
    Popover,
    Popup,
    Segmented,
    Toolbar
  } from 'framework7-svelte'
  import MarkdownView from '../molecules/MarkdownView.svelte'
  import { SKILL_MD, frontMatter, isMarkdown } from '../lib/skill'
  import { drive } from '../lib/modals'
  import type { EditorDraft, Skills } from '../lib/skills.svelte'

  interface Props {
    skills: Skills
    /** Narrow: the question is an action sheet at the foot, not a popover under Cancel. */
    compact: boolean
  }

  let { skills, compact }: Props = $props()

  // the draft stays on screen while the editor closes
  let last = $state<EditorDraft | null>(null)
  $effect.pre(() => {
    if (skills.editor) last = skills.editor
  })
  const draft = $derived(skills.editor ?? last)
  const markdown = $derived(draft !== null && isMarkdown(draft.path))
  const preview = $derived(markdown && draft?.preview === true)
  const question = $derived(`You have unsaved changes to ${draft?.path ?? 'this file'}.`)

  const save = (): void => void skills.saveEditor()

  let popup = $state<Popup | undefined>()
  let discard = $state<Popover | undefined>()
  let discardSheet = $state<Actions | undefined>()
  $effect(() => drive(popup, skills.editor !== null))
  $effect(() => {
    if (compact) drive(discardSheet, skills.discarding)
    else drive(discard, skills.discarding, '.skills-editor-cancel')
  })
</script>

<Popup
  bind:this={popup}
  tabletFullscreen
  closeOnEscape={false}
  closeByBackdropClick={false}
  swipeToClose={false}
  class="skills-editor"
  onPopupClosed={() => skills.editor && skills.closeEditor()}
  data-testid="skills-editor"
>
  {#if draft}
    <Page>
      <Navbar outline={false}>
        <NavLeft>
          <Link class="skills-editor-cancel" onClick={() => skills.cancelEditor()} role="button" data-testid="skills-editor-cancel">Cancel</Link>
        </NavLeft>
        <NavTitle>{draft.path}</NavTitle>
        <NavRight>
          <Link
            class="save {skills.canSave ? '' : 'disabled'}"
            onClick={save}
            role="button"
            aria-disabled={!skills.canSave}
            data-testid="skills-editor-save">Save</Link
          >
        </NavRight>
      </Navbar>
      <Toolbar bottom>
        <span class="footer" class:error={skills.overLimit} role="status" data-testid="skills-editor-footer">{skills.footer}</span>
      </Toolbar>

      <div class="editor">
        {#if markdown}
          <div class="switch">
            <Segmented strong tag="div" role="group" aria-label="Write or preview {draft.path}">
              <Button type="button" active={!draft.preview} aria-pressed={!draft.preview} onClick={() => skills.editor && (skills.editor.preview = false)} data-testid="skills-editor-write">Write</Button>
              <Button type="button" active={draft.preview} aria-pressed={draft.preview} onClick={() => skills.editor && (skills.editor.preview = true)} data-testid="skills-editor-preview">Preview</Button>
            </Segmented>
          </div>
        {/if}
        {#if skills.banner}
          <div class="banner" role="alert" data-testid="skills-editor-banner">
            <Glyph name="exclamationmark_triangle_fill" size={20} />
            <span>{skills.banner}</span>
          </div>
        {/if}
        {#if preview}
          <div class="preview" data-testid="skills-editor-rendered">
            <MarkdownView text={draft.path === SKILL_MD ? frontMatter(draft.text).body : draft.text} />
          </div>
        {:else}
          <label class="hidden" for="skills-editor-text">Text of {draft.path}</label>
          <Input
            type="textarea"
            wrap={false}
            inputId="skills-editor-text"
            value={draft.text}
            autocomplete="off"
            autocorrect="off"
            autocapitalize="off"
            spellcheck="false"
            onInput={(event: Event) => skills.type((event.target as HTMLTextAreaElement).value)}
            data-autofocus
            data-testid="skills-editor-text"
          />
        {/if}
      </div>
    </Page>
  {/if}
</Popup>

<!-- Discard Changes or Keep Editing: a popover under Cancel when wide (outside or Escape keeps editing), an action sheet when narrow -->
{#if compact}
  <Actions bind:this={discardSheet} closeOnEscape onActionsClosed={() => (skills.discarding = false)} data-testid="skills-discard">
    <ActionsGroup>
      <ActionsLabel>{question}</ActionsLabel>
      <ActionsButton color="red" onClick={() => skills.closeEditor()} data-testid="skills-discard-discard">Discard Changes</ActionsButton>
    </ActionsGroup>
    <ActionsGroup>
      <ActionsButton strong onClick={() => (skills.discarding = false)} data-testid="skills-discard-keep">Keep Editing</ActionsButton>
    </ActionsGroup>
  </Actions>
{:else}
  <Popover
    bind:this={discard}
    closeOnEscape
    class="skills-discard"
    onPopoverClosed={() => (skills.discarding = false)}
    data-testid="skills-discard"
  >
    <p class="question actions-label">{question}</p>
    <List>
      <ListItem link noChevron title="Discard Changes" class="danger" onClick={() => skills.closeEditor()} data-testid="skills-discard-discard" />
    </List>
  </Popover>
{/if}

<style>
  .editor {
    min-height: 100%;
    display: flex;
    flex-direction: column;
    box-sizing: border-box;
  }
  .switch {
    padding: 8px 16px;
  }
  .banner {
    margin: 0 16px 8px;
    padding: 14px;
    border-radius: 14px;
    display: flex;
    gap: 10px;
    align-items: flex-start;
    font-size: 15px;
    background: var(--f7-list-strong-bg-color);
    color: var(--skills-red);
  }
  .banner span {
    color: var(--f7-text-color);
  }
  .editor :global(textarea) {
    flex: 1;
    width: 100%;
    min-height: 240px;
    box-sizing: border-box;
    padding: 12px 16px;
    border: 0;
    border-top: 1px solid var(--f7-list-item-border-color);
    resize: none;
    background: transparent;
    color: var(--f7-text-color);
    font-family: ui-monospace, 'SF Mono', Menlo, monospace;
    font-size: 15px;
    line-height: 19px;
  }
  .preview {
    padding: 20px;
    border-top: 1px solid var(--f7-list-item-border-color);
  }
  .footer {
    font-size: 13px;
    font-variant-numeric: tabular-nums;
    color: var(--f7-list-item-text-text-color);
    padding: 0 16px;
  }
  .footer.error {
    color: var(--skills-red);
  }
  .hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
  .question {
    margin: 0;
    padding: 14px 16px;
    font-size: 13px;
    text-align: center;
  }
  /* the editor is a full-window cover: its text on the primary background, its footer bar 36 high */
  :global(.skills-app .skills-editor) {
    --f7-page-bg-color: var(--skills-body-bg);
    --f7-bars-bg-color: #fff;
    --f7-bars-bg-color-rgb: 255, 255, 255;
    --f7-toolbar-height: 36px;
  }
  :global(html.dark .skills-app .skills-editor) {
    --f7-page-bg-color: var(--skills-body-bg);
    --f7-bars-bg-color: #1c1c1e;
    --f7-bars-bg-color-rgb: 28, 28, 30;
  }
  :global(.skills-app .skills-editor .save) {
    font-weight: 600;
  }
  :global(.skills-app .skills-discard .danger .item-title) {
    color: var(--skills-red);
  }
</style>
