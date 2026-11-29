<!-- @page TeamsPage — the whole app: the channels beside the open one (its bar, its messages, the agents answering in it and the composer), or one of the two in a narrow window; in front of the channel in its column, the sheet that starts or renames one, or its details; the focus goes into each as it opens, and back to what opened it as it closes; driven by one window's Teams state -->
<script lang="ts">
  import { tick } from 'svelte'
  import ActivityLine from '../molecules/ActivityLine.svelte'
  import ChannelDetails from '../organisms/ChannelDetails.svelte'
  import ChannelHeader from '../organisms/ChannelHeader.svelte'
  import ChannelSheet from '../organisms/ChannelSheet.svelte'
  import ChannelSidebar from '../organisms/ChannelSidebar.svelte'
  import MessageComposer from '../organisms/MessageComposer.svelte'
  import MessageList from '../organisms/MessageList.svelte'
  import { focusOn } from '../lib/focus'
  import type { Sheet, Teams } from '../lib/teams.svelte'

  interface Props {
    /** This window's state; the composition root builds it with the real backend and host, a story with a fake. */
    teams: Teams
    /** Open a web address an agent gave outside the app (the host's `open_link`). */
    onlink: (url: string) => void
  }

  let { teams, onlink }: Props = $props()

  /** The channels' column's title: the channel's way back names it. */
  const CHANNELS = 'Channels'

  // in a window too narrow for both, the split view shows one column: the kit says when, the same for every app
  let narrow = $state(false)
  const channel = $derived(teams.channel)

  $effect(() => {
    void teams.load()
    return teams.listen()
  })

  let main = $state<HTMLElement>()
  const find = (testid: string): HTMLElement | null | undefined => main?.querySelector<HTMLElement>(`[data-testid="${testid}"]`)
  /**
   * Put the focus on the control with this test id, or on New Channel when it is gone, once the page has been drawn (and
   * after the kit's split view has moved it to the column that came to the front).
   */
  const restore = (testid: string): void => {
    void tick().then(() => setTimeout(() => void focusOn(find(testid) ?? find('teams-new')), 0))
  }

  // the control that opened the view in front of the channel: the focus goes back there when it closes
  let opener = 'teams-new'
  function show(sheet: Sheet, from: string, adding: 'people' | 'agents' | null = null): void {
    opener = from
    teams.show(sheet, adding)
  }

  // A view that opens takes the focus (the sheet's field, which it puts there itself; the details' Back); when it closes
  // the focus goes back to what opened it, or to the composer of the channel just started.
  let was: Sheet | null = null
  let before: number | undefined
  $effect(() => {
    const now = teams.sheet
    const from = was
    was = now
    if (now !== null && from === null) before = channel?.id
    if (now === 'details' && from !== 'details') restore('teams-details-back')
    else if (now === null && from !== null) {
      const started = from === 'new' && channel !== undefined && channel.id !== before
      restore(started ? 'teams-composer-input' : opener)
    }
  })
</script>

{#snippet failed()}
  <!-- why the last call failed (the backend's own sentence, or the host's), with the way to read everything again -->
  {#if teams.failure}
    <ui-banner tone="error" data-testid="teams-failure">
      {teams.failure}
      <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <ui-button slot="action" variant="plain" size="small" hit onclick={() => void teams.load()} data-testid="teams-retry">Retry</ui-button>
    </ui-banner>
  {/if}
{/snippet}

<main class="teams" bind:this={main} data-testid="teams-app">
  <!-- one column in a narrow window: the open channel, or the view in front of it, is in front of the list -->
  <ui-split-view column={teams.browsing && teams.sheet === null ? 'sidebar' : 'detail'} oncollapsedchange={(e) => (narrow = e.detail.collapsed)}>
    <div slot="sidebar">
      <ChannelSidebar
        title={CHANNELS}
        active={teams.active}
        archived={teams.archived}
        selected={narrow ? undefined : channel?.id}
        showArchived={teams.showArchived}
        onselect={(picked) => void teams.select(picked)}
        onnew={() => show('new', 'teams-new')}
        ontogglearchived={() => (teams.showArchived = !teams.showArchived)}
      />
    </div>
    <div class="detail">
      {#if teams.sheet === 'new' || teams.sheet === 'rename'}
        <ChannelSheet
          mode={teams.sheet}
          name={teams.name}
          problem={teams.nameProblem}
          refused={teams.refused}
          ready={teams.ready}
          busy={teams.busy}
          changed={teams.changed}
          compact={narrow}
          failure={teams.failure}
          onname={(name) => teams.typeName(name)}
          onsave={() => void (teams.sheet === 'new' ? teams.create() : teams.rename())}
          oncancel={() => teams.dismiss()}
        />
      {:else if teams.sheet === 'details' && channel}
        <ChannelDetails
          name={channel.name}
          people={teams.people}
          agents={teams.agents}
          addablePeople={teams.addablePeople}
          addableAgents={teams.addableAgents}
          adding={teams.adding}
          failure={teams.failure}
          onadding={(adding) => (teams.adding = adding)}
          onaddperson={(who) => void teams.addPeople([who.id])}
          onaddagent={(who) => void teams.addAgent(who.id)}
          onremoveagent={(who) => void teams.removeAgent(who.id)}
          onback={() => teams.dismiss()}
        />
      {:else if channel}
        <section class="channel" aria-label="#{channel.name}" data-testid="teams-channel">
          <ChannelHeader
            {channel}
            people={teams.people}
            agents={teams.agents}
            back={narrow}
            backLabel={CHANNELS}
            onback={() => teams.back()}
            ondetails={() => show('details', 'teams-people')}
            onrename={() => show('rename', 'teams-more')}
            onaddagent={() => show('details', 'teams-more', 'agents')}
            onarchive={(archived) => void teams.archive(archived)}
          />
          {@render failed()}
          <div class="messages">
            <MessageList
              name={channel.name}
              rows={teams.rows}
              more={teams.more}
              who={(id) => teams.who(id)}
              me={teams.me}
              archived={channel.archived}
              onretry={(failure) => void teams.retry(failure)}
              {onlink}
            />
          </div>
          {#if teams.runs.length > 0}
            <div class="activity" data-testid="teams-activity">
              {#each teams.runs as run (run.id)}
                <ActivityLine {run} agent={teams.who(run.agent)} stoppable={teams.canStop(run)} onstop={() => void teams.stop(run)} />
              {/each}
            </div>
          {/if}
          <MessageComposer
            name={channel.name}
            draft={teams.draft}
            mentionable={teams.mentionable}
            archived={channel.archived}
            {narrow}
            ondraft={(text) => (teams.draft = text)}
            onpick={(who) => (teams.picked = [...teams.picked, who])}
            onsend={() => void teams.send()}
            onunarchive={() => void teams.archive(false)}
          />
        </section>
      {:else}
        <div class="nothing">
          {@render failed()}
          {#if teams.loaded && teams.active.length === 0 && teams.archived.length === 0}
            <ui-empty-state
              icon="message"
              heading="Start a Channel for Your Team"
              message="A channel is where people and agents talk. Mention an agent, and it answers there."
              data-testid="teams-empty"
            >
              <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
              <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
              <ui-button slot="action" variant="filled" hit onclick={() => show('new', 'teams-new-first')} data-testid="teams-new-first">New Channel</ui-button>
            </ui-empty-state>
          {:else}
            <ui-empty-state icon="message" heading="No Channel Open" message="Pick a channel in the sidebar." data-testid="teams-no-channel"></ui-empty-state>
          {/if}
        </div>
      {/if}
    </div>
  </ui-split-view>
</main>

<style>
  .teams {
    height: 100%;
    background: var(--bg);
    color: var(--label);
    font: var(--type-body);
    letter-spacing: var(--tracking-body);
  }
  .detail {
    height: 100%;
  }
  .channel {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-width: 0;
  }
  .channel > ui-banner {
    margin: 8px 16px 0;
  }
  .messages {
    flex: 1;
    min-height: 0;
  }
  .activity {
    display: flex;
    flex-direction: column;
    padding-top: 4px;
  }
  .nothing {
    box-sizing: border-box;
    height: 100%;
    /* the top clears the window's grabber, which the shell draws over the frame */
    padding: 28px 12px 12px;
  }
</style>
