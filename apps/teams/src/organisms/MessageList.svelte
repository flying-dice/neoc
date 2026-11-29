<!-- @organism MessageList — the open channel's messages, newest at the bottom: a line for each day, messages under their headers, the error rows where an agent could not answer; it keeps up live, staying at the bottom while you are there -->
<script lang="ts">
  import { tick } from 'svelte'
  import DayLine from '../atoms/DayLine.svelte'
  import FailureRow from '../molecules/FailureRow.svelte'
  import MessageRow from '../molecules/MessageRow.svelte'
  import type { Who } from '@vos/kit/members'
  import { timeOf, type Row } from '../lib/timeline'

  interface Props {
    /** The channel's name. */
    name: string
    rows: readonly Row[]
    /** There are older messages than these. */
    more: boolean
    who: (id: string) => Who
    /** The person reading: a mention of them stands out more. */
    me?: string
    /** The channel is archived: nothing is tried again in it. */
    archived: boolean
    onretry: (failure: VosApp.Teams.Message) => void
    onlink: (url: string) => void
  }

  let { name, rows, more, who, me, archived, onretry, onlink }: Props = $props()

  let scroller = $state<HTMLElement>()
  // the list is at its bottom: what comes is shown as it comes
  let pinned = true

  const nameOf = (id: string): string => who(id).name

  function scrolled(): void {
    if (!scroller) return
    pinned = scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight < 48
  }

  $effect(() => {
    void rows
    void tick().then(() => {
      if (pinned && scroller) scroller.scrollTop = scroller.scrollHeight
    })
  })
</script>

<!-- a scrolling region the keyboard can reach, named for what it holds; the log inside it announces what comes -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div class="scroll" bind:this={scroller} onscroll={scrolled} role="region" aria-label="Messages in #{name}" tabindex="0" data-testid="teams-messages">
  <div role="log">
    {#if !more}
      <div class="start" data-testid="teams-start">
        <p class="big"># {name}</p>
        <p>This is the start of #{name}.</p>
      </div>
    {/if}
    {#each rows as row (row.key)}
      {#if row.kind === 'day'}
        <DayLine label={row.label} />
      {:else if row.kind === 'failure'}
        <FailureRow id={row.message.id} agent={who(row.message.author)} reason={row.message.text} disabled={archived} onretry={() => onretry(row.message)} />
      {:else}
        <MessageRow message={row.message} author={who(row.message.author)} first={row.first} time={timeOf(row.message.created)} {nameOf} {me} {onlink} />
      {/if}
    {/each}
  </div>
</div>

<style>
  .scroll {
    box-sizing: border-box;
    height: 100%;
    overflow-y: auto;
    padding: 8px 0 12px;
    outline: none;
  }
  .scroll:focus-visible {
    outline: 2px solid var(--focus-ring);
    outline-offset: -2px;
  }
  .start {
    padding: 24px 16px 8px;
    color: var(--label-secondary);
    font: var(--type-subheadline);
    letter-spacing: var(--tracking-subheadline);
  }
  .start p {
    margin: 0;
  }
  .big {
    margin-bottom: 4px;
    font: var(--type-title2);
    letter-spacing: var(--tracking-title2);
    font-weight: 700;
    color: var(--label);
  }
</style>
