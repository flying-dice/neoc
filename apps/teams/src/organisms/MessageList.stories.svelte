<script module lang="ts">
  import { defineMeta } from '@storybook/addon-svelte-csf'
  import { expect, fn } from 'storybook/test'
  import MessageList from './MessageList.svelte'
  import { rows } from '../lib/timeline'
  import { ADA, GENERAL_MESSAGES, NOW, who } from '../lib/samples'
  type Message = VosApp.Teams.Message

  interface Args {
    messages: readonly Message[]
    archived: boolean
  }

  /** A channel's messages: a line for each day, groups under one header, Markdown answers and an error row. */
  const { Story } = defineMeta({
    title: 'Organisms/MessageList',
    component: MessageList,
    tags: ['autodocs'],
    args: { messages: GENERAL_MESSAGES, archived: false },
    render: template
  })
</script>

{#snippet template(args: Args)}
  <div style="width:640px;height:520px;background:var(--bg);color:var(--label)">
    <MessageList name="general" rows={rows(args.messages, NOW)} more={false} {who} me={ADA.id} archived={args.archived} onretry={fn()} onlink={fn()} />
  </div>
{/snippet}

<Story
  name="A morning in #general"
  play={async ({ canvas }) => {
    await expect(canvas.getByTestId('teams-failure-8-text')).toHaveTextContent('Coder couldn’t answer')
    await expect(canvas.getByTestId('teams-message-6-agent')).toBeVisible()
    // Grace's second message is under her first one's header
    await expect(canvas.queryByTestId('teams-message-4-author')).toBeNull()
  }}
/>

<!-- A channel nobody has said anything in yet. -->
<Story
  name="The start of a channel"
  args={{ messages: [] }}
  play={async ({ canvas }) => {
    await expect(canvas.getByTestId('teams-start')).toHaveTextContent('This is the start of #general.')
  }}
/>

<Story name="Archived" args={{ archived: true }} />
