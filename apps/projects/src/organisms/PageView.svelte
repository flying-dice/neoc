<!-- @organism PageView — one page, open: its title, when it last changed and its text to read, with the pages under it and the field the next of those is named in; Edit turns the title and the text into fields, as a sheet of iPadOS is (Cancel, Edit Page and Done in its bar; Escape is Cancel), and Done keeps them; it is deleted, with the pages under it, after an alert asks -->
<script lang="ts">
  type Page = VosApp.Projects.Page
  import { tick } from 'svelte'
  import Composer from '../molecules/Composer.svelte'
  import type { Leaf } from '../lib/catalog'
  import { moment } from '../lib/dates'
  import type { PageDraft } from '../lib/projects.svelte'

  interface Props {
    leaf: Leaf
    /** The text of the page; null until it has been read. */
    body: string | null
    /** The page as it is being rewritten, while it is. */
    edit: PageDraft | null
    /** The pages directly under it. */
    subpages: readonly Page[]
    /** What is typed as the title of the next page under it. */
    draft: string
    onrewrite: () => void
    ontype: (change: Partial<PageDraft>) => void
    onsave: () => void
    /** Cancel, or Escape: the page asks first when something was changed. */
    oncancel: () => void
    onremove: (page: Page) => void
    onopen: (page: Page) => void
    ondraft: (text: string) => void
    onadd: () => void
    onback: () => void
  }

  let { leaf, body, edit, subpages, draft, onrewrite, ontype, onsave, oncancel, onremove, onopen, ondraft, onadd, onback }: Props = $props()

  const page = $derived(leaf.page)
  // the way back is to the page it is under, or to the list of pages
  const from = $derived(leaf.path.at(-1) ?? 'Pages')

  // the focus goes into the form when Edit opens it: to the title, once the kit has drawn it
  let title = $state<(HTMLElement & { updateComplete: Promise<unknown> }) | undefined>()
  $effect(() => {
    const field = title
    if (field) void field.updateComplete.then(() => field.shadowRoot?.querySelector('input')?.focus())
  })

  let asking = $state<number | null>(null)
  let trash = $state<HTMLElement>()

  /** Cancelling the alert puts the focus back on the button that asked. */
  async function kept(button: HTMLElement | undefined): Promise<void> {
    asking = null
    await tick()
    button?.shadowRoot?.querySelector<HTMLElement>('button')?.focus()
  }
  const confirming = $derived(asking === page.id)
</script>

<!-- Escape is Cancel while the focus is in the form (a modal's own Escape, the alert's or the sheet's, is not in it) -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<section
  class="page"
  aria-label={edit ? 'Edit Page' : `Page ${page.title}`}
  onkeydown={(e) => {
    if (edit && e.key === 'Escape' && !e.isComposing && !e.defaultPrevented) {
      e.preventDefault()
      oncancel()
    }
  }}
>
  <header class="bar" class:sheet={edit}>
    {#if edit}
      <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <ui-button id="projects-page-cancel" variant="plain" bar hit onclick={oncancel} data-testid="projects-page-cancel">Cancel</ui-button>
      <h2>Edit Page</h2>
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <ui-button variant="plain" bar confirm hit disabled={edit.title.trim() === ''} onclick={onsave} data-testid="projects-page-done">Done</ui-button>
    {:else}
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <ui-button variant="plain" bar hit label="Back to {from}" onclick={onback} data-testid="projects-page-back">
        <ui-icon slot="icon" name="chevron.left"></ui-icon>
        <span class="from">{from}</span>
      </ui-button>
      <span class="gap"></span>
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <ui-button id="projects-page-edit" variant="plain" bar hit disabled={body === null} onclick={onrewrite} data-testid="projects-page-edit">Edit</ui-button>
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <ui-button
        variant="plain"
        square
        bar
        hit
        label="Delete the page"
        bind:this={trash}
        title="Delete the page"
        disabled={confirming}
        onclick={() => (asking = page.id)}
        data-testid="projects-page-remove"
      >
        <ui-icon slot="icon" name="trash"></ui-icon>
      </ui-button>
    {/if}
  </header>
  {#if confirming}
    <ui-alert
      open
      destructive
      action-label="Delete"
      heading="Delete “{page.title}”?"
      message={subpages.length > 0 ? 'The pages under it are deleted with it.' : 'It cannot be brought back.'}
      data-testid="projects-page-confirm"
      oncancel={() => void kept(trash)}
      onconfirm={() => {
        asking = null
        onremove(page)
      }}
    ></ui-alert>
  {/if}
  {#if edit}
    <div class="writing">
      <ui-text-field
        label="Title"
        placeholder="Design"
        autocomplete="off"
        enterkeyhint="next"
        maxlength={120}
        bind:this={title}
        value={edit.title}
        oninput={(e) => ontype({ title: (e.currentTarget as unknown as { value: string }).value })}
        data-testid="projects-page-title-field"
      ></ui-text-field>
      <ui-text-area
        label="Text"
        placeholder="Start writing"
        maxlength={20000}
        value={edit.body}
        oninput={(e) => ontype({ body: (e.currentTarget as unknown as { value: string }).value })}
        data-testid="projects-page-text"
      ></ui-text-area>
    </div>
  {:else}
    <div class="scroll">
      <article>
        {#if leaf.depth > 0}<p class="path" data-testid="projects-page-path">{leaf.path.join(' › ')}</p>{/if}
        <h1 data-testid="projects-page-title">{page.title}</h1>
        <p class="edited" data-testid="projects-page-edited">Edited {moment(page.updated)}</p>
        {#if body === null}
          <ui-spinner label="Reading the page" data-testid="projects-page-reading"></ui-spinner>
        {:else if body.trim() === ''}
          <p class="blank" data-testid="projects-page-blank">Nothing is written here yet.</p>
        {:else}
          <p class="body" data-testid="projects-page-body">{body}</p>
        {/if}
      </article>
      {#if subpages.length > 0}
        <ui-list variant="inset" label="Pages under {page.title}" data-testid="projects-subpages">
          <ui-section header="Pages Under It">
            {#each subpages as sub (sub.id)}
              <ui-row
                tappable
                chevron
                heading={sub.title}
                icon="doc"
                icon-color="gray"
                onpress={() => onopen(sub)}
                data-testid="projects-subpage-{sub.id}"
              ></ui-row>
            {/each}
          </ui-section>
        </ui-list>
      {/if}
      <div class="new">
        <Composer {draft} label="New Page Under It" placeholder="Colours" action="Add the page" testid="projects-new-subpage" {ondraft} {onadd} />
      </div>
    </div>
  {/if}
</section>

<style>
  .page {
    box-sizing: border-box;
    height: 100%;
    /* the top clears the window's grabber, which the shell draws over the frame */
    padding-top: 28px;
    display: flex;
    flex-direction: column;
    background: var(--bg);
  }
  .bar {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 44px;
    padding: 0 12px;
  }
  .gap {
    flex: 1;
  }
  /* a sheet's bar: Cancel, its title centred, and the confirming item */
  .bar.sheet {
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    padding-bottom: 8px;
    border-bottom: 1px solid var(--separator);
  }
  .bar.sheet > ui-button:last-child {
    justify-self: end;
  }
  .bar.sheet > ui-button:first-child {
    justify-self: start;
  }
  .bar h2 {
    margin: 0;
    font: var(--type-headline);
    letter-spacing: var(--tracking-body);
  }
  .from {
    display: inline-block;
    max-width: 180px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    vertical-align: bottom;
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
  }
  /* a column of text a line of which can be read in one go */
  article,
  .writing {
    box-sizing: border-box;
    width: 100%;
    max-width: 720px;
    margin: 0 auto;
    padding: 8px 24px 16px;
  }
  .path {
    margin: 0 0 2px;
    font: var(--type-footnote);
    letter-spacing: var(--tracking-footnote);
    color: var(--label-secondary);
  }
  /* the page's own title heads its text: Title 1, as the large title is for a column's root (NAV-08) */
  h1 {
    margin: 0;
    font: var(--type-title1);
    font-weight: 700;
    letter-spacing: var(--tracking-title1);
    overflow-wrap: anywhere;
  }
  .edited {
    margin: 2px 0 16px;
    font: var(--type-footnote);
    letter-spacing: var(--tracking-footnote);
    color: var(--label-secondary);
  }
  .body {
    margin: 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .blank {
    margin: 0;
    color: var(--label-secondary);
  }
  ui-list,
  .new {
    box-sizing: border-box;
    display: block;
    max-width: 720px;
    margin: 0 auto;
  }
  .new {
    padding: 0 24px 20px;
  }
  .writing {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  /* the text takes the room the title leaves */
  ui-text-area {
    flex: 1;
  }
</style>
