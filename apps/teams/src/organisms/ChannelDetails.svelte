<!-- @organism ChannelDetails — the open channel's details, as a sheet: its people (and the people who can be added), and its agents, each with Remove (and the Agents app's agents who can be added) -->
<script lang="ts">
  import Sheet from '../atoms/Sheet.svelte'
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
    onadding: (adding: 'people' | 'agents' | null) => void
    onaddperson: (who: Who) => void
    onaddagent: (who: Who) => void
    onremoveagent: (who: Who) => void
    onclose: () => void
  }

  let { name, people, agents, addablePeople, addableAgents, adding, onadding, onaddperson, onaddagent, onremoveagent, onclose }: Props = $props()
</script>

<Sheet labelledby="teams-details-title" testid="teams-details" {onclose}>
  <header class="nav">
    <span></span>
    <h2 id="teams-details-title"># {name}</h2>
    <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <ui-button variant="plain" hit onclick={onclose} data-testid="teams-details-done">Done</ui-button>
  </header>
  <ui-list variant="insetGrouped" label="People and agents of #{name}">
    <ui-section header="People" data-testid="teams-details-people">
      {#each people as person (person.id)}
        <ui-row data-testid="teams-details-person-{person.id}"><ui-member name={person.name} avatar={person.avatar} agent={person.agent} state={person.state} size={24}></ui-member></ui-row>
      {/each}
      {#if adding === 'people'}
        {#each addablePeople as person (person.id)}
          <ui-row tappable label="Add {person.name}" onpress={() => onaddperson(person)} data-testid="teams-details-add-person-{person.id}">
            <ui-member name={person.name} avatar={person.avatar} agent={person.agent} state={person.state} size={24}></ui-member>
            <ui-icon slot="trailing" name="plus" class="plus"></ui-icon>
          </ui-row>
        {:else}
          <ui-row heading="Everyone is in this channel"></ui-row>
        {/each}
      {:else}
        <ui-row heading="Add People" action tappable onpress={() => onadding('people')} data-testid="teams-details-add-people"></ui-row>
      {/if}
    </ui-section>
    <ui-section header="Agents" footer="A message that mentions an agent of the channel has it answer there." data-testid="teams-details-agents">
      {#each agents as agent (agent.id)}
        <ui-row data-testid="teams-details-agent-{agent.id}">
          <ui-member name={agent.name} avatar={agent.avatar} agent={agent.agent} state={agent.state} size={24}></ui-member>
          <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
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
          >
        </ui-row>
      {/each}
      {#if adding === 'agents'}
        {#each addableAgents as agent (agent.id)}
          <ui-row tappable label="Add {agent.name}" onpress={() => onaddagent(agent)} data-testid="teams-details-add-agent-{agent.id}">
            <ui-member name={agent.name} avatar={agent.avatar} agent={agent.agent} state={agent.state} size={24}></ui-member>
            <ui-icon slot="trailing" name="plus" class="plus"></ui-icon>
          </ui-row>
        {:else}
          <ui-row heading="No other agents: add one in the Agents app"></ui-row>
        {/each}
      {:else}
        <ui-row heading="Add Agent" action tappable onpress={() => onadding('agents')} data-testid="teams-details-add-agent"></ui-row>
      {/if}
    </ui-section>
  </ui-list>
</Sheet>

<style>
  .nav {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
    align-items: center;
    min-height: 52px;
    padding: 0 8px;
  }
  .nav > :last-child {
    justify-self: end;
  }
  h2 {
    margin: 0;
    font: var(--type-headline);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .plus {
    color: var(--link);
  }
  ui-list {
    display: block;
    padding-bottom: 12px;
  }
</style>
