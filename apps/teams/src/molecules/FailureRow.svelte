<!-- @molecule FailureRow — where an agent could not answer in a channel: who, and why, in its own words, with Try again -->
<script lang="ts">
  import type { Who } from '@vos/kit/members'

  interface Props {
    /** The error row's message id: its test ids end with it. */
    id: number
    agent: Who
    /** Why it could not answer. */
    reason: string
    /** Trying again is not possible (the channel is archived). */
    disabled?: boolean
    onretry: () => void
  }

  let { id, agent, reason, disabled = false, onretry }: Props = $props()
</script>

<div class="failure" data-testid="teams-failure-{id}">
  <ui-icon name="exclamationmark.triangle" size={16}></ui-icon>
  <p class="said" data-testid="teams-failure-{id}-text"><strong>{agent.name}</strong> couldn’t answer: {reason}</p>
  <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <ui-button variant="tinted" size="small" hit {disabled} onclick={onretry} data-testid="teams-failure-{id}-retry">Try again</ui-button>
</div>

<style>
  .failure {
    display: flex;
    align-items: center;
    gap: 10px;
    margin: 6px 16px 6px 62px;
    padding: 8px 8px 8px 12px;
    border-radius: var(--radius-md);
    background: color-mix(in srgb, var(--ios-red) 10%, transparent);
    font: var(--type-subheadline);
  }
  ui-icon {
    flex: none;
    color: var(--ios-red);
  }
  .said {
    flex: 1;
    min-width: 0;
    margin: 0;
    overflow-wrap: anywhere;
  }
  strong {
    font-weight: 600;
  }
  ui-button {
    flex: none;
  }
</style>
