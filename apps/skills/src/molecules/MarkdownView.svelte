<!-- @molecule MarkdownView — a file's Markdown rendered for reading: headings (Title 2 and below), paragraphs, bullet lists and code, at a readable measure -->
<script lang="ts">
  import InlineText from '../atoms/InlineText.svelte'
  import { blocksOf } from '../lib/skill'

  interface Props {
    text: string
  }

  let { text }: Props = $props()
</script>

<div class="markdown" data-testid="skills-markdown">
  {#each blocksOf(text) as block, i (i)}
    {#if block.kind === 'heading'}
      {#if block.level === 1}<h2 class="h1"><InlineText text={block.text} /></h2>
      {:else if block.level === 2}<h3 class="h2"><InlineText text={block.text} /></h3>
      {:else}<h4 class="h3"><InlineText text={block.text} /></h4>{/if}
    {:else if block.kind === 'paragraph'}
      <p><InlineText text={block.text} /></p>
    {:else if block.kind === 'bullets'}
      <ul>
        {#each block.items as item, j (j)}<li><InlineText text={item} /></li>{/each}
      </ul>
    {:else}
      <pre><code>{block.text}</code></pre>
    {/if}
  {/each}
</div>

<style>
  /* prose wraps anywhere rather than widen the column; a code block scrolls inside its own box */
  .markdown {
    max-width: 640px;
    min-width: 0;
    overflow-wrap: anywhere;
    font-size: 17px;
    line-height: 20px;
    display: flex;
    flex-direction: column;
    gap: 12px;
    user-select: text;
    -webkit-user-select: text;
  }
  h2,
  h3,
  h4,
  p,
  ul,
  pre {
    margin: 0;
  }
  .h1 {
    font-size: 22px;
    line-height: 26px;
    font-weight: 600;
  }
  .h2 {
    font-size: 20px;
    line-height: 24px;
    font-weight: 600;
    margin-top: 6px;
  }
  .h3 {
    font-size: 17px;
    font-weight: 600;
    margin-top: 6px;
  }
  ul {
    padding-left: 17px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  li::marker {
    color: var(--f7-list-item-text-text-color);
  }
  .markdown > :global(*) {
    min-width: 0;
  }
  pre {
    padding: 12px;
    border-radius: 8px;
    background: var(--skills-code-fill);
    font-family: ui-monospace, 'SF Mono', Menlo, monospace;
    font-size: 15px;
    white-space: pre;
    overflow-x: auto;
    overflow-wrap: normal;
    max-width: 100%;
  }
</style>
