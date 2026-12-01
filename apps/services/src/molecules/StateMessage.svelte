<!-- @molecule StateMessage — an empty or failed state in a column: a glyph, a title, a sentence, and the one action that helps (Add Skill, Try Again) -->
<script lang="ts">
  import Glyph from '../atoms/Glyph.svelte'
  import { Block, Button } from 'framework7-svelte'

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
    <Block>
      <Button fill large type="button" onClick={onaction} data-testid="{testid}-action">{action}</Button>
    </Block>
  {/if}
</div>

<style>
  .state {
    --f7-button-large-text-transform: none;
    min-height: 100%;
    box-sizing: border-box;
    padding: 32px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 8px;
    text-align: center;
    color: var(--f7-list-item-text-text-color);
    min-width: 0;
    overflow-wrap: anywhere;
  }
  h2 {
    margin: 0;
    font-size: 17px;
    font-weight: 600;
    color: var(--f7-text-color);
  }
  p {
    margin: 0;
    font-size: 15px;
    max-width: min(320px, 100%);
  }
</style>
