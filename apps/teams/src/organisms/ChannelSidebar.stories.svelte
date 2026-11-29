<script module lang="ts">
  import { defineMeta } from '@storybook/addon-svelte-csf'
  import { expect, fn } from 'storybook/test'
  import ChannelSidebar from './ChannelSidebar.svelte'
  import { DESIGN, GENERAL, LAUNCH } from '../lib/samples'
  type Channel = VosApp.Teams.Channel

  const shown = (c: Omit<Channel, 'unread' | 'mentions'>, unread = 0, mentions = 0): Channel => ({ ...c, unread, mentions })

  interface Args {
    active: Channel[]
    archived: Channel[]
    selected?: number
    showArchived: boolean
  }

  /** The channels, with what is new in each for you, and the archived ones shown on request. */
  const { Story } = defineMeta({
    title: 'Organisms/ChannelSidebar',
    component: ChannelSidebar,
    tags: ['autodocs'],
    args: { active: [shown(DESIGN, 2, 1), shown(GENERAL)], archived: [shown(LAUNCH)], selected: GENERAL.id, showArchived: false },
    render: template
  })
</script>

{#snippet template(args: Args)}
  <div style="width:280px;height:480px;color:var(--label)">
    <ChannelSidebar title="Channels" {...args} onselect={fn()} onnew={fn()} ontogglearchived={fn()} />
  </div>
{/snippet}

<Story
  name="Channels"
  play={async ({ canvas }) => {
    // how many times it mentions you is the row's value
    await expect(canvas.getByTestId('teams-channel-design')).toHaveProperty('value', '1')
    await expect((canvas.getByTestId('teams-channel-general') as HTMLElement & { value?: string }).value).toBeFalsy()
    await expect(canvas.getByTestId('teams-channel-design-unread')).toBeVisible()
    await expect(canvas.queryByTestId('teams-channel-general-unread')).toBeNull()
  }}
/>

<Story
  name="The archived ones shown"
  args={{ showArchived: true }}
  play={async ({ canvas }) => {
    await expect(canvas.getByTestId('teams-archived-toggle')).toHaveTextContent('Hide Archived')
  }}
/>

<!-- A host with no channel yet. -->
<Story name="None yet" args={{ active: [], archived: [] }} />
