<!-- @organism ChannelSidebar — the channels by name, each with how many times it mentions you and a dot when it has something you have not read; the archived ones, shown on request under Archived; and New Channel in its bar -->
<script lang="ts">
  type Channel = VosApp.Teams.Channel

  interface Props {
    /** The column's title, which the channel's way back names in a narrow window. */
    title: string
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

  let { title, active, archived, selected, showArchived, onselect, onnew, ontogglearchived }: Props = $props()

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
    <!-- the mentions are the row's value (a count in a list is its value, not a badge); the dot says there is more to read -->
    <ui-row
      heading="# {channel.name}"
      value={channel.mentions > 0 ? String(channel.mentions) : undefined}
      label={labelOf(channel)}
      selected={selected === channel.id}
      onpress={() => onselect(channel)}
      data-testid="teams-channel-{channel.name}"
      >{#if channel.unread > 0}<span slot="trailing" class="dot" data-testid="teams-channel-{channel.name}-unread"></span>{/if}</ui-row
    >
  {/each}
{/snippet}

<nav class="sidebar" aria-label="Channels">
  <header class="bar">
    <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <ui-button variant="plain" square bar hit label="New Channel" title="New Channel" onclick={onnew} data-testid="teams-new">
      <ui-icon slot="icon" name="square.and.pencil"></ui-icon>
    </ui-button>
  </header>
  <h1 class="ios-large-title">{title}</h1>
  <div class="scroll">
    <!-- an empty selectable list is not valid ARIA: the list is there once there is a channel -->
    {#if active.length > 0}
      <ui-list variant="sidebar" selection="single" label="Channels" data-testid="teams-channels">
        <ui-section>
          {@render rows(active)}
        </ui-section>
      </ui-list>
    {:else}
      <ui-empty-state icon="message" heading="No Channels" message="Start one with New Channel." data-testid="teams-channels-empty"></ui-empty-state>
    {/if}
    {#if archived.length > 0}
      {#if showArchived}
        <ui-list variant="sidebar" selection="single" label="Archived channels" data-testid="teams-archived">
          <ui-section header="Archived">
            {@render rows(archived)}
          </ui-section>
        </ui-list>
      {/if}
      <div class="more">
        <!-- the button says what it does, and so the state it leaves (Show Archived, Hide Archived) -->
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
        <ui-button variant="plain" size="small" hit onclick={ontogglearchived} data-testid="teams-archived-toggle">
          {showArchived ? 'Hide Archived' : 'Show Archived'}
        </ui-button>
      </div>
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
    justify-content: flex-end;
    align-items: center;
    min-height: 44px;
    padding: 0 8px;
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
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--link);
  }
  /* a small button draws 4px inside its box: 8 + 16 + 4 lines its text up with the section header over the rows */
  .more {
    padding: 0 16px;
  }
</style>
