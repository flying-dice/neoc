<!-- @atom SourceLines — a file's exact text with line numbers: each line its own row, so a wrapped line keeps its number beside its first line; the numbers are hidden from screen readers -->
<script lang="ts">
  import { breakable } from '../lib/skill'

  interface Props {
    text: string
    /** What the text is, for screen readers. */
    label: string
  }

  let { text, label }: Props = $props()

  const lines = $derived(text.replace(/\r\n/g, '\n').split('\n'))
  const gutter = $derived(`${String(lines.length).length}ch`)
</script>

<div class="source" role="region" aria-label={label} style:--gutter={gutter} data-testid="skills-source">
  {#each lines as line, i (i)}
    <div class="line"><span class="number" aria-hidden="true">{i + 1}</span><span class="text">{#if line === ''}{' '}{:else}{#each breakable(line) as part, k (k)}{part}<wbr />{/each}{/if}</span></div>
  {/each}
</div>

<style>
  /* on the body's primary background, as the editor shows it */
  .source {
    min-width: 0;
    font-family: ui-monospace, 'SF Mono', Menlo, monospace;
    font-size: 15px;
    line-height: 19px;
    display: flex;
    flex-direction: column;
    gap: 2px;
    user-select: text;
    -webkit-user-select: text;
  }
  .line {
    display: flex;
    gap: 12px;
    align-items: flex-start;
  }
  .number {
    flex: none;
    width: var(--gutter);
    text-align: right;
    font-variant-numeric: tabular-nums;
    color: var(--f7-list-item-text-text-color);
    user-select: none;
    -webkit-user-select: none;
  }
  .text {
    flex: 1;
    min-width: 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
</style>
