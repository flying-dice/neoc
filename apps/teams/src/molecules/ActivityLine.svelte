<!-- @molecule ActivityLine — one agent answering in the channel, over the composer: its avatar and what it is doing (reading the channel, thinking, using a tool, writing, waiting for permission in Agents), and Stop for the person who started it (what it said stays, so Stop is not red) -->
<script lang="ts">
  import { StatusLine } from '@vos/chat'
  import { doing } from '../lib/activity'
  import type { Who } from '@vos/kit/members'
  type Run = VosApp.Teams.Run

  interface Props {
    run: Run
    agent: Who
    /** The person reading started it: they may stop it. */
    stoppable: boolean
    onstop: () => void
  }

  let { run, agent, stoppable, onstop }: Props = $props()
</script>

<div class="line" class:stoppable data-testid="teams-activity-{run.id}">
  <ui-avatar name={agent.name} avatar={agent.avatar} agent size={20} aria-hidden="true"></ui-avatar>
  <div class="status">
    <StatusLine text={doing(agent.name, run)} testid="teams-activity-{run.id}" />
  </div>
  {#if stoppable}
    <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <ui-button variant="plain" size="small" hit label="Stop {agent.name}" onclick={onstop} data-testid="teams-activity-{run.id}-stop">Stop</ui-button>
  {/if}
</div>

<style>
  .line {
    display: flex;
    align-items: center;
    gap: 2px;
    min-height: 28px;
    padding: 0 12px 0 16px;
  }
  /* Stop is a 44 pt target: the line is as tall, so two lines' targets never overlap */
  .stoppable {
    min-height: 44px;
  }
  ui-avatar {
    flex: none;
  }
  .status {
    flex: 1;
    min-width: 0;
  }
  /* the status line's own inset is the avatar's gap here */
  .status :global([role='status']) {
    padding-inline: 8px 0;
  }
</style>
