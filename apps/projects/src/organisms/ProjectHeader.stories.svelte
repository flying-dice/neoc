<script module lang="ts">
  import { defineMeta } from '@storybook/addon-svelte-csf'
  import { Page, View } from 'framework7-svelte'
  import { expect, fn } from 'storybook/test'
  import ProjectHeader from './ProjectHeader.svelte'
  import Framework7Frame from '../templates/Framework7Frame.svelte'
  type Project = VosApp.Projects.Project
  import { WEBSITE } from '../lib/fakeApi'
  import type { Tab } from '../lib/catalog'

  /**
   * Wait (up to two seconds) until something holds. It asserts nothing: a failed try inside `waitFor` would be logged as
   * an error, so the assertion comes after.
   */
  async function until(holds: () => boolean): Promise<void> {
    for (let tries = 0; tries < 80 && !holds(); tries++) await new Promise((done) => setTimeout(done, 25))
  }

  interface Args {
    project: Project
    tab: Tab
    back?: boolean
    ontab: (tab: Tab) => void
    onremove: (project: Project) => void
    onback?: () => void
  }

  const ontab = fn<(tab: Tab) => void>()
  const onremove = fn<(project: Project) => void>()
  const onback = fn<() => void>()

  /** The project that is shown, and what of it. Deleting it asks first. */
  const { Story } = defineMeta({
    title: 'Organisms/ProjectHeader',
    component: ProjectHeader,
    tags: ['autodocs'],
    args: { project: WEBSITE, tab: 'board', back: false, ontab, onremove, onback },
    render: template
  })
</script>

{#snippet template(args: Args)}
  <div style="width:640px;height:360px">
    <Framework7Frame>
      <View init={false}>
        <Page subnavbar>
          {#snippet fixedContent()}
            <ProjectHeader {...args} />
          {/snippet}
        </Page>
      </View>
    </Framework7Frame>
  </div>
{/snippet}

<Story
  name="On the board"
  play={async ({ canvas, userEvent }) => {
    await expect(canvas.getByTestId('projects-title')).toHaveTextContent('Website')
    await expect(canvas.getByTestId('projects-tab-board')).toHaveAttribute('aria-pressed', 'true')
    await userEvent.click(canvas.getByTestId('projects-tab-pages'))
    await expect(ontab).toHaveBeenCalledWith('pages')
  }}
/>

<Story
  name="In a narrow window"
  args={{ back: true, tab: 'pages' }}
  play={async ({ canvas, userEvent }) => {
    await userEvent.click(canvas.getByTestId('projects-back'))
    await expect(onback).toHaveBeenCalled()
  }}
/>

<Story
  name="Deleting asks first"
  tags={['play-only']}
  play={async ({ canvas, userEvent }) => {
    await userEvent.click(canvas.getByTestId('projects-delete'))
    await until(() => canvas.getByTestId('projects-confirm').classList.contains('modal-in'))
    await expect(canvas.getByTestId('projects-confirm')).toHaveClass('modal-in')
    await expect(canvas.getByTestId('projects-confirm')).toHaveTextContent('Its issues and its pages are deleted with it.')
    await expect(onremove).not.toHaveBeenCalled()
    // the focus is on the first choice, and the keyboard can make it
    await until(() => document.activeElement === canvas.getByTestId('projects-confirm-confirm'))
    await expect(canvas.getByTestId('projects-confirm-confirm')).toHaveFocus()
    await userEvent.keyboard('{Enter}')
    await expect(onremove).toHaveBeenCalledWith(WEBSITE)
  }}
/>
