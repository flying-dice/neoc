<!-- @molecule StateMessage — an empty or failed state in a column: a glyph, a title, a sentence, and the one action that helps (Try Again) -->
<script lang="ts">
  import Glyph from '../atoms/Glyph.svelte'
  import { Button } from 'framework7-svelte'

  interface Props {
    /** A Framework7 Icons glyph. */
    icon: string
    title: string
    message: string
    action?: string
    onaction?: () => void
    testid: string
  }

  let { icon, title, message, action, onaction, testid }: Props = $props()
</script>

<div class="state" data-testid={testid}>
  <Glyph name={icon} size={44} />
  <h2>{title}</h2>
  <p>{message}</p>
  {#if action && onaction}
    <Button fill large type="button" class="action" onClick={onaction} data-testid="{testid}-action">{action}</Button>
  {/if}
</div>

<style>
  .state {
    --f7-button-large-text-transform: none;
    --f7-button-large-height: 50px;
    --f7-button-large-font-size: 17px;
    --f7-button-large-font-weight: 600;
    --f7-button-border-radius: 12px;
    min-height: 100%;
    box-sizing: border-box;
    padding: 32px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 8px;
    text-align: center;
    color: var(--todos-label2);
    overflow-wrap: anywhere;
  }
  h2 {
    margin: 0;
    font-size: 17px;
    font-weight: 600;
    line-height: 22px;
    color: var(--todos-label);
  }
  p {
    margin: 0;
    font-size: 15px;
    line-height: 20px;
    max-width: 320px;
  }
  .state :global(.action) {
    margin-top: 8px;
    padding: 0 20px;
    width: auto;
    background-color: var(--todos-selection);
  }
</style>
