<script module lang="ts">
  import { defineMeta } from '@storybook/addon-svelte-csf'
  import { expect, fn } from 'storybook/test'
  import ProjectForm from './ProjectForm.svelte'
  import Framework7Frame from '../templates/Framework7Frame.svelte'
  import type { Problems, ProjectDraft } from '../lib/projects.svelte'

  /**
   * Wait (up to two seconds) until something holds. It asserts nothing: a failed try inside `waitFor` would be logged as
   * an error, so the assertion comes after.
   */
  async function until(holds: () => boolean): Promise<void> {
    for (let tries = 0; tries < 80 && !holds(); tries++) await new Promise((done) => setTimeout(done, 25))
  }

  interface Args {
    open: boolean
    draft: ProjectDraft
    problems: Problems<'name' | 'key'>
    ready: boolean
    refused: string | null
    busy: boolean
    ondraft: (change: Partial<ProjectDraft>) => void
    onadd: () => void
    oncancel: () => void
  }

  const ondraft = fn<(change: Partial<ProjectDraft>) => void>()
  const onadd = fn<() => void>()
  const oncancel = fn<() => void>()
  const NOT_A_KEY = 'A key is two to five letters or digits, a letter first, like WEB.'

  type Canvas = { getByTestId(id: string): HTMLElement }
  const field = (canvas: Canvas, id: string): HTMLInputElement => canvas.getByTestId(id).querySelector('input')!
  /** The sheet slides up: wait until it is in place. */
  async function up(canvas: Canvas): Promise<void> {
    await until(() => canvas.getByTestId('projects-starting').classList.contains('modal-in'))
    await expect(canvas.getByTestId('projects-starting')).toHaveClass('modal-in')
  }

  /** A new project as it is typed, in a form sheet. Add cannot be pressed until there is a name and a key with nothing wrong with them. */
  const { Story } = defineMeta({
    title: 'Molecules/ProjectForm',
    component: ProjectForm,
    tags: ['autodocs'],
    args: { open: true, draft: { name: '', key: '' }, problems: { name: null, key: null }, ready: false, refused: null, busy: false, ondraft, onadd, oncancel },
    beforeEach: () => {
      ondraft.mockClear()
      onadd.mockClear()
      oncancel.mockClear()
    },
    render: template
  })
</script>

{#snippet template(args: Args)}
  <div style="width:720px;height:680px">
    <Framework7Frame>
      <ProjectForm {...args} />
    </Framework7Frame>
  </div>
{/snippet}

<!-- Nothing to add yet: Add cannot be pressed, and the footer says what the key is for. -->
<Story
  name="Empty"
  play={async ({ canvas, userEvent }) => {
    await up(canvas)
    await expect(canvas.getByTestId('projects-form-add')).toHaveAttribute('aria-disabled', 'true')
    await expect(canvas.getByTestId('projects-form')).toHaveClass('note')
    // the name has the focus when the sheet opens
    await until(() => document.activeElement === field(canvas, 'projects-form-name'))
    await expect(field(canvas, 'projects-form-name')).toHaveFocus()
    await userEvent.click(canvas.getByTestId('projects-form-cancel'))
    await expect(oncancel).toHaveBeenCalledTimes(1)
  }}
/>

<!-- Escape in a field is Cancel: the page decides whether to ask first. -->
<Story
  name="Escape"
  tags={['play-only']}
  play={async ({ canvas, userEvent }) => {
    await up(canvas)
    await userEvent.type(field(canvas, 'projects-form-name'), '{Escape}')
    await expect(oncancel).toHaveBeenCalledTimes(1)
  }}
/>

<Story
  name="Typed"
  args={{ draft: { name: 'Website', key: 'WEB' }, ready: true }}
  play={async ({ canvas, userEvent }) => {
    await up(canvas)
    await expect(canvas.getByTestId('projects-form')).toHaveTextContent('Its issues are numbered under the key: WEB-1, WEB-2.')
    await userEvent.click(canvas.getByTestId('projects-form-add'))
    await expect(onadd).toHaveBeenCalledTimes(1)
    // Return in a field adds too
    await userEvent.type(field(canvas, 'projects-form-key'), '{Enter}')
    await expect(onadd).toHaveBeenCalledTimes(2)
  }}
/>

<!-- A key that is wrong is quiet until the person leaves it: then the footer says what is wrong, and Add cannot be pressed. -->
<Story
  name="A key that is not a key"
  args={{ draft: { name: 'Website', key: '1' }, problems: { name: null, key: NOT_A_KEY } }}
  play={async ({ canvas, userEvent }) => {
    await up(canvas)
    await expect(canvas.getByTestId('projects-form')).toHaveClass('note')
    await userEvent.click(field(canvas, 'projects-form-key'))
    await userEvent.tab()
    await expect(canvas.getByTestId('projects-form')).toHaveTextContent(NOT_A_KEY)
    await expect(canvas.getByTestId('projects-form')).toHaveClass('problem')
    await expect(canvas.getByTestId('projects-form-add')).toHaveAttribute('aria-disabled', 'true')
  }}
/>

<!-- What only the backend knows comes back to the same footer. -->
<Story
  name="A key that is taken"
  args={{ draft: { name: 'Web Shop', key: 'WEB' }, ready: true, refused: 'Another project has the key WEB.' }}
  play={async ({ canvas }) => {
    await up(canvas)
    await expect(canvas.getByTestId('projects-form')).toHaveTextContent('Another project has the key WEB.')
    await expect(canvas.getByTestId('projects-form')).toHaveClass('problem')
  }}
/>

<Story
  name="Adding"
  args={{ draft: { name: 'Website', key: 'WEB' }, ready: true, busy: true }}
  play={async ({ canvas }) => {
    await up(canvas)
    await expect(canvas.getByTestId('projects-form-busy')).toBeVisible()
  }}
/>
