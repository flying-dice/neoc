<!-- @organism ChannelHeader — the open channel's bar: the way back to the channels in a narrow window, # and its name (and Archived under it), its people as a stack of avatars with how many and its agents as small rounded squares (which open the channel's details), and More, whose action sheet renames it, adds an agent, and archives it or brings it back -->
<script lang="ts">
  import AvatarStack from '../atoms/AvatarStack.svelte'
  import type { Who } from '@vos/kit/members'
  type Channel = VosApp.Teams.Channel

  interface Props {
    channel: Channel
    people: readonly Who[]
    agents: readonly Who[]
    /** Show the way back to the channels (a window too narrow for both, which is compact: More's action sheet rises from
     * the bottom, with Cancel, rather than pointing at it). */
    back?: boolean
    /** The title of the channels' column, which the way back names. */
    backLabel: string
    onback?: () => void
    ondetails: () => void
    onrename: () => void
    onaddagent: () => void
    onarchive: (archived: boolean) => void
  }

  let { channel, people, agents, back = false, backLabel, onback, ondetails, onrename, onaddagent, onarchive }: Props = $props()

  let asking = $state(false)

  const count = (n: number, one: string, many: string): string => `${n} ${n === 1 ? one : many}`
  /** The details button's name: what it shows, and what it opens. */
  const detailsLabel = $derived(
    [count(people.length, 'person', 'people'), agents.length > 0 ? count(agents.length, 'agent', 'agents') : ''].filter(Boolean).join(', ') +
      ': Channel Details'
  )

  function chosen(value: string): void {
    asking = false
    if (value === 'rename') onrename()
    else if (value === 'add-agent') onaddagent()
    else if (value === 'archive') onarchive(!channel.archived)
  }
</script>

<header class="bar">
  <div class="lead">
    {#if back}
      <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <ui-button variant="plain" bar hit label="Back to {backLabel}" onclick={onback} data-testid="teams-back">
        <ui-icon slot="icon" name="chevron.left"></ui-icon>
        {backLabel}
      </ui-button>
    {/if}
  </div>
  <div class="title">
    <h1 data-testid="teams-title"><span class="hash" aria-hidden="true">#</span>{channel.name}</h1>
    {#if channel.archived}<p class="archived" data-testid="teams-title-archived">Archived</p>{/if}
  </div>
  <div class="trail">
    <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <ui-button variant="plain" bar hit label={detailsLabel} onclick={ondetails} data-testid="teams-people">
      <AvatarStack {people} {agents} most={back ? 1 : 3} />
    </ui-button>
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <ui-button
      id="teams-more-button"
      variant="plain"
      square
      bar
      hit
      label="More"
      title="More"
      onclick={() => (asking = true)}
      data-testid="teams-more"
    >
      <ui-icon slot="icon" name="ellipsis"></ui-icon>
    </ui-button>
  </div>
</header>
<!-- what can be done with the channel, from More: a popover pointing at it, or from the bottom in a narrow window -->
<ui-action-sheet
  open={asking}
  compact={back}
  anchor="teams-more-button"
  options={[
    { value: 'rename', label: 'Rename…' },
    { value: 'add-agent', label: 'Add Agent…' },
    { value: 'archive', label: channel.archived ? 'Unarchive' : 'Archive' }
  ]}
  onchoose={(e: CustomEvent<{ value: string }>) => chosen(e.detail.value)}
  oncancel={() => (asking = false)}
  data-testid="teams-menu"
></ui-action-sheet>

<style>
  .bar {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, auto) minmax(0, 1fr);
    align-items: center;
    gap: 8px;
    min-height: 44px;
    /* the top clears the window's grabber, which the shell draws over the frame; a bar item draws 4px inside its box */
    padding: 28px 12px 4px;
    border-bottom: 1px solid var(--separator);
  }
  .lead {
    display: flex;
    min-width: 0;
  }
  .title {
    min-width: 0;
    text-align: center;
  }
  h1 {
    margin: 0;
    font: var(--type-headline);
    letter-spacing: var(--tracking-body);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .hash {
    color: var(--label-secondary);
  }
  .archived {
    margin: 0;
    font: var(--type-caption1);
    letter-spacing: var(--tracking-caption);
    color: var(--label-secondary);
  }
  .trail {
    justify-self: end;
    display: flex;
    align-items: center;
    gap: 4px;
  }
</style>
