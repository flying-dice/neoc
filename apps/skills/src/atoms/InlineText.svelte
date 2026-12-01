<!-- @atom InlineText — a line of Markdown's inline runs (strong, emphasis, code, a bare address as a link), each rendered as text, never as HTML -->
<script lang="ts">
  import { breakable, spansOf } from '../lib/skill'

  interface Props {
    text: string
  }

  let { text }: Props = $props()

  /** Open an address outside the app: the sandboxed frame cannot navigate, so the host opens it (http and https only). */
  function open(event: MouseEvent, url: string): void {
    event.preventDefault()
    // a link the host refuses is logged by the host; nothing here waits on it
    if (typeof vos !== 'undefined') void vos.host.open_link(url).catch(() => {})
  }
</script>

{#each spansOf(text) as span, i (i)}{#if span.kind === 'strong'}<strong>{span.text}</strong>{:else if span.kind === 'em'}<em>{span.text}</em>{:else if span.kind === 'code'}<code>{span.text}</code>{:else if span.kind === 'link'}<a href={span.text} class="external" rel="noopener noreferrer" onclick={(e) => open(e, span.text)} data-testid="skills-link">{#each breakable(span.text) as part, k (k)}{part}<wbr />{/each}</a>{:else}{#each breakable(span.text) as part, k (k)}{part}<wbr />{/each}{/if}{/each}

<style>
  code {
    font-family: ui-monospace, 'SF Mono', Menlo, monospace;
    font-size: 0.94em;
    padding: 1px 4px;
    border-radius: 4px;
    background: var(--skills-code-fill);
  }
  a {
    color: var(--f7-theme-color);
  }
</style>
