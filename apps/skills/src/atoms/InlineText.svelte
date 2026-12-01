<!-- @atom InlineText — a line of Markdown's inline runs (strong, emphasis, code), each rendered as text, never as HTML -->
<script lang="ts">
  import { spansOf } from '../lib/skill'

  interface Props {
    text: string
  }

  let { text }: Props = $props()
</script>

{#each spansOf(text) as span, i (i)}{#if span.kind === 'strong'}<strong>{span.text}</strong>{:else if span.kind === 'em'}<em>{span.text}</em>{:else if span.kind === 'code'}<code>{span.text}</code>{:else}{span.text}{/if}{/each}

<style>
  code {
    font-family: ui-monospace, 'SF Mono', Menlo, monospace;
    font-size: 0.94em;
    padding: 1px 4px;
    border-radius: 4px;
    background: var(--skills-code-fill);
  }
</style>
