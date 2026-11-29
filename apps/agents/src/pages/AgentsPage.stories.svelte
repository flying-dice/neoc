<script module lang="ts">
  import { defineMeta } from '@storybook/addon-svelte-csf'
  import { expect, waitFor } from 'storybook/test'
  import { alertButton, alertDialog, avatarBox, readText } from '@vos/storybook/kit'
  import AppWindow from '@vos/storybook/AppWindow.svelte'
  import pkg from '../../package.json'
  import AgentsPage from './AgentsPage.svelte'
  import { Agents } from '../lib/agents.svelte'
  import { ADA, CODER, ECHO, GRACE, MEMBERS, SCRIPTED, UNREACHABLE, conversation, createFailingBackend, createFakeBackend, type FakeBackend } from '../lib/fakeApi'

  // the window the app asks for (package.json), and the smallest it allows
  const app = pkg.vos

  /** A choice of an action sheet: the sheet draws its choices in its shadow root, so the canvas never finds them by id. */
  function sheetChoice(canvas: { getByTestId(id: string): HTMLElement }, sheet: string, value: string): HTMLElement {
    return canvas.getByTestId(sheet).shadowRoot!.querySelector<HTMLElement>(`[data-testid="${sheet}-${value}"]`)!
  }

  interface Args {
    width: number
    height: number
    /** The backend the story's window talks to: a fake in the page, never a host. A function, so each story has its own. */
    backend: () => FakeBackend
  }

  const TALK = conversation('a', 'What is 12 times 7?', [
    ['user', 'What is 12 times 7?'],
    ['assistant', '12 times 7 is 84.']
  ])
  const withChats = (): FakeBackend => createFakeBackend({ chats: [TALK, conversation('b', 'Plan the week', [['user', 'Plan the week']])] })
  /** A chat the people of the host share: each says who they are over what they said. The calls are made as Ada. */
  const shared = (): FakeBackend =>
    createFakeBackend({
      chats: [
        conversation('s', 'What is 12 times 7?', [
          { kind: 'user', text: 'What is 12 times 7?', sender: ADA.id },
          ['assistant', '12 times 7 is 84.'],
          { kind: 'user', text: 'And divided by 4?', sender: GRACE.id },
          ['assistant', 'It is 21.']
        ])
      ],
      members: MEMBERS,
      me: ADA.id
    })

  /** The Agents app in its window, on a fake backend: every state a person can bring it to. */
  const { Story } = defineMeta({
    title: 'Pages/Agents',
    component: AgentsPage,
    tags: ['app'],
    args: { width: app.window.w, height: app.window.h, backend: () => createFakeBackend() },
    argTypes: { backend: { control: false } },
    render: template
  })

  type Canvas = { getByTestId(id: string): HTMLElement; queryByTestId(id: string): HTMLElement | null }
  type User = {
    click(element: Element): Promise<void>
    type(element: Element, text: string, options?: { initialSelectionStart: number; initialSelectionEnd: number }): Promise<void>
  }
  /** The kit's text field holds the real input in its shadow tree. */
  const input = (canvas: Canvas): HTMLInputElement =>
    canvas.getByTestId('agents-composer-input').shadowRoot!.querySelector('input')!
  const field = (canvas: Canvas, id: string): HTMLInputElement => canvas.getByTestId(id).shadowRoot!.querySelector('input')!
  const appears = (canvas: Canvas, id: string): Promise<void> => waitFor(() => expect(canvas.getByTestId(id)).toBeVisible())
  const said = (canvas: Canvas, text: string): Promise<void> =>
    waitFor(() => expect(canvas.getByTestId('agents-thread')).toHaveTextContent(text))

  async function startChat(canvas: Canvas, user: User): Promise<void> {
    await appears(canvas, 'agents-agent-scripted')
    await user.click(canvas.getByTestId('agents-agent-scripted'))
    await appears(canvas, 'agents-composer-input')
  }
  async function say(canvas: Canvas, user: User, text: string): Promise<void> {
    // the testing library keeps its own idea of what the field holds, and misses the app emptying it after a send: type
    // over whatever it thinks is there
    await user.type(input(canvas), `${text}{Enter}`, { initialSelectionStart: 0, initialSelectionEnd: 1000 })
  }
</script>

{#snippet template(args: Args)}
  <!-- one state per story, as each window has one -->
  {@const backend = args.backend()}
  {@const agents = new Agents(backend.rpc, backend.events, backend.members)}
  <AppWindow
    title={app.title}
    width={args.width}
    height={args.height}
    minWidth={app.window.minW}
    minHeight={app.window.minH}
  >
    <AgentsPage {agents} onlink={() => {}} />
  </AppWindow>
{/snippet}

<!-- Nothing yet: who can be chatted with, and what to do. -->
<Story
  name="Just opened"
  play={async ({ canvas }) => {
    await appears(canvas, 'agents-agent-scripted')
    await expect(canvas.getByTestId('agents-no-chats')).toBeInTheDocument()
    await expect(canvas.getByTestId('agents-no-chat')).toBeInTheDocument()
  }}
/>

<!-- Nobody to chat with: an agent's type is chosen first, then a remote one is added by its name and its ACP address, and can be chatted with at once. -->
<Story
  name="Adding the first agent"
  args={{ backend: () => createFakeBackend({ agents: [] }) }}
  play={async ({ canvas, userEvent }) => {
    // the sidebar's own way to add one is there in a window of any width
    await appears(canvas, 'agents-add')
    await userEvent.click(canvas.getByTestId('agents-add'))
    await appears(canvas, 'agents-types')
    await userEvent.click(canvas.getByTestId('agents-type-remote'))
    await appears(canvas, 'agents-form')
    await expect(canvas.getByTestId('agents-form-save')).toHaveProperty('disabled', true)
    await userEvent.type(field(canvas, 'agents-form-name'), 'Ada')
    await userEvent.type(field(canvas, 'agents-form-url'), 'ftp://example.com')
    await userEvent.click(canvas.getByTestId('agents-form-save'))
    await waitFor(() =>
      expect(canvas.getByTestId('agents-form-agent')).toHaveProperty('footer', 'The address must be a ws:// or wss:// URL, like ws://example.com:5424/acp.')
    )
    await userEvent.type(field(canvas, 'agents-form-url'), 'ws://example.com:5424/acp', { initialSelectionStart: 0, initialSelectionEnd: 1000 })
    await userEvent.click(canvas.getByTestId('agents-form-save'))
    await appears(canvas, 'agents-agent-agent-1')
    await expect(canvas.queryByTestId('agents-form')).toBeNull()
  }}
/>

<!-- A container agent is added with its image, chosen from Docker's, and its command; its chats run in containers of their own. -->
<Story
  name="Adding a container agent"
  args={{ backend: () => createFakeBackend({ agents: [SCRIPTED] }) }}
  play={async ({ canvas, userEvent }) => {
    await appears(canvas, 'agents-add')
    await userEvent.click(canvas.getByTestId('agents-add'))
    await appears(canvas, 'agents-type-container')
    await userEvent.click(canvas.getByTestId('agents-type-container'))
    await appears(canvas, 'agents-form-image')
    await expect(field(canvas, 'agents-form-folder')).toHaveValue('/workspace')
    await userEvent.type(field(canvas, 'agents-form-name'), 'Coder')
    await userEvent.type(field(canvas, 'agents-form-image'), 'agent-coder:1')
    await userEvent.type(field(canvas, 'agents-form-command'), 'claude-code-acp')
    await userEvent.click(canvas.getByTestId('agents-form-save'))
    await appears(canvas, 'agents-agent-agent-1')
    await expect(canvas.getByTestId('agents-agent-agent-1')).toHaveProperty('subheading', 'Container')
  }}
/>

<!-- Docker cannot be reached: a container agent's chat says so, and another Docker can be chosen; a remote agent's chat never asks. -->
<Story
  name="Docker cannot be reached"
  args={{ backend: () => createFakeBackend({ agents: [CODER, ECHO, SCRIPTED], engine: UNREACHABLE }) }}
  play={async ({ canvas, userEvent }) => {
    await appears(canvas, 'agents-agent-scripted')
    await userEvent.click(canvas.getByTestId('agents-agent-scripted'))
    await appears(canvas, 'agents-composer-input')
    await userEvent.click(canvas.getByTestId('agents-agent-coder'))
    await appears(canvas, 'agents-down')
  }}
/>

<!-- Docker cannot be reached, and nothing open needs it: no agents yet, the type picker, and a remote agent's form say nothing of it. -->
<Story
  name="Docker cannot be reached, and no container agent is open"
  args={{ backend: () => createFakeBackend({ agents: [], engine: UNREACHABLE }) }}
  play={async ({ canvas, userEvent }) => {
    await appears(canvas, 'agents-add-first')
    await expect(canvas.queryByTestId('agents-down')).toBeNull()
    await userEvent.click(canvas.getByTestId('agents-add-first'))
    await appears(canvas, 'agents-types')
    await expect(canvas.queryByTestId('agents-down')).toBeNull()
    await userEvent.click(canvas.getByTestId('agents-type-remote'))
    await appears(canvas, 'agents-form')
    await expect(canvas.queryByTestId('agents-down')).toBeNull()
  }}
/>

<!-- An agent's chat has the way to change the agent: its name, address, folder and token, or to remove it. -->
<Story
  name="Changing an agent"
  play={async ({ canvas, userEvent }) => {
    await userEvent.click(canvas.getByTestId('agents-agent-scripted'))
    await appears(canvas, 'agents-edit-scripted')
    await userEvent.click(canvas.getByTestId('agents-edit-scripted'))
    await appears(canvas, 'agents-form-remove')
    await expect(field(canvas, 'agents-form-name')).toHaveValue('Scripted agent')
  }}
/>

<!-- Cancel leaves a form at once while nothing is changed, and asks first once something is: Keep Editing keeps it, Discard Changes throws it away; the focus goes into the form, and back to the row that opened it. -->
<Story
  name="Leaving the form"
  tags={['play-only']}
  play={async ({ canvas, userEvent }) => {
    await userEvent.click(canvas.getByTestId('agents-agent-scripted'))
    await appears(canvas, 'agents-edit-scripted')
    await userEvent.click(canvas.getByTestId('agents-edit-scripted'))
    await appears(canvas, 'agents-form')
    // nothing changed: Cancel leaves at once
    await userEvent.click(canvas.getByTestId('agents-form-cancel'))
    await waitFor(() => expect(canvas.queryByTestId('agents-form')).toBeNull())
    // something typed: Escape asks, and Keep Editing keeps what was typed
    await userEvent.click(canvas.getByTestId('agents-agent-scripted'))
    await appears(canvas, 'agents-edit-scripted')
    await userEvent.click(canvas.getByTestId('agents-edit-scripted'))
    await appears(canvas, 'agents-form')
    await userEvent.type(field(canvas, 'agents-form-name'), ' two')
    await userEvent.keyboard('{Escape}')
    await waitFor(() => expect(canvas.getByTestId('agents-form-discard')).toHaveProperty('open', true))
    await waitFor(() => expect(sheetChoice(canvas, 'agents-form-discard', 'keep')).toBeTruthy())
    await userEvent.click(sheetChoice(canvas, 'agents-form-discard', 'keep'))
    await waitFor(() => expect(canvas.getByTestId('agents-form-discard')).toHaveProperty('open', false))
    await expect(field(canvas, 'agents-form-name')).toHaveValue('Scripted agent two')
    // Discard Changes leaves, and the agent is as it was
    await userEvent.click(canvas.getByTestId('agents-form-cancel'))
    await waitFor(() => expect(canvas.getByTestId('agents-form-discard')).toHaveProperty('open', true))
    await waitFor(() => expect(sheetChoice(canvas, 'agents-form-discard', 'discard')).toBeTruthy())
    await userEvent.click(sheetChoice(canvas, 'agents-form-discard', 'discard'))
    await waitFor(() => expect(canvas.queryByTestId('agents-form')).toBeNull())
    await expect(canvas.getByTestId('agents-agent-scripted')).toHaveProperty('heading', 'Scripted agent')
  }}
/>

<!-- Chats from before are listed; none is open until one is picked. -->
<Story
  name="Chats from before"
  args={{ backend: withChats }}
  play={async ({ canvas }) => {
    await appears(canvas, 'agents-chat-a')
    await expect(canvas.getByTestId('agents-chat-b')).toHaveProperty('heading', 'Plan the week')
  }}
/>

<Story
  name="A chat open"
  args={{ backend: withChats }}
  play={async ({ canvas, userEvent }) => {
    await appears(canvas, 'agents-chat-a')
    await userEvent.click(canvas.getByTestId('agents-chat-a'))
    await said(canvas, '12 times 7 is 84.')
    await expect(canvas.getByTestId('agents-chat-a')).toHaveAttribute('selected', '')
    await expect(canvas.getByTestId('agents-title')).toHaveTextContent('What is 12 times 7?')
    // an agent without a picture: its initials beside its name in the chat's bar
    await expect(avatarBox(canvas.getByTestId('agents-avatar-thread').querySelector('ui-avatar')!)).toHaveAttribute('data-initials', 'SA')
  }}
/>

<!-- A chat the people of the host share: over each person's message, their avatar and name. What Ada sends now is hers. -->
<Story
  name="A chat several people are in"
  args={{ backend: shared }}
  play={async ({ canvas, userEvent }) => {
    await appears(canvas, 'agents-chat-s')
    await userEvent.click(canvas.getByTestId('agents-chat-s'))
    await said(canvas, 'It is 21.')
    await waitFor(() => expect(readText(canvas.getByTestId('agents-message-1-sender'))).toContain('Ada Lovelace'))
    await expect(readText(canvas.getByTestId('agents-message-3-sender'))).toContain('Grace Hopper')
    await say(canvas, userEvent, 'hello')
    await said(canvas, 'Hi there')
    await expect(readText(canvas.getByTestId('agents-message-5-sender'))).toContain('Ada Lovelace')
  }}
/>

<!-- Deleting a chat asks first: Cancel keeps it, Delete takes it off the list. -->
<Story
  name="Deleting a chat"
  args={{ backend: withChats }}
  play={async ({ canvas, userEvent }) => {
    await appears(canvas, 'agents-chat-a')
    await userEvent.click(canvas.getByTestId('agents-chat-a'))
    await appears(canvas, 'agents-remove-chat')
    await userEvent.click(canvas.getByTestId('agents-remove-chat'))
    await waitFor(() => expect(alertDialog(canvas.getByTestId('agents-confirm'))).toHaveTextContent('Delete this chat?'))
    await userEvent.click(alertButton(canvas.getByTestId('agents-confirm'), 'cancel'))
    await waitFor(() => expect(canvas.queryByTestId('agents-confirm')).toBeNull())
    await userEvent.click(canvas.getByTestId('agents-remove-chat'))
    await appears(canvas, 'agents-confirm')
    await userEvent.click(alertButton(canvas.getByTestId('agents-confirm'), 'action'))
    await waitFor(() => expect(canvas.queryByTestId('agents-chat-a')).toBeNull())
    await expect(canvas.getByTestId('agents-chat-b')).toBeInTheDocument()
  }}
/>

<!-- A new chat, a message, the agent's answer: the first message makes the chat, and names it. -->
<Story
  name="A first message answered"
  play={async ({ canvas, userEvent }) => {
    await startChat(canvas, userEvent)
    // the chat is not made, nor listed, until something is said in it
    await expect(canvas.queryByTestId('agents-chat-chat-1')).toBeNull()
    await say(canvas, userEvent, 'hello')
    await said(canvas, 'Hi there')
    await appears(canvas, 'agents-composer-send')
    await expect(canvas.getByTestId('agents-title')).toHaveTextContent('hello')
    await waitFor(() => expect(canvas.getByTestId('agents-chat-chat-1')).toHaveProperty('heading', 'hello'))
    await expect(input(canvas)).toHaveValue('')
  }}
/>

<!-- The agent is answering: what it has said so far, the line over the composer says it is at work, and the button stops it. -->
<Story
  name="An answer on its way"
  play={async ({ canvas, userEvent }) => {
    await startChat(canvas, userEvent)
    await say(canvas, userEvent, 'slow')
    await said(canvas, 'Thinking')
    await expect(canvas.getByTestId('agents-status')).toHaveTextContent('Thinking…')
    await expect(canvas.getByTestId('agents-composer-stop')).toBeVisible()
  }}
/>

<!-- Stopped: what the agent said stays, and the chat takes the next message. -->
<Story
  name="Stopping an answer"
  tags={['play-only']}
  play={async ({ canvas, userEvent }) => {
    await startChat(canvas, userEvent)
    await say(canvas, userEvent, 'slow')
    await said(canvas, 'Thinking')
    await userEvent.click(canvas.getByTestId('agents-composer-stop'))
    await appears(canvas, 'agents-composer-send')
    await said(canvas, 'Thinking')
    await waitFor(() => expect(canvas.getByTestId('agents-status').textContent?.trim()).toBe(''))
    await say(canvas, userEvent, 'hello')
    await said(canvas, 'Hi there')
  }}
/>

<!-- The agent asks before it changes a file: the answer the person picks goes to it, and it goes on. -->
<Story
  name="A permission answered"
  play={async ({ canvas, userEvent }) => {
    await startChat(canvas, userEvent)
    await say(canvas, userEvent, 'ask')
    await appears(canvas, 'agents-question-2-option-0')
    await expect(canvas.getByTestId('agents-composer-stop')).toBeVisible()
    await userEvent.click(canvas.getByTestId('agents-question-2-option-0'))
    await said(canvas, 'Added.')
    await expect(canvas.getByTestId('agents-question-2-answer')).toHaveTextContent('Answered: Allow')
    await appears(canvas, 'agents-composer-send')
  }}
/>

<!-- The backend did not answer (the host, the connection): the reason, and no agents to pick. -->
<Story
  name="The backend cannot be reached"
  args={{ backend: () => createFailingBackend('The host is not answering') }}
  play={async ({ canvas }) => {
    await waitFor(() => expect(canvas.getByTestId('agents-failure')).toHaveTextContent('The host is not answering'))
    await expect(canvas.queryByTestId('agents-agent-scripted')).toBeNull()
  }}
/>
