<!-- @organism ChannelDetails — the open channel's details, in front of it in its column: Back to the channel, then its people (and the people who can be added), and its agents, each with Remove (and the Agents app's agents who can be added) -->
<script lang="ts">
  import type { Who } from '@vos/kit/members'

  interface Props {
    name: string
    people: readonly Who[]
    agents: readonly Who[]
    /** Who can be added: active people not in the channel, and the Agents app's active agents not in it. */
    addablePeople: readonly Who[]
    addableAgents: readonly Who[]
    /** Which of the two is being added from, if one is. */
    adding: 'people' | 'agents' | null
    /** Why the last call failed. */
    failure?: string | null
    onadding: (adding: 'people' | 'agents' | null) => void
    onaddperson: (who: Who) => void
    onaddagent: (who: Who) => void
    onremoveagent: (who: Who) => void
    /** Back to the channel. */
    onback: () => void
  }

  let { name, people, agents, addablePeople, addableAgents, adding, failure = null, onadding, onaddperson, onaddagent, onremoveagent, onback }: Props = $props()

  /** What a member's row says under their name: that they can no longer take part, when so. */
  const standing = (who: Who): string | undefined => (who.state === 'deactivated' ? 'No longer active' : undefined)

  const agentsFooter = $derived(
    adding === 'agents' && addableAgents.length === 0
      ? 'Every agent of the Agents app is in this channel. Add another one there first.'
      : 'A message that mentions an agent of the channel has it answer there.'
  )
</script>

<section class="details" aria-labelledby="teams-details-title" data-testid="teams-details">
  <header class="bar">
    <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <ui-button variant="plain" bar hit label="Back to #{name}" onclick={onback} data-testid="teams-details-back">
      <ui-icon slot="icon" name="chevron.left"></ui-icon>
      #{name}
    </ui-button>
    <h1 id="teams-details-title">Details</h1>
    <span></span>
  </header>
  <div class="rows">
    <!-- why the last call failed: pressing the row again tries again -->
    {#if failure}<ui-banner tone="error" data-testid="teams-failure">{failure}</ui-banner>{/if}
    <!-- no space between what goes in a row's slots: a space would be its content, in place of its heading -->
    <ui-list variant="inset" label="People and agents of #{name}">
      <ui-section
        header="People"
        footer={adding === 'people' && addablePeople.length === 0 ? 'Everyone on this vos is in this channel.' : undefined}
        data-testid="teams-details-people"
      >
        {#each people as person (person.id)}
          <ui-row heading={person.name} subheading={standing(person)} data-testid="teams-details-person-{person.id}"
            ><ui-avatar slot="leading" name={person.name} avatar={person.avatar} agent={person.agent} size={29} aria-hidden="true"></ui-avatar></ui-row
          >
        {/each}
        {#if adding === 'people'}
          {#each addablePeople as person (person.id)}
            <ui-row tappable heading={person.name} label="Add {person.name}" onpress={() => onaddperson(person)} data-testid="teams-details-add-person-{person.id}"
              ><ui-avatar slot="leading" name={person.name} avatar={person.avatar} agent={person.agent} size={29} aria-hidden="true"></ui-avatar><ui-icon slot="trailing" name="plus" class="plus"></ui-icon></ui-row
            >
          {/each}
        {:else}
          <ui-row heading="Add People…" action tappable onpress={() => onadding('people')} data-testid="teams-details-add-people"></ui-row>
        {/if}
      </ui-section>
      <ui-section header="Agents" footer={agentsFooter} data-testid="teams-details-agents">
        {#each agents as agent (agent.id)}
          <ui-row heading={agent.name} subheading={standing(agent)} data-testid="teams-details-agent-{agent.id}"
            ><ui-avatar slot="leading" name={agent.name} avatar={agent.avatar} agent={agent.agent} size={29} aria-hidden="true"></ui-avatar><!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
            <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
            <ui-button
              slot="trailing"
              variant="plain"
              size="small"
              destructive
              hit
              label="Remove {agent.name}"
              onclick={() => onremoveagent(agent)}
              data-testid="teams-details-remove-{agent.id}">Remove</ui-button
            ></ui-row
          >
        {/each}
        {#if adding === 'agents'}
          {#each addableAgents as agent (agent.id)}
            <ui-row tappable heading={agent.name} label="Add {agent.name}" onpress={() => onaddagent(agent)} data-testid="teams-details-add-agent-{agent.id}"
              ><ui-avatar slot="leading" name={agent.name} avatar={agent.avatar} agent={agent.agent} size={29} aria-hidden="true"></ui-avatar><ui-icon slot="trailing" name="plus" class="plus"></ui-icon></ui-row
            >
          {/each}
        {:else}
          <ui-row heading="Add Agent…" action tappable onpress={() => onadding('agents')} data-testid="teams-details-add-agent"></ui-row>
        {/if}
      </ui-section>
    </ui-list>
  </div>
</section>

<style>
  .details {
    box-sizing: border-box;
    height: 100%;
    /* the top clears the window's grabber, which the shell draws over the frame */
    padding-top: 28px;
    display: flex;
    flex-direction: column;
  }
  .bar {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
    align-items: center;
    gap: 8px;
    /* a bar item draws 4px inside its box: 12 + 4 keeps its text 16 from the edge */
    padding: 0 12px 8px;
    border-bottom: 1px solid var(--separator);
  }
  .bar > ui-button {
    justify-self: start;
    max-width: 100%;
  }
  h1 {
    margin: 0;
    min-width: 0;
    font: var(--type-headline);
    letter-spacing: var(--tracking-body);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .rows {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    --list-inset: 16px;
    padding: 16px 0;
  }
  .plus {
    color: var(--link);
  }
  .rows > ui-banner {
    margin: 0 16px 16px;
  }
</style>
