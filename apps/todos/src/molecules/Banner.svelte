<!-- @molecule Banner — a change that did not go through: a warning glyph, one sentence and Retry, floating over the foot of the column the person is working in; told to a screen reader as it appears -->
<script lang="ts">
  import Glyph from '../atoms/Glyph.svelte'
  import { Link } from 'framework7-svelte'

  interface Props {
    message: string
    onretry: () => void
  }

  let { message, onretry }: Props = $props()
</script>

<div class="banner" role="alert" data-testid="todos-banner">
  <span class="icon"><Glyph name="exclamationmark_triangle_fill" size={17} /></span>
  <span class="message">{message}</span>
  <Link onClick={onretry} role="button" class="retry" data-testid="todos-retry">Retry</Link>
</div>

<style>
  .banner {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 4px 4px 4px 14px;
    border-radius: 14px;
    background: var(--todos-row);
    border: 0.5px solid var(--todos-hairline);
    color: var(--todos-label);
    font-size: 15px;
    line-height: 20px;
    min-width: 0;
  }
  .icon {
    flex: none;
    align-self: flex-start;
    padding-top: 12px;
    color: var(--todos-red);
  }
  .message {
    flex: 1;
    min-width: 0;
    padding: 6px 0;
    overflow-wrap: anywhere;
  }
  .banner :global(.retry) {
    flex: none;
    min-width: 44px;
    min-height: 44px;
    justify-content: center;
    font-size: 17px;
    font-weight: 600;
    color: var(--f7-theme-color);
  }
</style>
