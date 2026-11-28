<script module lang="ts">
  import { defineMeta } from '@storybook/addon-svelte-csf'
  import { expect, fn } from 'storybook/test'
  import ActivityLine from './ActivityLine.svelte'
  import { ADA, CODER, who } from '../lib/samples'
  type Run = VosApp.Teams.Run

  const run = (given: Partial<Run>): Run => ({ id: 1, channel: 1, agent: CODER.id, started_by: ADA.id, message: 5, activity: 'thinking', ...given })

  /** One agent answering, over the composer: what it is doing, and Stop for who started it. */
  const { Story } = defineMeta({
    title: 'Molecules/ActivityLine',
    component: ActivityLine,
    tags: ['autodocs'],
    args: { run: run({}), agent: who(CODER.id), stoppable: true, onstop: fn() },
    render: template
  })
</script>

{#snippet template(args: { run: Run; agent: ReturnType<typeof who>; stoppable: boolean; onstop: () => void })}
  <div style="width:480px;padding:8px 0;background:var(--bg);color:var(--label)">
    <ActivityLine {...args} />
  </div>
{/snippet}

<Story
  name="Thinking"
  play={async ({ canvas }) => {
    await expect(canvas.getByTestId('teams-activity-1-status')).toHaveTextContent('Coder is thinking…')
  }}
/>

<Story
  name="Using a tool"
  args={{ run: run({ activity: 'tool', detail: 'Read footer.html' }) }}
  play={async ({ canvas }) => {
    await expect(canvas.getByTestId('teams-activity-1-status')).toHaveTextContent('Coder is using Read footer.html…')
  }}
/>

<Story name="Waiting for permission" args={{ run: run({ activity: 'waiting', detail: 'Delete old.md' }) }} />

<!-- Someone else started it: only they may stop it. -->
<Story
  name="Started by someone else"
  args={{ run: run({ activity: 'writing' }), stoppable: false }}
  play={async ({ canvas }) => {
    await expect(canvas.queryByTestId('teams-activity-1-stop')).toBeNull()
  }}
/>
