<!-- @organism PageView — one page, open: its title, when it last changed and its text to read, with the pages under it and the field the next of those is named in; Edit opens the title and the text in a form sheet (Cancel, Edit Page and Done in its bar; Escape is Cancel), and Done keeps them; it is deleted, with the pages under it, after an action sheet asks -->
<script lang="ts">
  import {
    Block,
    BlockFooter,
    BlockHeader,
    BlockTitle,
    Icon,
    Link,
    List,
    ListInput,
    ListItem,
    Navbar,
    NavLeft,
    NavRight,
    NavTitle,
    Page as F7Page,
    Popup,
    Preloader,
    View
  } from 'framework7-svelte'
  import { tick } from 'svelte'
  type Page = VosApp.Projects.Page
  import Composer from '../molecules/Composer.svelte'
  import Question from '../molecules/Question.svelte'
  import type { Leaf } from '../lib/catalog'
  import { moment } from '../lib/dates'
  import { animate, focusOn } from '../lib/framework7'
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

  // the sheet keeps what it last showed while it slides away
  let shown = $state<PageDraft>({ title: '', body: '' })
  $effect(() => {
    if (edit) shown = edit
  })

  let asking = $state<number | null>(null)
  const confirming = $derived(asking === page.id)

  /** Keeping the page puts the focus back on the button that asked. */
  async function kept(): Promise<void> {
    asking = null
    await tick()
    focusOn(document, 'projects-page-remove')
  }

  const valueOf = (e: Event): string => (e.target as HTMLInputElement).value
</script>

<F7Page class="leaf">
  {#snippet fixedContent()}
    <Navbar>
      <NavLeft>
        <Link aria-label="Back to {from}" onclick={onback} data-testid="projects-page-back">
          <Icon icon="icon-back" aria-hidden="true" />
          <span class="from">{from}</span>
        </Link>
      </NavLeft>
      <NavRight>
        <Link disabled={body === null} aria-disabled={body === null} onclick={onrewrite} data-testid="projects-page-edit">Edit</Link>
        <Link
          color="red"
          aria-label="Delete the page"
          title="Delete the page"
          onclick={() => (asking = page.id)}
          data-testid="projects-page-remove"
        >
          <Icon f7="trash" aria-hidden="true" />
        </Link>
      </NavRight>
    </Navbar>
  {/snippet}
  <article class="text">
    {#if leaf.depth > 0}<BlockHeader data-testid="projects-page-path">{leaf.path.join(' › ')}</BlockHeader>{/if}
    <BlockTitle large role="heading" aria-level={1} data-testid="projects-page-title">{page.title}</BlockTitle>
    <BlockFooter data-testid="projects-page-edited">Edited {moment(page.updated)}</BlockFooter>
    <Block>
      {#if body === null}
        <Preloader role="status" aria-label="Reading the page" data-testid="projects-page-reading" />
      {:else if body.trim() === ''}
        <p class="blank" data-testid="projects-page-blank">Nothing is written here yet.</p>
      {:else}
        <p class="body" data-testid="projects-page-body">{body}</p>
      {/if}
    </Block>
  </article>
  {#if subpages.length > 0}
    <BlockTitle>Pages Under It</BlockTitle>
    <List inset strong dividers data-testid="projects-subpages">
      {#each subpages as sub (sub.id)}
        <ListItem link="#" title={sub.title} onclick={() => onopen(sub)} data-testid="projects-subpage-{sub.id}">
          {#snippet media()}
            <Icon f7="doc_text" size={22} color="gray" aria-hidden="true" />
          {/snippet}
        </ListItem>
      {/each}
    </List>
  {/if}
  <Composer {draft} label="New Page Under It" action="Add the page" testid="projects-new-subpage" {ondraft} {onadd} />
  <Question
    open={confirming}
    heading="Delete “{page.title}”?"
    message={subpages.length > 0 ? 'The pages under it are deleted with it.' : 'It cannot be brought back.'}
    action="Delete Page"
    testid="projects-page-confirm"
    onconfirm={() => {
      asking = null
      onremove(page)
    }}
    oncancel={() => void kept()}
  />
</F7Page>

<!-- Escape is Cancel while the sheet is open (a question's own Escape is its own) -->
<Popup
  opened={edit !== null}
  animate={animate()}
  closeByBackdropClick={false}
  closeOnEscape={false}
  swipeToClose={false}
  role="dialog"
  aria-modal="true"
  aria-label="Edit Page"
  onpopupopened={() => focusOn(document, 'projects-page-title-field')}
  onkeydown={(e: KeyboardEvent) => {
    if (edit && e.key === 'Escape' && !e.isComposing && !e.defaultPrevented) {
      e.preventDefault()
      // the question it may open listens for Escape on the page: this one is not its answer
      e.stopPropagation()
      oncancel()
    }
  }}
>
  <View init={false}>
    <F7Page>
      {#snippet fixedContent()}
        <Navbar>
          <NavLeft>
            <Link onclick={oncancel} data-testid="projects-page-cancel">Cancel</Link>
          </NavLeft>
          <NavTitle>Edit Page</NavTitle>
          <NavRight>
            <Link
              class="confirm"
              disabled={shown.title.trim() === ''}
              aria-disabled={shown.title.trim() === ''}
              onclick={onsave}
              data-testid="projects-page-done">Done</Link
            >
          </NavRight>
        </Navbar>
      {/snippet}
      <List inset strong dividers class="writing">
        <ListInput
          type="text"
          placeholder="Title"
          autocomplete="off"
          enterkeyhint="next"
          maxlength={120}
          value={shown.title}
          oninput={(e?: Event) => ontype({ title: valueOf(e!) })}
          data-testid="projects-page-title-field"
        />
        <ListInput
          type="textarea"
          placeholder="Start writing"
          maxlength={20000}
          value={shown.body}
          oninput={(e?: Event) => ontype({ body: valueOf(e!) })}
          data-testid="projects-page-text"
        />
      </List>
    </F7Page>
  </View>
</Popup>

<style>
  .from {
    display: inline-block;
    max-width: 180px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  /* a column of text a line of which can be read in one go */
  .text {
    display: block;
    max-width: 720px;
    margin: 0 auto;
  }
  .text :global(.block-title-large) {
    margin-bottom: 4px;
    white-space: normal;
    overflow-wrap: anywhere;
  }
  .text :global(.block-footer) {
    margin-top: 0;
  }
  .body {
    margin: 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .blank {
    margin: 0;
    color: var(--f7-block-footer-text-color);
  }
  :global(.navbar .confirm) {
    font-weight: 600;
  }
  /* the text takes the room the title leaves */
  :global(.writing textarea) {
    min-height: 320px;
  }
</style>
