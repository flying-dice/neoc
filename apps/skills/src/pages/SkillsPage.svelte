<!-- @page SkillsPage — the whole app: Library, skills and skill side by side when wide (the Library behind a button at 700–899 points, a stack below 700), the editor and sheets on top, and the questions before anything is deleted or discarded; driven by one window's Skills state -->
<script lang="ts">
  import { tick } from 'svelte'
  import { f7, f7ready, Panel, View, Views } from 'framework7-svelte'
  import LibraryColumn from '../organisms/LibraryColumn.svelte'
  import NameSheet from '../organisms/NameSheet.svelte'
  import SkillDetailColumn from '../organisms/SkillDetailColumn.svelte'
  import SkillEditor from '../organisms/SkillEditor.svelte'
  import SkillListColumn from '../organisms/SkillListColumn.svelte'
  import { escapeHtml, pressWithSpace } from '../lib/a11y'
  import { drive } from '../lib/modals'
  import { copyText } from '../lib/clipboard'
  import { manageModalFocus, type ModalEvents, type ModalFocus } from '../lib/focus'
  import type { Skills } from '../lib/skills.svelte'

  interface Props {
    /** This window's state; the composition root builds it with the real `rpc` and `events`. */
    skills: Skills
  }

  let { skills }: Props = $props()

  /** Three columns from here up (decision 005). */
  const WIDE = 900
  /** One column below here. */
  const REGULAR = 700

  let width = $state(typeof window === 'undefined' ? 980 : window.innerWidth)
  const compact = $derived(width < REGULAR)
  const medium = $derived(width >= REGULAR && width < WIDE)
  let libraryShown = $state(false)
  let sidebar = $state<Panel | undefined>()
  $effect(() => {
    if (medium) drive(sidebar, libraryShown)
  })
  /** What a screen reader is told (Copied, and why a copy failed). */
  let announcement = $state('')
  let modals: ModalFocus | undefined

  $effect(() => {
    void skills.load()
    return skills.listen()
  })

  // the Library overlay belongs to the in-between width only
  $effect(() => {
    if (!medium) libraryShown = false
  })

  f7ready(() => {
    modals = manageModalFocus(f7 as unknown as ModalEvents, document, () => document.querySelector<HTMLElement>('[data-testid="skills-add"], [data-testid="skills-list-back"]'))
  })
  $effect(() => {
    const space = pressWithSpace(document.body)
    return () => {
      space.destroy()
      modals?.stop()
    }
  })

  // Framework7 centres an iOS bar's title by measuring it: measure again when a title, a column or the width changes
  $effect(() => {
    void [skills.title, skills.skill?.name, skills.file?.path, skills.column, width, skills.editor?.path, skills.sheet?.kind]
    void tick().then(() => {
      if (!f7) return
      for (const navbar of document.querySelectorAll('.skills-app .navbar')) f7.navbar.size(navbar as HTMLElement)
    })
  })

  // the question before a skill or a file is deleted: an alert, Cancel leading, Delete trailing and red
  $effect(() => {
    const confirm = skills.confirm
    if (!confirm || !f7) return
    const name = confirm.kind === 'delete-skill' ? confirm.name : confirm.path
    const dialog = f7.dialog.create({
      title: `Delete “${escapeHtml(name)}”?`,
      text:
        confirm.kind === 'delete-skill'
          ? 'Agents that ask for it are told there is no such skill. An agent given it before keeps its copy.'
          : 'Agents given this skill earlier keep their copy.',
      cssClass: 'skills-confirm',
      destroyOnClose: true,
      buttons: [
        { text: 'Cancel', cssClass: 'skills-confirm-cancel' },
        { text: 'Delete', color: 'red', cssClass: 'skills-confirm-delete', onClick: () => void skills.confirmDelete() }
      ],
      on: {
        closed: () => {
          if (skills.confirm === confirm) skills.confirm = null
        }
      }
    })
    dialog.el.dataset.testid = 'skills-confirm'
    dialog.el.querySelector('.skills-confirm-cancel')?.setAttribute('data-testid', 'skills-confirm-cancel')
    dialog.el.querySelector('.skills-confirm-delete')?.setAttribute('data-testid', 'skills-confirm-delete')
    dialog.open()
  })

  // a delete the backend refused: said in an alert
  $effect(() => {
    const notice = skills.notice
    if (!notice || !f7) return
    const dialog = f7.dialog.create({
      title: escapeHtml(notice.title),
      text: escapeHtml(notice.message),
      cssClass: 'skills-notice',
      destroyOnClose: true,
      buttons: [{ text: 'OK', strong: true }],
      on: { closed: () => (skills.notice = null) }
    })
    dialog.el.dataset.testid = 'skills-notice'
    dialog.open()
  })

  /** Copy the shown file's text, and say so briefly (shown and announced). */
  async function copy(text: string): Promise<void> {
    try {
      await copyText(text)
      announcement = 'Copied'
      f7.toast.create({ text: 'Copied', position: 'bottom', closeTimeout: 1600, cssClass: 'skills-copied', destroyOnClose: true }).open()
    } catch (error) {
      vos.tracing.warn('could not copy the file’s text', { error: String(error) })
      announcement = 'The text could not be copied.'
      skills.notice = { title: 'Couldn’t Copy', message: 'This window isn’t allowed to use the clipboard. Select the text and copy it instead.' }
    }
    setTimeout(() => (announcement = ''), 2000)
  }

  /** The keyboard: Escape answers the modal on top, ⌘S saves the editor, ⌘N adds a skill, ⌘E edits the open file. */
  function onkeydown(event: KeyboardEvent): void {
    const top = modals?.top() ?? null
    if (event.key === 'Escape') {
      if (top?.type === 'dialog') {
        event.preventDefault()
        f7.dialog.close()
      } else if (top?.el.classList.contains('skills-editor') && !skills.discarding) {
        event.preventDefault()
        skills.cancelEditor()
      } else if (top?.el.classList.contains('skills-sheet')) {
        event.preventDefault()
        skills.closeSheet()
      } else if (!top && libraryShown) libraryShown = false
      return
    }
    if (!(event.metaKey || event.ctrlKey) || event.altKey) return
    const key = event.key.toLowerCase()
    if (key === 's' && skills.editor) {
      event.preventDefault()
      void skills.saveEditor()
    } else if (key === 'n' && !top && skills.loaded) {
      event.preventDefault()
      skills.openSheet('new-skill')
    } else if (key === 'e' && !top && skills.file) {
      event.preventDefault()
      skills.startEdit()
    }
  }
</script>

<svelte:window bind:innerWidth={width} {onkeydown} />

{#if !compact}
  <Panel
    left
    cover
    visibleBreakpoint={WIDE}
    bind:this={sidebar}
    onPanelClosed={() => (libraryShown = false)}
    class="skills-sidebar {medium ? 'overlay' : ''}"
    data-testid="skills-sidebar"
  >
    <View>
      <LibraryColumn {skills} compact={false} onchoose={() => (libraryShown = false)} />
    </View>
  </Panel>
{/if}

<Views class="skills-columns {compact ? 'compact' : 'regular'} {medium ? 'medium' : ''} show-{skills.column}">
  {#if compact}
    <View class="skills-col skills-col-library">
      <LibraryColumn {skills} compact onchoose={() => {}} />
    </View>
  {/if}
  <View class="skills-col skills-col-list">
    <SkillListColumn {skills} {compact} sidebarButton={medium} onshowlibrary={() => (libraryShown = true)} />
  </View>
  <View class="skills-col skills-col-detail">
    <SkillDetailColumn {skills} {compact} oncopy={(text) => void copy(text)} />
  </View>
</Views>

<SkillEditor {skills} {compact} />
<NameSheet {skills} />

<div class="announce" role="status" aria-live="polite" data-testid="skills-announce">{announcement}</div>

<style>
  :global(.skills-app .skills-columns) {
    display: flex;
  }
  :global(.skills-app .skills-col) {
    flex: 1 1 0;
    min-width: 0;
  }
  :global(.skills-app .skills-columns.regular .skills-col-list) {
    flex: 0 0 clamp(280px, 34vw, 340px);
    border-right: 0.5px solid var(--f7-list-item-border-color);
  }
  /* the skill pane, bar included, is on the primary ground; its Properties and Files cards are grey (decision 010) */
  :global(.skills-app .skills-col-detail) {
    --f7-page-bg-color: var(--skills-body-bg);
    --f7-bars-bg-color: var(--skills-body-bg);
    --f7-bars-bg-color-rgb: var(--skills-body-rgb);
    --f7-list-strong-bg-color: var(--skills-card-bg);
  }
  :global(.skills-app .skills-columns.medium .skills-col-list) {
    flex-basis: 300px;
  }
  :global(.skills-app .skills-columns.compact .skills-col) {
    display: none;
  }
  :global(.skills-app .skills-columns.compact.show-library .skills-col-library),
  :global(.skills-app .skills-columns.compact.show-list .skills-col-list),
  :global(.skills-app .skills-columns.compact.show-detail .skills-col-detail) {
    display: block;
  }
  :global(.skills-app .skills-sidebar) {
    --f7-panel-left-width: clamp(200px, 28.6vw, 280px);
    border-right: 0.5px solid var(--f7-list-item-border-color);
  }
  :global(.skills-app .skills-sidebar.overlay) {
    --f7-panel-left-width: 280px;
  }
  .announce {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
</style>
