<script module lang="ts">
  import { defineMeta } from '@storybook/addon-svelte-csf'
  import { expect } from 'storybook/test'
  import MessageRow from './MessageRow.svelte'
  import { ADA, CODER, GENERAL_MESSAGES, GRACE, message, who } from '../lib/samples'
  type Message = VosApp.Teams.Message

  interface Args {
    message: Message
    first: boolean
  }

  function nameOf(id: string): string {
    return who(id).name
  }
  function onlink(): void {}

  /** One message of a channel, under its header or under the one before. */
  const { Story } = defineMeta({
    title: 'Molecules/MessageRow',
    component: MessageRow,
    tags: ['autodocs'],
    args: { message: GENERAL_MESSAGES[0]!, first: true },
    render: template
  })
</script>

{#snippet template(args: Args)}
  <div style="width:560px;padding:8px 0;background:var(--bg);color:var(--label)">
    <MessageRow message={args.message} author={who(args.message.author)} first={args.first} time="09:41" {nameOf} me={ADA.id} {onlink} />
  </div>
{/snippet}

<Story name="A person’s message" />

<!-- A mention of you stands out more than anyone else's. -->
<Story
  name="Mentions, one of you"
  args={{ message: message(9, GRACE.id, '<@a1a1a1a1a1a1a1a1> and <@agents:coder>, the footer\nplease', { mentions: [ADA.id, CODER.id] }) }}
  play={async ({ canvas }) => {
    await expect(canvas.getByTestId('teams-message-9-text')).toHaveTextContent('@Ada Lovelace and @Coder, the footer')
  }}
/>

<!-- An agent's answer is Markdown, marked Agent; its HTML is text, never markup. -->
<Story
  name="An agent’s answer"
  args={{ message: GENERAL_MESSAGES[5]! }}
  play={async ({ canvas, canvasElement }) => {
    await expect(canvas.getByTestId('teams-message-6-agent')).toHaveTextContent('Agent')
    // the HTML it wrote is its text: shown, never run
    await expect(canvas.getByTestId('teams-message-6-text')).toHaveTextContent('alert(1)')
    await expect(canvasElement.querySelector('[data-testid="teams-message-6-text"] script')).toBeNull()
  }}
/>

<!-- An answer still coming, and one that was stopped. -->
<Story name="Still being written" args={{ message: message(10, CODER.id, 'Looking at the', { state: 'writing' }) }} />
<Story name="Stopped" args={{ message: message(11, CODER.id, '1 2 3', { state: 'stopped' }) }} />

<!-- Under the header of the one before: a screen reader is still told who said it. -->
<Story name="In a group" args={{ message: GENERAL_MESSAGES[3]!, first: false }} />
