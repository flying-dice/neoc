<script module lang="ts">
  import { defineMeta } from '@storybook/addon-svelte-csf'
  import { expect, fn } from 'storybook/test'
  import { readText } from '@vos/storybook/kit'
  import ChannelDetails from './ChannelDetails.svelte'
  import { ADA, ALAN, CODER, GRACE, LINUS, SCRIBE, who } from '../lib/samples'

  interface Args {
    adding: 'people' | 'agents' | null
  }

  /** A channel's details: its people, and its agents with Remove; who can be added. */
  const { Story } = defineMeta({
    title: 'Organisms/ChannelDetails',
    component: ChannelDetails,
    tags: ['autodocs'],
    args: { adding: null },
    render: template
  })
</script>

{#snippet template(args: Args)}
  <!-- the window the sheet is over -->
  <div style="width:560px;height:660px;background:var(--bg)">
  <ChannelDetails
    name="general"
    people={[who(ADA.id), who(GRACE.id), who(LINUS.id)]}
    agents={[who(CODER.id)]}
    addablePeople={[who(ALAN.id)]}
    addableAgents={[who(SCRIBE.id)]}
    adding={args.adding}
    onadding={fn()}
    onaddperson={fn()}
    onaddagent={fn()}
    onremoveagent={fn()}
    onclose={fn()}
  />
  </div>
{/snippet}

<Story
  name="People and agents"
  play={async ({ canvas }) => {
    await expect(readText(canvas.getByTestId('teams-details-people'))).toContain('Linus Torvalds (no longer active)')
    await expect(canvas.getByTestId(`teams-details-remove-${CODER.id}`)).toBeVisible()
  }}
/>

<!-- Add agent: the Agents app's agents that are not in the channel. -->
<Story name="Adding an agent" args={{ adding: 'agents' }} />

<Story name="Adding people" args={{ adding: 'people' }} />
