<!-- @molecule SessionBar — one line under the terminal that says where the session is, with the one thing to do about it -->
<script lang="ts">
  interface Props {
    /** What happened, as a sentence. */
    message: string
    /** The button's label; no button without one. */
    action?: string
    /** A spinner before the sentence: something is on its way. */
    busy?: boolean
    onaction?: () => void
  }

  let { message, action, busy = false, onaction }: Props = $props()
</script>

<div class="bar" role="status" data-testid="terminal-bar">
  {#if busy}<ui-spinner label="Starting the shell"></ui-spinner>{/if}
  <p class="message" data-testid="terminal-bar-message">{message}</p>
  {#if action}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <ui-button variant="tinted" size="small" hit onclick={() => onaction?.()} data-testid="terminal-bar-action">{action}</ui-button>
  {/if}
</div>

<style>
  .bar {
    box-sizing: border-box;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 12px;
    min-height: 44px;
    padding: 8px 16px;
    background: var(--bg-elevated, var(--bg));
    border-top: 1px solid var(--separator);
    color: var(--label);
  }
  .bar :global(ui-button) {
    flex: none;
    margin-inline-start: auto;
  }
  .message {
    flex: 1 1 14em;
    min-width: 0;
    margin: 0;
    font: var(--type-footnote);
    overflow-wrap: anywhere;
  }
</style>
