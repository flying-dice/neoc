<!-- @molecule FailureRow — where an agent could not answer in a channel, in the messages' columns: a warning glyph where an avatar goes, who, and why, in its own words, with Try Again -->
<script lang="ts">
  import type { Who } from '@vos/kit/members'

  interface Props {
    /** The error row's message id: its test ids end with it. */
    id: number
    agent: Who
    /** Why it could not answer. */
    reason: string
    /** Trying again is not possible (the channel is archived, which the composer's place says). */
    disabled?: boolean
    onretry: () => void
  }

  let { id, agent, reason, disabled = false, onretry }: Props = $props()
</script>

<div class="failure" data-testid="teams-failure-{id}">
  <span class="gutter"><ui-icon name="exclamationmark.triangle" size={20} label="Error"></ui-icon></span>
  <div class="body">
    <p class="said" data-testid="teams-failure-{id}-text"><strong>{agent.name}</strong> couldn’t answer: {reason}</p>
    <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <ui-button variant="tinted" size="small" hit {disabled} onclick={onretry} data-testid="teams-failure-{id}-retry">Try Again</ui-button>
  </div>
</div>

<style>
  /* the columns of a message: 36 for the glyph, 12, then the text */
  .failure {
    display: grid;
    grid-template-columns: 36px minmax(0, 1fr);
    gap: 12px;
    padding: 8px 16px;
  }
  .gutter {
    display: flex;
    justify-content: center;
    padding-top: 2px;
    color: var(--ios-red);
  }
  .body {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 4px 12px;
    min-width: 0;
  }
  .said {
    flex: 1 1 16em;
    min-width: 0;
    margin: 0;
    font: var(--type-body);
    letter-spacing: var(--tracking-body);
    overflow-wrap: anywhere;
  }
  strong {
    font-weight: 600;
  }
  ui-button {
    flex: none;
  }
</style>
