<script module lang="ts">
  import { defineMeta } from '@storybook/addon-svelte-csf'
  import { expect, fn } from 'storybook/test'
  import type { Who } from '@vos/kit/members'
  import ChannelDetails from './ChannelDetails.svelte'
  import { ADA, ALAN, CODER, GRACE, LINUS, SCRIBE, who } from '../lib/samples'

  interface Args {
    adding: 'people' | 'agents' | null
    addablePeople: Who[]
    addableAgents: Who[]
    failure: string | null
  }

  /** A channel's details, in front of it: its people, and its agents with Remove; who can be added. */
  const { Story } = defineMeta({
    title: 'Organisms/ChannelDetails',
    component: ChannelDetails,
    tags: ['autodocs'],
    args: { adding: null, addablePeople: [who(ALAN.id)], addableAgents: [who(SCRIBE.id)], failure: null },
    render: template
  })
</script>

{#snippet template(args: Args)}
  <!-- the channel's column it is in front of -->
  <div style="width:560px;height:660px;background:var(--bg);color:var(--label)">
    <ChannelDetails
      name="general"
      people={[who(ADA.id), who(GRACE.id), who(LINUS.id)]}
      agents={[who(CODER.id)]}
      addablePeople={args.addablePeople}
      addableAgents={args.addableAgents}
      adding={args.adding}
      failure={args.failure}
      onadding={fn()}
      onaddperson={fn()}
      onaddagent={fn()}
      onremoveagent={fn()}
      onback={fn()}
    />
  </div>
{/snippet}

<Story
  name="People and agents"
  play={async ({ canvas }) => {
    await expect(canvas.getByTestId(`teams-details-person-${LINUS.id}`)).toHaveProperty('subheading', 'No longer active')
    await expect(canvas.getByTestId(`teams-details-remove-${CODER.id}`)).toBeVisible()
    await expect(canvas.getByTestId('teams-details-back')).toHaveTextContent('#general')
  }}
/>

<!-- Add Agent: the Agents app's agents that are not in the channel. -->
<Story name="Adding an agent" args={{ adding: 'agents' }} />

<Story name="Adding people" args={{ adding: 'people' }} />

<!-- Every agent of the Agents app is in the channel already: the footer says so, and where to add another. -->
<Story
  name="Nobody left to add"
  args={{ adding: 'agents', addableAgents: [] }}
  play={async ({ canvas }) => {
    await expect(canvas.getByTestId('teams-details-agents')).toHaveProperty('footer', 'Every agent of the Agents app is in this channel. Add another one there first.')
  }}
/>

<!-- An agent could not be added: the backend was not reached. -->
<Story name="A call failed" args={{ failure: 'The Teams app is not running.' }} />
