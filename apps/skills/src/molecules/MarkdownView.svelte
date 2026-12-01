<!-- @molecule MarkdownView — a file's Markdown rendered for reading: headings (Title 2 and below), paragraphs, bullet lists, links, and code and tables in their own scroll boxes, at a readable measure -->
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
    {:else if block.kind === 'table'}
      <!-- a table keeps its rows and scrolls sideways in its own box (decision 009); focusable so a keyboard scrolls it -->
      <!-- svelte-ignore a11y_no_noninteractive_tabindex (a scroll box takes focus so arrow keys scroll it: WCAG 2.1.1) -->
      <div class="scroll-box" role="region" aria-label="Table" tabindex="0">
        <table>
          <thead><tr>{#each block.head as cell, c (c)}<th><InlineText text={cell} /></th>{/each}</tr></thead>
          <tbody>
            {#each block.rows as row, r (r)}<tr>{#each row as cell, c (c)}<td><InlineText text={cell} /></td>{/each}</tr>{/each}
          </tbody>
        </table>
      </div>
    {:else}
      <!-- svelte-ignore a11y_no_noninteractive_tabindex (the same, for a code block) -->
      <pre class="scroll-box" role="region" aria-label="Code" tabindex="0"><code>{block.text}</code></pre>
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
  .scroll-box {
    max-width: 100%;
    overflow-x: auto;
  }
  div.scroll-box {
    border: 0.5px solid var(--skills-hairline);
    border-radius: 8px;
  }
  table {
    border-collapse: collapse;
    font-size: 15px;
    line-height: 20px;
  }
  th,
  td {
    padding: 8px 12px;
    text-align: left;
    white-space: nowrap;
    overflow-wrap: normal;
    border-bottom: 0.5px solid var(--skills-hairline);
  }
  th {
    font-weight: 600;
    background: var(--skills-code-fill);
  }
  tr:last-child td {
    border-bottom: 0;
  }
</style>
