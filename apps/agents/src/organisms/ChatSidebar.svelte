<!-- @organism ChatSidebar — who can be chatted with (each with its address, Container, or its command under its name), and the chats so far; a tap on an agent starts a chat, on a chat opens it -->
<script lang="ts">
  import Avatar from '../atoms/Avatar.svelte'
  import { subheadingOf } from '../lib/kinds'
  type Agent = VosApp.Agents.Agent
  type Chat = VosApp.Agents.Chat

  interface Props {
    agents: readonly Agent[]
    /** The chats, the most recently used first. */
    chats: readonly Chat[]
    /** The id of the chat that is open. */
    selected?: string
    /** The id of the agent whose form or new chat is in front: its row is marked, so the path stays highlighted. */
    front?: string
    /** The type picker or the form of a new agent is in front: Add Agent is marked. */
    adding?: boolean
    onstart: (agent: Agent) => void
    /** Open the form to change the agent given. */
    onedit: (agent: Agent) => void
    /** Add an agent: its type is chosen first. */
    onadd: () => void
    onopen: (chat: Chat) => void
  }

  let { agents, chats, selected, front, adding = false, onstart, onedit, onadd, onopen }: Props = $props()

  // each agent's picture, by its id: a chat shows its agent's
  const pictures = $derived(new Map(agents.map((a) => [a.id, a.avatar])))

  let nav = $state<HTMLElement>()
  /** Put the focus on the control with this test id (the row or button that opened a view), or on Add Agent when it is gone. */
  export function focusOn(testid: string): void {
    const find = (id: string): HTMLElement | null | undefined => nav?.querySelector<HTMLElement>(`[data-testid="${id}"]`)
    const target = find(testid) ?? find('agents-add')
    if (target && 'focusRow' in target) (target as HTMLElement & { focusRow(): void }).focusRow()
    else target?.shadowRoot?.querySelector('button')?.focus()
  }
</script>

<nav class="sidebar" aria-label="Agents and chats" bind:this={nav}>
  <h1 class="ios-large-title">Agents</h1>
  <!-- one list, so the marked row is in one place and the arrow keys walk all of it: the agent whose form or new chat is in front, or the open chat -->
  <ui-list variant="sidebar" selection="single" label="Agents and chats" data-testid="agents-roster">
    <ui-section>
      {#each agents as agent (agent.id)}
        <ui-row
          heading={agent.name}
          subheading={subheadingOf(agent)}
          selected={front === agent.id}
          onpress={() => onstart(agent)}
          data-testid="agents-agent-{agent.id}"
        >
          <!-- no space between what goes in the row's slots: a space would be its content, in place of its heading -->
          <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
          <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
          <ui-button
            slot="trailing"
            variant="plain"
            size="small"
            square
            hit
            label="Change {agent.name}"
            onclick={() => onedit(agent)}
            data-testid="agents-edit-{agent.id}"
          >
            <ui-icon slot="icon" name="ellipsis"></ui-icon>
          </ui-button><span slot="leading" class="avatar" data-testid="agents-avatar-agent-{agent.id}"
            ><Avatar id={agent.id} name={agent.name} picture={agent.avatar} size={32} /></span
          >
        </ui-row>
      {/each}
      <ui-row heading="Add Agent…" action selected={adding} onpress={onadd} data-testid="agents-add"></ui-row>
    </ui-section>
    {#if chats.length > 0}
      <ui-section header="Chats" data-testid="agents-chats">
        {#each chats as chat (chat.id)}
          <ui-row
            heading={chat.title}
            subheading={chat.agent}
            selected={selected === chat.id}
            onpress={() => onopen(chat)}
            data-testid="agents-chat-{chat.id}"
          >
            <span slot="leading" class="avatar" data-testid="agents-avatar-chat-{chat.id}">
              <Avatar id={chat.agent_id} name={chat.agent} picture={pictures.get(chat.agent_id) ?? ''} size={32} />
            </span>
          </ui-row>
        {/each}
      </ui-section>
    {/if}
  </ui-list>
  {#if chats.length === 0}
    <ui-empty-state icon="sparkles" heading="No Chats" message={agents.length === 0 ? 'Add an agent above to start one.' : 'Pick an agent above.'} data-testid="agents-no-chats"
    ></ui-empty-state>
  {/if}
</nav>

<style>
  .sidebar {
    box-sizing: border-box;
    min-width: 0;
    height: 100%;
    overflow-y: auto;
    /* the top clears the window's grabber, which the shell draws over the frame */
    padding: 28px 8px 12px;
    background: var(--bg-secondary);
  }
  h1 {
    /* the title sits where the large titles of the other sidebars do, 16 from the column's edge */
    margin: 0 -8px;
    padding: 8px 16px;
  }
  .avatar {
    display: flex;
  }
</style>
