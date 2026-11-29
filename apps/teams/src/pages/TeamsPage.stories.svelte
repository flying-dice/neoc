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
  /** A choice of an action sheet: the sheet draws its choices in its shadow root, so the canvas never finds them by id. */
  const sheetChoice = (canvas: Canvas, sheet: string, value: string): HTMLElement | null =>
    canvas.getByTestId(sheet).shadowRoot!.querySelector<HTMLElement>(`[data-testid="${sheet}-${value}"]`)
  /** Wait for a choice of an action sheet to be drawn (a plain error while it is not, so the wait logs nothing), and give it. */
  const choice = (canvas: Canvas, sheet: string, value: string): Promise<HTMLElement> =>
    waitFor(() => {
      const found = sheetChoice(canvas, sheet, value)
      if (!found) throw new Error(`${sheet}-${value} is not drawn yet`)
      return found
    })
  /** The input a kit field keeps in its shadow root. */
  const input = (canvas: Canvas, id: string): HTMLInputElement => canvas.getByTestId(id).shadowRoot!.querySelector('input')!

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
    await expect(canvas.getByTestId('teams-empty')).toHaveProperty('heading', 'Start a Channel for Your Team')
  }}
/>

<!-- The channels, with what is new in each; none open yet. -->
<Story
  name="The channels"
  play={async ({ canvas }) => {
    await appears(canvas, 'teams-channel-design-unread')
    await expect(canvas.getByTestId('teams-channel-design')).toHaveProperty('value', '1')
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

<!-- More, in the bar: an action sheet of Rename, Add Agent and Archive, pointing at it (in a narrow window it rises from
     the bottom, with Cancel). -->
<Story
  name="The channel menu"
  tags={['keep-focus']}
  play={async ({ canvas, userEvent }) => {
    await open(canvas, userEvent, 'general')
    await userEvent.click(canvas.getByTestId('teams-more'))
    await waitFor(() => expect(canvas.getByTestId('teams-menu')).toHaveProperty('open', true))
    await expect(await choice(canvas, 'teams-menu', 'rename')).toBeVisible()
    await expect(await choice(canvas, 'teams-menu', 'archive')).toHaveTextContent('Archive')
  }}
/>

<!-- New Channel: the sheet takes the channel's column, its name field has the focus. -->
<Story
  name="Starting a channel"
  tags={['keep-focus']}
  play={async ({ canvas, userEvent }) => {
    await appears(canvas, 'teams-new')
    await userEvent.click(canvas.getByTestId('teams-new'))
    await appears(canvas, 'teams-sheet')
    await waitFor(() => expect(canvas.getByTestId('teams-sheet-name').shadowRoot!.activeElement).not.toBeNull())
  }}
/>

<!-- A name typed, then Escape: the sheet asks first, and Keep Editing keeps it; Discard Changes leaves, and the focus is
     back on New Channel. -->
<Story
  name="Leaving a sheet with a name typed"
  tags={['play-only']}
  play={async ({ canvas, userEvent }) => {
    await appears(canvas, 'teams-new')
    await userEvent.click(canvas.getByTestId('teams-new'))
    await appears(canvas, 'teams-sheet')
    await userEvent.type(input(canvas, 'teams-sheet-name'), 'launch')
    await userEvent.keyboard('{Escape}')
    await waitFor(() => expect(canvas.getByTestId('teams-sheet-discard')).toHaveProperty('open', true))
    await expect(await choice(canvas, 'teams-sheet-discard', 'keep')).toBeVisible()
    await userEvent.click(await choice(canvas, 'teams-sheet-discard', 'keep'))
    await expect(input(canvas, 'teams-sheet-name')).toHaveValue('launch')
    await userEvent.click(canvas.getByTestId('teams-sheet-cancel'))
    await expect(await choice(canvas, 'teams-sheet-discard', 'discard')).toBeVisible()
    await userEvent.click(await choice(canvas, 'teams-sheet-discard', 'discard'))
    await waitFor(() => expect(canvas.queryByTestId('teams-sheet')).toBeNull())
    await waitFor(() => expect(canvas.getByTestId('teams-new').shadowRoot!.activeElement).not.toBeNull())
  }}
/>

<!-- The people and agents button: the channel's details in front of it, with Back to it. -->
<Story
  name="A channel's details"
  play={async ({ canvas, userEvent }) => {
    await open(canvas, userEvent, 'general')
    await userEvent.click(canvas.getByTestId('teams-people'))
    await appears(canvas, 'teams-details')
    await expect(canvas.getByTestId('teams-details-back')).toHaveTextContent('#general')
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

<!-- A narrow window: one pane at a time, the channel with a way back. (The stories spec also draws it wide.) -->
<Story
  name="Narrow"
  args={{ width: 420, height: 640 }}
  play={async ({ canvas, userEvent }) => {
    await open(canvas, userEvent, 'general')
  }}
/>

<Story
  name="The backend cannot be reached"
  args={{ backend: () => createFailingBackend() }}
  play={async ({ canvas }) => {
    await appears(canvas, 'teams-failure')
  }}
/>
