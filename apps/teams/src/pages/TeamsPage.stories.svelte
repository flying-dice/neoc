<script module lang="ts">
  import { defineMeta } from '@storybook/addon-svelte-csf'
  import { expect, waitFor } from 'storybook/test'
  import AppWindow from '@vos/storybook/AppWindow.svelte'
  import pkg from '../../package.json'
  import TeamsPage from './TeamsPage.svelte'
  import { Teams } from '../lib/teams.svelte'
  import { createFailingBackend, createFakeBackend, type FakeBackend } from '../lib/fakeApi'
  import { ADA, MEMBERS, NOW, sample } from '../lib/samples'

  // the window the app asks for (package.json), and the smallest it allows
  const app = pkg.vos

  interface Args {
    width: number
    height: number
    /** The backend the story's window talks to: a fake in the page, never a host. A function, so each story has its own. */
    backend: () => FakeBackend
  }

  /** The Teams app in its window, on a fake backend: every state a person can bring it to. */
  const { Story } = defineMeta({
    title: 'Pages/Teams',
    component: TeamsPage,
    tags: ['app'],
    args: { width: app.window.w, height: app.window.h, backend: () => sample() },
    argTypes: { backend: { control: false } },
    render: template
  })

  type Canvas = { getByTestId(id: string): HTMLElement; queryByTestId(id: string): HTMLElement | null }
  type User = { click(element: Element): Promise<void>; type(element: Element, text: string): Promise<void>; keyboard(text: string): Promise<void> }
  const appears = (canvas: Canvas, id: string): Promise<void> => waitFor(() => expect(canvas.getByTestId(id)).toBeVisible())

  /** A window's state on the story's backend, its clock at the stories' hour. */
  function windowOn(backend: FakeBackend): Teams {
    const teams = new Teams(backend.rpc, backend.events, backend.members)
    teams.now = NOW
    return teams
  }

  /** Open a channel from the sidebar: a narrow window shows the channels first. */
  async function open(canvas: Canvas, user: User, name: string): Promise<void> {
    await appears(canvas, `teams-channel-${name}`)
    await user.click(canvas.getByTestId(`teams-channel-${name}`))
    await appears(canvas, 'teams-title')
  }
</script>

{#snippet template(args: Args)}
  <!-- one state per story, as each window has one -->
  {@const backend = args.backend()}
  {@const teams = windowOn(backend)}
  <AppWindow title={app.title} width={args.width} height={args.height} minWidth={app.window.minW} minHeight={app.window.minH}>
    <TeamsPage {teams} onlink={() => {}} />
  </AppWindow>
{/snippet}

<!-- A host with no channel yet: the way to start one. -->
<Story
  name="Just opened"
  args={{ backend: () => createFakeBackend({ members: MEMBERS, me: ADA.id }) }}
  play={async ({ canvas }) => {
    await appears(canvas, 'teams-empty')
    await expect(canvas.getByTestId('teams-empty')).toHaveAttribute('heading', 'Start a channel for your team')
  }}
/>

<!-- The channels, with what is new in each; none open yet. -->
<Story
  name="The channels"
  play={async ({ canvas }) => {
    await appears(canvas, 'teams-channel-design-mentions')
  }}
/>

<!-- #general open: its people and agents in the header, its messages, the composer. -->
<Story
  name="A channel"
  play={async ({ canvas, userEvent }) => {
    await open(canvas, userEvent, 'general')
    await appears(canvas, 'teams-message-6')
    await expect(canvas.getByTestId('teams-title')).toHaveTextContent('#general')
  }}
/>

<!-- A mention of Coder: it reads, thinks and writes over the composer, and its answer comes as it is written. -->
<Story
  name="An agent answers"
  tags={['play-only']}
  args={{ backend: () => sample({ step: 150 }) }}
  play={async ({ canvas, userEvent }) => {
    await open(canvas, userEvent, 'general')
    await userEvent.type(canvas.getByTestId('teams-composer-input'), '@Coder run the tests{Enter}')
    await appears(canvas, 'teams-activity')
    await waitFor(() => expect(canvas.queryByTestId('teams-activity')).toBeNull(), { timeout: 5000 })
    await waitFor(() => expect(canvas.getByTestId('teams-messages')).toHaveTextContent('The tests pass.'))
  }}
/>

<!-- The channel menu: Rename opens its sheet. -->
<Story
  name="Renaming a channel"
  play={async ({ canvas, userEvent }) => {
    await open(canvas, userEvent, 'general')
    await userEvent.click(canvas.getByTestId('teams-menu'))
    await userEvent.click(canvas.getByTestId('teams-menu-rename'))
    await appears(canvas, 'teams-sheet')
  }}
/>

<!-- The people stack opens the channel's details. -->
<Story
  name="Channel details"
  play={async ({ canvas, userEvent }) => {
    await open(canvas, userEvent, 'general')
    await userEvent.click(canvas.getByTestId('teams-people'))
    await appears(canvas, 'teams-details')
  }}
/>

<!-- An archived channel can be read, and takes no message. -->
<Story
  name="An archived channel"
  play={async ({ canvas, userEvent }) => {
    await appears(canvas, 'teams-archived-toggle')
    await userEvent.click(canvas.getByTestId('teams-archived-toggle'))
    await open(canvas, userEvent, 'old-launch')
    await appears(canvas, 'teams-archived-note')
  }}
/>

<!-- A narrow window: one pane at a time, the channel with a way back. -->
<Story
  name="Narrow"
  args={{ width: 420, height: 640 }}
  play={async ({ canvas, userEvent }) => {
    await open(canvas, userEvent, 'general')
    await appears(canvas, 'teams-back')
  }}
/>

<Story
  name="The backend cannot be reached"
  args={{ backend: () => createFailingBackend() }}
  play={async ({ canvas }) => {
    await appears(canvas, 'teams-failure')
  }}
/>
