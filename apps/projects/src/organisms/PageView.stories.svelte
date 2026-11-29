<script module lang="ts">
  import { defineMeta } from '@storybook/addon-svelte-csf'
  import { View } from 'framework7-svelte'
  import { expect, fn } from 'storybook/test'
  import PageView from './PageView.svelte'
  import Framework7Frame from '../templates/Framework7Frame.svelte'
  type Page = VosApp.Projects.Page
  import { tree, type Leaf } from '../lib/catalog'
  import { BODIES, PAGES } from '../lib/samples'
  import type { PageDraft } from '../lib/projects.svelte'

  /**
   * Wait (up to two seconds) until something holds. It asserts nothing: a failed try inside `waitFor` would be logged as
   * an error, so the assertion comes after.
   */
  async function until(holds: () => boolean): Promise<void> {
    for (let tries = 0; tries < 80 && !holds(); tries++) await new Promise((done) => setTimeout(done, 25))
  }

  interface Args {
    leaf: Leaf
    body: string | null
    edit: PageDraft | null
    subpages: readonly Page[]
    draft: string
    onrewrite: () => void
    ontype: (change: Partial<PageDraft>) => void
    onsave: () => void
    oncancel: () => void
    onremove: (page: Page) => void
    onopen: (page: Page) => void
    ondraft: (text: string) => void
    onadd: () => void
    onback: () => void
  }

  const leaves = tree(PAGES.filter((p) => p.project === 1))
  const design = leaves[0]!
  const colours = leaves[1]!
  const onrewrite = fn<() => void>()
  const ontype = fn<(change: Partial<PageDraft>) => void>()
  const onsave = fn<() => void>()
  const oncancel = fn<() => void>()
  const onremove = fn<(page: Page) => void>()
  const onopen = fn<(page: Page) => void>()
  const ondraft = fn<(text: string) => void>()
  const onadd = fn<() => void>()
  const onback = fn<() => void>()

  type Canvas = { getByTestId(id: string): HTMLElement }
  /** The form sheet slides up: wait until it is in place. */
  async function up(canvas: Canvas): Promise<void> {
    const sheet = (): Element | null => canvas.getByTestId('projects-page-done').closest('.popup')
    await until(() => !!sheet()?.classList.contains('modal-in'))
    await expect(sheet()).toHaveClass('modal-in')
  }

  /** One page, open: read, or rewritten. It keeps nothing: what is typed goes out. */
  const { Story } = defineMeta({
    title: 'Organisms/PageView',
    component: PageView,
    tags: ['autodocs'],
    args: { leaf: design, body: BODIES[1], edit: null, subpages: [PAGES[1]!, PAGES[2]!], draft: '', onrewrite, ontype, onsave, oncancel, onremove, onopen, ondraft, onadd, onback },
    render: template
  })
</script>

{#snippet template(args: Args)}
  <div style="width:720px;height:680px">
    <Framework7Frame>
      <View init={false}>
        <PageView {...args} />
      </View>
    </Framework7Frame>
  </div>
{/snippet}

<Story
  name="Reading"
  play={async ({ canvas, userEvent }) => {
    await expect(canvas.getByTestId('projects-page-title')).toHaveTextContent('Design')
    await expect(canvas.getByTestId('projects-page-body')).toHaveTextContent('Calm, plain, and quick to load.')
    await userEvent.click(canvas.getByTestId('projects-page-edit'))
    await expect(onrewrite).toHaveBeenCalled()
  }}
/>

<!-- A page under another says where it is, and the way back is to that page. -->
<Story
  name="A page under another"
  args={{ leaf: colours, body: BODIES[2], subpages: [] }}
  play={async ({ canvas }) => {
    await expect(canvas.getByTestId('projects-page-path')).toHaveTextContent('Design')
    await expect(canvas.getByTestId('projects-page-back')).toHaveAttribute('aria-label', 'Back to Design')
  }}
/>

<Story name="Not read yet" args={{ body: null, subpages: [] }} />

<Story name="Nothing written" args={{ body: '', subpages: [] }} />

<Story
  name="Rewriting"
  args={{ edit: { title: 'Design', body: BODIES[1] } }}
  play={async ({ canvas, userEvent }) => {
    await up(canvas)
    await expect(canvas.getByTestId('projects-page-text').querySelector('textarea')).toHaveValue(BODIES[1])
    // the focus is in the title when the sheet opens
    await until(() => document.activeElement === canvas.getByTestId('projects-page-title-field').querySelector('input'))
    await expect(canvas.getByTestId('projects-page-title-field').querySelector('input')).toHaveFocus()
    await userEvent.click(canvas.getByTestId('projects-page-done'))
    await expect(onsave).toHaveBeenCalled()
    // Cancel, and Escape in a field, leave: the page decides whether to ask first
    await userEvent.click(canvas.getByTestId('projects-page-cancel'))
    await expect(oncancel).toHaveBeenCalledTimes(1)
    await userEvent.type(canvas.getByTestId('projects-page-title-field').querySelector('input')!, '{Escape}')
    await expect(oncancel).toHaveBeenCalledTimes(2)
  }}
/>

<!-- A page needs a title: Done cannot be pressed without one. -->
<Story
  name="Rewriting, with no title"
  args={{ edit: { title: '', body: BODIES[1] } }}
  play={async ({ canvas }) => {
    await up(canvas)
    await expect(canvas.getByTestId('projects-page-done')).toHaveAttribute('aria-disabled', 'true')
  }}
/>
