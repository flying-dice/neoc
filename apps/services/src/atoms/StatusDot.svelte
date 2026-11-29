<!-- @atom StatusDot — how a service is doing, as a mark that says it in words to a screen reader: a coloured dot, an empty ring for one that is not going, and a warning triangle for one that failed, so the colour is never the only sign -->
<script lang="ts">
  import type { Tone } from '../lib/format'

  interface Props {
    tone: Tone
    /** What the mark means, in words. */
    label: string
    /** It is drawn on the tint of a selected row: the marks are white there, as the row's own text is. */
    inverse?: boolean
  }

  let { tone, label, inverse = false }: Props = $props()
</script>

<span class="mark" class:inverse>
  {#if tone === 'bad'}
    <ui-icon class="bad" name="exclamationmark.triangle" size={16} weight={2.5} {label}></ui-icon>
  {:else}
    <span class="dot {tone}" role="img" aria-label={label}></span>
  {/if}
</span>

<style>
  /* every mark has the same box, so the dots and the triangle line up down a list */
  .mark {
    flex: none;
    display: inline-grid;
    place-items: center;
    width: 16px;
    height: 16px;
  }
  .dot {
    display: block;
    box-sizing: border-box;
    width: 10px;
    height: 10px;
    border-radius: 50%;
  }
  .on {
    background: var(--ios-green);
  }
  /* not going is an empty ring (a mark, not a line): told apart from the others without its colour */
  .off {
    box-shadow: inset 0 0 0 2px var(--label-tertiary);
  }
  .busy {
    background: var(--ios-orange);
  }
  .bad {
    color: var(--ios-red);
  }
  /* on a selected row's fill the colours would vanish: the marks take the row's own text colour, and the shapes tell them
     apart (the row says it in words) */
  .inverse .on,
  .inverse .busy {
    background: currentColor;
  }
  .inverse .off {
    box-shadow: inset 0 0 0 2px currentColor;
  }
  .inverse .bad {
    color: inherit;
  }
</style>
