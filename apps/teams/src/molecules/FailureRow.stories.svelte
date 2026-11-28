<script module lang="ts">
  import { defineMeta } from '@storybook/addon-svelte-csf'
  import { expect, fn } from 'storybook/test'
  import FailureRow from './FailureRow.svelte'
  import { CODER, who } from '../lib/samples'

  /** Where an agent could not answer: who, why, and Try again. */
  const { Story } = defineMeta({
    title: 'Molecules/FailureRow',
    component: FailureRow,
    tags: ['autodocs'],
    args: { id: 8, agent: who(CODER.id), reason: 'The agent could not be reached: connection refused.', onretry: fn() },
    render: template
  })
</script>

{#snippet template(args: { id: number; agent: ReturnType<typeof who>; reason: string; disabled?: boolean; onretry: () => void })}
  <div style="width:560px;padding:8px 0;background:var(--bg);color:var(--label)">
    <FailureRow {...args} />
  </div>
{/snippet}

<Story
  name="Couldn’t answer"
  play={async ({ canvas, args, userEvent }) => {
    await expect(canvas.getByTestId('teams-failure-8-text')).toHaveTextContent('Coder couldn’t answer: The agent could not be reached')
    await userEvent.click(canvas.getByTestId('teams-failure-8-retry'))
    await expect(args.onretry).toHaveBeenCalled()
  }}
/>

<!-- In an archived channel nothing is tried again. -->
<Story name="In an archived channel" args={{ disabled: true }} />
