<!-- @organism ChatThread — one chat: its title and who it is with, what was said and done in it (who said a person's message over it when the app says, kept scrolled to the newest, each run of the agent's steps one row, a long chat's earlier items asked for as the person scrolls back), what the agent is at while its turn runs, and the composer under it -->
<script lang="ts">
  import type { Snippet } from 'svelte'
  import type { Conversation, Item } from '../types'
  import { entriesOf, statusOf, type PermissionOption } from '../lib/items'
  import StatusLine from '../atoms/StatusLine.svelte'
  import Composer from '../molecules/Composer.svelte'
  import MessageBubble from '../molecules/MessageBubble.svelte'
  import PlanSteps from '../molecules/PlanSteps.svelte'
  import QuestionCard from '../molecules/QuestionCard.svelte'
  import StepGroup from '../molecules/StepGroup.svelte'

  interface Props {
    conversation: Conversation
    /** The name of who the chat is with: the agent. */
    partner: string
    /** What the bar shows before that name (the agent's picture); nothing without it. */
    badge?: Snippet
    /** What a person's message shows over it: who said it (Agents draws their avatar and name); nothing without it. */
    sender?: Snippet<[Item]>
    /** What the bar holds before Delete This Chat: the app's own controls for who the chat is with (one small plain button). */
    actions?: Snippet
    /** What is typed so far. */
    draft: string
    /** Why the last call failed, shown over the composer. */
    failure?: string | null
    /** Show the way back to the list (a window too narrow for both). */
    back?: boolean
    ondraft: (text: string) => void
    onsend: () => void
    onstop: () => void
    /** Stop the work the agent has going in the background (the app asks first). */
    onrelease?: () => void
    /** The person answered a permission the agent asked for. */
    onanswer: (item: Item, option: PermissionOption) => void
    onremove: () => void
    onback?: () => void
    /** Open a web address the agent gave outside the app. */
    onlink: (url: string) => void
    /** The person scrolled back to the first item shown, and the conversation has `earlier` items: the app reads them. */
    onearlier?: () => void
    /** The app's word, which the test ids start with: `agents` gives `agents-thread`. */
    testid: string
  }

  let { conversation, partner, badge, sender, actions, draft, failure = null, back = false, ondraft, onsend, onstop, onrelease, onanswer, onremove, onback, onlink, onearlier, testid }: Props = $props()

  // a run of steps between the agent's words (one or more) is one row, which keeps its key as the run grows
  // (lib/items.ts): the keys the rows were last drawn with
  let keys: ReadonlySet<number> = new Set()
  const entries = $derived.by(() => {
    const made = entriesOf(conversation.items, keys)
    keys = new Set(made.flatMap((entry) => (entry.steps ? [entry.key] : [])))
    return made
  })
  const status = $derived(statusOf(conversation))

  let thread = $state<HTMLElement>()
  // everything the agent says or does moves the newest line: keep it in view
  const toNewest = (): void => thread?.scrollTo({ top: thread.scrollHeight })
  // within a screen of the first item shown: the earlier ones are asked for before the person reaches it
  const nearFirst = (): boolean => thread !== undefined && thread.scrollTop < thread.clientHeight
  const reach = (): void => {
    if (conversation.earlier && nearFirst()) onearlier?.()
  }
  // the first and the last item drawn, and how far the view was from the end when earlier items came in above it
  let drawn: { first?: number; last?: number } = {}
  let fromEnd: number | null = null
  $effect.pre(() => {
    const first = conversation.items[0]?.id
    const last = conversation.items.at(-1)?.id
    const earlierCame = first !== undefined && drawn.first !== undefined && first < drawn.first && last === drawn.last
    fromEnd = earlierCame && thread ? thread.scrollHeight - thread.scrollTop : null
    drawn = { first, last }
  })
  $effect(() => {
    void conversation.items
    // earlier items came in above: what the person was reading stays where it was
    if (fromEnd !== null && thread) thread.scrollTop = thread.scrollHeight - fromEnd
    else toNewest()
    // a stretch shorter than the view leaves the person at the first item still
    reach()
  })
  // the lines change height when the fonts arrive, after the first scroll
  $effect(() => {
    void document.fonts.ready.then(toNewest)
  })
</script>

<section class="chat" aria-label={conversation.chat.title}>
  <header class="bar">
    {#if back}
      <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <ui-button variant="plain" size="small" hit label="Back to the chats" onclick={onback} data-testid="{testid}-back">
        <ui-icon slot="icon" name="chevron.left"></ui-icon>
        Chats
      </ui-button>
    {/if}
    <h1 data-testid="{testid}-title">{conversation.chat.title}</h1>
    <p class="with">
      {@render badge?.()}
      {partner}
    </p>
    {@render actions?.()}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <ui-button variant="plain" size="small" square destructive hit label="Delete this chat" onclick={onremove} data-testid="{testid}-remove-chat">
      <ui-icon slot="icon" name="trash"></ui-icon>
    </ui-button>
  </header>
  <!-- a keyboard reaches the log to scroll it -->
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <div class="thread" bind:this={thread} onscroll={reach} role="log" tabindex="0" aria-label="Conversation" data-testid="{testid}-thread">
    {#if conversation.earlier}
      <div class="earlier" data-testid="{testid}-earlier"><ui-spinner label="Reading earlier messages"></ui-spinner></div>
    {/if}
    {#each entries as entry (entry.steps ? `steps-${entry.key}` : entry.item.id)}
      {#if entry.steps}
        <StepGroup steps={entry.steps} {onlink} {testid} />
      {:else}
        {@const item = entry.item}
        {#if item.kind === 'user' || item.kind === 'assistant'}
          {#if item.kind === 'user' && sender}
            <p class="sender" data-testid="{testid}-message-{item.id}-sender">{@render sender(item)}</p>
          {/if}
          <MessageBubble {item} {onlink} {testid} />
        {:else if item.kind === 'plan'}
          <PlanSteps {item} {testid} />
        {:else if item.kind === 'permission'}
          <QuestionCard {item} onanswer={(option) => onanswer(item, option)} {testid} />
        {:else if item.kind === 'error'}
          <ui-banner tone="error" data-testid="{testid}-item-error-{item.id}">{item.text}</ui-banner>
        {:else if item.kind === 'note'}
          <ui-banner tone="info" data-testid="{testid}-item-note-{item.id}">{item.text}</ui-banner>
        {/if}
      {/if}
    {:else}
      <ui-empty-state icon="sparkles" heading="Chat with {partner}" message="Write a message below."
      ></ui-empty-state>
    {/each}
  </div>
  <StatusLine text={status} {testid} />
  {#if failure}
    <ui-banner tone="error" data-testid="{testid}-failure">{failure}</ui-banner>
  {/if}
  <Composer {draft} busy={conversation.busy} waiting={conversation.waiting} holding={conversation.holding ?? false} {ondraft} {onsend} {onstop} {onrelease} {testid} />
</section>

<style>
  .chat {
    box-sizing: border-box;
    min-width: 0;
    height: 100%;
    /* the top clears the window's grabber, which the shell draws over the frame */
    padding-top: 28px;
    display: flex;
    flex-direction: column;
  }
  .bar {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 8px 4px 16px;
    border-bottom: 1px solid var(--separator);
  }
  h1 {
    margin: 0;
    min-width: 0;
    font: var(--type-headline);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .with {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 0 0 0 auto;
    font: var(--type-footnote);
    color: var(--label-secondary);
    white-space: nowrap;
  }
  .thread {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 16px;
  }
  /* who said a person's message, over its bubble on the right; nothing when the app has no one to name */
  .sender {
    align-self: flex-end;
    display: flex;
    align-items: center;
    gap: 6px;
    max-width: min(85%, 60ch);
    margin: 0 8px -8px;
    font: var(--type-caption1);
    color: var(--label-secondary);
  }
  .sender:empty {
    display: none;
  }
  .earlier {
    display: flex;
    justify-content: center;
    padding: 4px 0;
  }
  /* steps one after another (tools, thoughts, a plan) stack as one list */
  .thread > :global(.step + .step) {
    margin-top: -10px;
  }
</style>
