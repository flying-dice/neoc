<!-- @molecule MessageRow — one message of a channel: under its header (avatar, name, an Agent badge for an agent, time) when it starts a group, or alone under the one before; a person's text as text, an agent's as Markdown, each mention the member's name, highlighted; an answer still being written, or stopped, says so -->
<script lang="ts">
  import { Markdown } from '@vos/chat'
  import MentionText from '../atoms/MentionText.svelte'
  import { MENTION, markdownWithMentions } from '../lib/mentions'
  import type { Who } from '@vos/kit/members'
  type Message = VosApp.Teams.Message

  interface Props {
    message: Message
    /** Who said it, as they are now. */
    author: Who
    /** It starts a group: its header is drawn. */
    first: boolean
    /** When it was said, as the page shows it. */
    time: string
    /** The name a member is shown with, for a mention. */
    nameOf: (id: string) => string
    /** The person reading: a mention of them stands out more. */
    me?: string
    /** Open a web address an agent gave, outside the app. */
    onlink: (url: string) => void
  }

  let { message, author, first, time, nameOf, me, onlink }: Props = $props()

  const agent = $derived(message.by === 'agent')
  const markdown = $derived(agent ? markdownWithMentions(message.text, message.mentions, nameOf, me) : '')

  // a mention in an agent's text is a link of Markdown's own, to a place in the page: it is followed nowhere
  function stay(event: MouseEvent): void {
    const href = (event.target as Element | null)?.closest('a')?.getAttribute('href')
    if (href?.startsWith(MENTION)) event.preventDefault()
  }
</script>

<div class="row" class:first data-testid="teams-message-{message.id}">
  <div class="gutter">
    {#if first}
      <ui-avatar name={author.name} avatar={author.avatar} agent={author.agent} size={36} aria-hidden="true"></ui-avatar>
    {/if}
  </div>
  <div class="body">
    {#if first}
      <p class="head">
        <span class="name" data-testid="teams-message-{message.id}-author">{author.name}</span>
        {#if agent}<span class="badge" data-testid="teams-message-{message.id}-agent">Agent</span>{/if}
        <time datetime={message.created} data-testid="teams-message-{message.id}-time">{time}</time>
      </p>
    {:else}
      <!-- under the header of the one before: a screen reader is still told who said it, and when -->
      <span class="unseen">{author.name}, {time}:</span>
    {/if}
    {#if agent}
      <!-- the click is a link's, which has its own role and keys, and bubbles to here -->
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <div class="agent" onclick={stay}>
        <Markdown text={markdown} {onlink} testid="teams-message-{message.id}-text" />
      </div>
    {:else}
      <p class="said" data-testid="teams-message-{message.id}-text">
        <MentionText text={message.text} mentions={message.mentions} {nameOf} {me} />
      </p>
    {/if}
    {#if message.state === 'writing'}
      <p class="note" data-testid="teams-message-{message.id}-writing">Writing…</p>
    {:else if message.state === 'stopped'}
      <p class="note" data-testid="teams-message-{message.id}-stopped">Stopped</p>
    {/if}
  </div>
</div>

<style>
  .row {
    display: grid;
    grid-template-columns: 36px minmax(0, 1fr);
    gap: 12px;
    padding: 1px 16px;
  }
  .first {
    padding-top: 8px;
  }
  .gutter {
    display: flex;
    justify-content: center;
    padding-top: 2px;
  }
  .body {
    min-width: 0;
    font: var(--type-body);
    letter-spacing: var(--tracking-body);
  }
  .head {
    display: flex;
    align-items: baseline;
    flex-wrap: wrap;
    gap: 8px;
    margin: 0 0 2px;
  }
  .name {
    font: var(--type-headline);
    letter-spacing: var(--tracking-body);
  }
  .badge {
    padding: 0 4px;
    border-radius: var(--radius-xs);
    background: var(--fill-tertiary);
    font: var(--type-caption1);
    letter-spacing: var(--tracking-caption);
    font-weight: 600;
    color: var(--label-secondary);
  }
  time {
    font: var(--type-footnote);
    letter-spacing: var(--tracking-footnote);
    color: var(--label-secondary);
    font-variant-numeric: tabular-nums;
  }
  .said {
    margin: 0;
  }
  .note {
    margin: 2px 0 0;
    font: var(--type-footnote);
    letter-spacing: var(--tracking-footnote);
    color: var(--label-secondary);
  }
  /* a mention in an agent's text: the link Markdown drew, drawn as a mention (MentionText's): it acts on nothing, so it
     is in the label colour on a fill, not the tint; a mention of you on the stronger fill */
  .agent :global(a[href^='#mention']) {
    padding: 0 2px;
    border-radius: var(--radius-xs);
    background: var(--fill-tertiary);
    color: var(--label);
    font-weight: 600;
    text-decoration: none;
    cursor: default;
  }
  .agent :global(a[href='#mention-me']) {
    background: var(--fill);
  }
  .unseen {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
</style>
