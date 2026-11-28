<!-- @organism ChannelSidebar — the channels by name, each with a dot when it has something you have not read and how many times it mentions you; the archived ones folded away under Archived; and the button that starts a channel -->
<script lang="ts">
  type Channel = VosApp.Teams.Channel

  interface Props {
    /** The channels that are not archived, by name. */
    active: readonly Channel[]
    archived: readonly Channel[]
    /** The id of the open channel; none is marked when left out (a narrow window showing only the channels). */
    selected?: number
    /** The archived channels are shown. */
    showArchived: boolean
    onselect: (channel: Channel) => void
    onnew: () => void
    ontogglearchived: () => void
  }

  let { active, archived, selected, showArchived, onselect, onnew, ontogglearchived }: Props = $props()

  /** A row's name, as it reads: the channel, and what is new in it for you, in the order the row shows it. */
  function labelOf(channel: Channel): string {
    const parts = [channel.name]
    if (channel.mentions > 0) parts.push(channel.mentions === 1 ? '1 mention of you' : `${channel.mentions} mentions of you`)
    if (channel.unread > 0) parts.push(`${channel.unread} unread`)
    if (channel.archived) parts.push('archived')
    return parts.join(', ')
  }
</script>

{#snippet rows(channels: readonly Channel[])}
  {#each channels as channel (channel.id)}
    <ui-row
      heading="# {channel.name}"
      label={labelOf(channel)}
      selected={selected === channel.id}
      onpress={() => onselect(channel)}
      data-testid="teams-channel-{channel.name}"
    >
      {#if channel.unread > 0 || channel.mentions > 0}
        <span slot="trailing" class="marks"
          >{#if channel.mentions > 0}<span class="count" data-testid="teams-channel-{channel.name}-mentions">{channel.mentions}</span
            >{/if}{#if channel.unread > 0}<span class="dot" data-testid="teams-channel-{channel.name}-unread"></span>{/if}</span
        >
      {/if}
    </ui-row>
  {/each}
{/snippet}

<nav class="sidebar" aria-label="Channels">
  <header class="bar">
    <span class="grow"></span>
    <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <ui-button variant="plain" square hit label="New Channel" title="New Channel" onclick={onnew} data-testid="teams-new">
      <ui-icon slot="icon" name="square.and.pencil"></ui-icon>
    </ui-button>
  </header>
  <h1 class="ios-large-title">Teams</h1>
  <div class="scroll">
    <!-- an empty selectable list is not valid ARIA: the list is there once there is a channel -->
    {#if active.length > 0}
      <ui-list variant="sidebar" selection="single" label="Channels" data-testid="teams-channels">
        <ui-section header="Channels">
          {@render rows(active)}
        </ui-section>
      </ui-list>
    {:else}
      <p class="none" data-testid="teams-channels-empty">No Channels</p>
    {/if}
    {#if archived.length > 0}
      <div class="fold">
        <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
        <ui-button variant="plain" size="small" toggle pressed={showArchived} hit onclick={ontogglearchived} data-testid="teams-archived-toggle">
          <ui-icon slot="icon" name="chevron.right" class:turned={showArchived}></ui-icon>
          Archived ({archived.length})
        </ui-button>
      </div>
      {#if showArchived}
        <ui-list variant="sidebar" selection="single" label="Archived channels" data-testid="teams-archived">
          <ui-section>
            {@render rows(archived)}
          </ui-section>
        </ui-list>
      {/if}
    {/if}
  </div>
</nav>

<style>
  .sidebar {
    box-sizing: border-box;
    min-width: 0;
    height: 100%;
    display: flex;
    flex-direction: column;
    /* the top clears the window's grabber, which the shell draws over the frame */
    padding-top: 28px;
    background: var(--bg-secondary);
  }
  .bar {
    display: flex;
    align-items: center;
    min-height: 44px;
    padding: 0 8px;
  }
  .grow {
    flex: 1;
  }
  h1 {
    margin: 0;
    padding: 0 16px 8px;
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 0 8px 12px;
  }
  .none {
    margin: 24px 8px;
    text-align: center;
    font: var(--type-subheadline);
    color: var(--label-secondary);
  }
  .marks {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .count {
    min-width: 20px;
    padding: 0 6px;
    box-sizing: border-box;
    border-radius: var(--radius-pill);
    background: var(--ios-red);
    color: #fff;
    font: var(--type-caption1);
    font-weight: 600;
    line-height: 20px;
    text-align: center;
    font-variant-numeric: tabular-nums;
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--link);
  }
  .fold {
    padding: 8px 4px 0;
  }
  .turned {
    transform: rotate(90deg);
  }
</style>
