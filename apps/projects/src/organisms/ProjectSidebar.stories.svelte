<script module lang="ts">
  import { defineMeta } from '@storybook/addon-svelte-csf'
  import { View } from 'framework7-svelte'
  import { expect, fn } from 'storybook/test'
  import ProjectSidebar from './ProjectSidebar.svelte'
  import Framework7Frame from '../templates/Framework7Frame.svelte'
  type Project = VosApp.Projects.Project
  import { WEBSITE } from '../lib/fakeApi'
  import { APP } from '../lib/samples'

  interface Args {
    projects: readonly Project[]
    open: ReadonlyMap<number, number>
    selected?: number
    onselect: (project: Project) => void
    onnew: () => void
  }

  const onselect = fn<(project: Project) => void>()
  const onnew = fn<() => void>()

  /** The projects, and the way to start one. It keeps nothing: the pick and the wish for a new one go out. */
  const { Story } = defineMeta({
    title: 'Organisms/ProjectSidebar',
    component: ProjectSidebar,
    tags: ['autodocs'],
    args: { projects: [WEBSITE, APP], open: new Map([[1, 4], [2, 1]]), selected: 1, onselect, onnew },
    render: template
  })
</script>

{#snippet template(args: Args)}
  <div style="width:320px;height:460px">
    <Framework7Frame>
      <View init={false}>
        <ProjectSidebar {...args} />
      </View>
    </Framework7Frame>
  </div>
{/snippet}

<Story
  name="Projects"
  play={async ({ canvas, userEvent }) => {
    const web = canvas.getByTestId('projects-project-WEB')
    await expect(web).toHaveAttribute('aria-current', 'true')
    await expect(web.querySelector('.item-after')).toHaveTextContent('4')
    await userEvent.click(canvas.getByTestId('projects-project-APP').querySelector('a')!)
    await expect(onselect).toHaveBeenCalledWith(APP)
    await userEvent.click(canvas.getByTestId('projects-new'))
    await expect(onnew).toHaveBeenCalled()
  }}
/>

<Story
  name="None yet"
  args={{ projects: [], open: new Map(), selected: undefined }}
  play={async ({ canvas }) => {
    await expect(canvas.getByTestId('projects-list-empty')).toBeVisible()
  }}
/>
