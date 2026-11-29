<!-- @organism ChannelHeader — the open channel's bar: the way back to the channels in a narrow window, # and its name, its people as a stack of avatars with how many (which opens the channel's details), its agents as small rounded squares, and its menu -->
<script lang="ts">
  import AvatarStack from '../atoms/AvatarStack.svelte'
  import ChannelMenu from '../molecules/ChannelMenu.svelte'
  import type { Who } from '@vos/kit/members'
  type Channel = VosApp.Teams.Channel

  interface Props {
    channel: Channel
    people: readonly Who[]
    agents: readonly Who[]
    /** Show the way back to the channels (a window too narrow for both). */
    back?: boolean
    onback?: () => void
    ondetails: () => void
    onrename: () => void
    onaddagent: () => void
    onarchive: (archived: boolean) => void
  }

  let { channel, people, agents, back = false, onback, ondetails, onrename, onaddagent, onarchive }: Props = $props()
</script>

<header class="header">
  <div class="lead">
    {#if back}
      <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <ui-button variant="plain" size="small" hit label="Back to Teams" onclick={onback} data-testid="teams-back">
        <ui-icon slot="icon" name="chevron.left"></ui-icon>
        Teams
      </ui-button>
    {/if}
    <h1 data-testid="teams-title"><span class="hash" aria-hidden="true">#</span>{channel.name}</h1>
    {#if channel.archived}<span class="archived" data-testid="teams-title-archived">Archived</span>{/if}
  </div>
  <div class="trail">
    {#if agents.length > 0}
      <ul class="agents" aria-label="Agents in this channel" data-testid="teams-header-agents">
        {#each agents as agent (agent.id)}
          <li title={agent.name}><ui-avatar name={agent.name} avatar={agent.avatar} agent size={22}></ui-avatar></li>
        {/each}
      </ul>
    {/if}
    <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <!-- named by what it shows, the count of people, and what it opens -->
    <ui-button variant="plain" size="small" hit onclick={ondetails} data-testid="teams-people">
      <AvatarStack {people} /><span class="unseen">{people.length === 1 ? ' person' : ' people'}: channel details</span>
    </ui-button>
    <ChannelMenu archived={channel.archived} {onrename} {onaddagent} {onarchive} />
  </div>
</header>

<style>
  .header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    min-height: 44px;
    /* the top clears the window's grabber, which the shell draws over the frame */
    padding: 28px 8px 4px 12px;
    border-bottom: 1px solid var(--separator);
    background: var(--bg);
  }
  .lead {
    display: flex;
    align-items: center;
    gap: 4px;
    min-width: 0;
  }
  h1 {
    margin: 0 0 0 4px;
    min-width: 0;
    font: var(--type-headline);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .hash {
    margin-inline-end: 2px;
    color: var(--label-secondary);
  }
  .archived {
    flex: none;
    padding: 0 6px;
    border-radius: var(--radius-xs);
    background: var(--fill-tertiary);
    font: var(--type-caption1);
    color: var(--label-secondary);
  }
  .trail {
    display: flex;
    align-items: center;
    gap: 4px;
    flex: none;
  }
  .agents {
    display: flex;
    gap: 4px;
    margin: 0 4px 0 0;
    padding: 0;
    list-style: none;
  }
  .agents li {
    display: flex;
  }
  .unseen {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
</style>
