<!-- @page TeamsPage — the whole app: the channels beside the open one (its header, its messages, the agents answering in it and the composer), or one of the two in a narrow window; the sheets that start, rename and show a channel; driven by one window's Teams state -->
<script lang="ts">
  import ActivityLine from '../molecules/ActivityLine.svelte'
  import ChannelDetails from '../organisms/ChannelDetails.svelte'
  import ChannelHeader from '../organisms/ChannelHeader.svelte'
  import ChannelSheet from '../organisms/ChannelSheet.svelte'
  import ChannelSidebar from '../organisms/ChannelSidebar.svelte'
  import MessageComposer from '../organisms/MessageComposer.svelte'
  import MessageList from '../organisms/MessageList.svelte'
  import type { Teams } from '../lib/teams.svelte'

  interface Props {
    /** This window's state; the composition root builds it with the real backend and host, a story with a fake. */
    teams: Teams
    /** Open a web address an agent gave outside the app (the host's `open_link`). */
    onlink: (url: string) => void
  }

  let { teams, onlink }: Props = $props()

  // in a window too narrow for both, the split view shows one column: the kit says when, the same for every app
  let narrow = $state(false)
  const channel = $derived(teams.channel)

  $effect(() => {
    void teams.load()
    return teams.listen()
  })
</script>

<main class="teams" data-testid="teams-app">
  <ui-split-view column={teams.browsing ? 'sidebar' : 'detail'} oncollapsedchange={(e) => (narrow = e.detail.collapsed)}>
    <div slot="sidebar">
      <ChannelSidebar
        active={teams.active}
        archived={teams.archived}
        selected={narrow ? undefined : channel?.id}
        showArchived={teams.showArchived}
        onselect={(picked) => void teams.select(picked)}
        onnew={() => teams.show('new')}
        ontogglearchived={() => (teams.showArchived = !teams.showArchived)}
      />
    </div>
    <div>
      {#if channel}
        <section class="channel" aria-label="#{channel.name}" data-testid="teams-channel">
          <ChannelHeader
            {channel}
            people={teams.people}
            agents={teams.agents}
            back={narrow}
            onback={() => teams.back()}
            ondetails={() => teams.show('details')}
            onrename={() => teams.show('rename')}
            onaddagent={() => teams.show('details', 'agents')}
            onarchive={(archived) => void teams.archive(archived)}
          />
          {#if teams.failure}
            <ui-banner tone="error" data-testid="teams-failure">{teams.failure}</ui-banner>
          {/if}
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
          {#if teams.failure}
            <ui-banner tone="error" data-testid="teams-failure">{teams.failure}</ui-banner>
          {/if}
          {#if teams.loaded && teams.active.length === 0 && teams.archived.length === 0}
            <ui-empty-state
              icon="message"
              heading="Start a channel for your team"
              message="A channel is where people and agents talk. Mention an agent, and it answers there."
              data-testid="teams-empty"
            >
              <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
              <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
              <ui-button slot="action" variant="filled" hit onclick={() => teams.show('new')} data-testid="teams-new-first">New Channel</ui-button>
            </ui-empty-state>
          {:else}
            <ui-empty-state icon="message" heading="No channel open" message="Pick a channel in the sidebar." data-testid="teams-no-channel"></ui-empty-state>
          {/if}
        </div>
      {/if}
    </div>
  </ui-split-view>
  {#if teams.sheet === 'new' || teams.sheet === 'rename'}
    <ChannelSheet
      mode={teams.sheet}
      name={teams.name}
      problem={teams.nameProblem}
      refused={teams.refused}
      ready={teams.ready}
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
      onadding={(adding) => (teams.adding = adding)}
      onaddperson={(who) => void teams.addPeople([who.id])}
      onaddagent={(who) => void teams.addAgent(who.id)}
      onremoveagent={(who) => void teams.removeAgent(who.id)}
      onclose={() => teams.dismiss()}
    />
  {/if}
</main>

<style>
  .teams {
    height: 100%;
    background: var(--bg);
    color: var(--label);
    font: var(--type-body);
  }
  .channel {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-width: 0;
  }
  .messages {
    flex: 1;
    min-height: 0;
  }
  .activity {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding-top: 4px;
  }
  .nothing {
    box-sizing: border-box;
    height: 100%;
    /* the top clears the window's grabber, which the shell draws over the frame */
    padding: 28px 12px 12px;
  }
</style>
