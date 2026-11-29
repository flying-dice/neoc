<!-- @organism MessageComposer — where a message is typed: many lines (Enter sends, Shift+Enter starts a new line); @ opens who can be mentioned, picked with the arrow keys and Enter or Tab; an archived channel says so, with Unarchive, instead -->
<script lang="ts">
  import { tick } from 'svelte'
  import MentionList from '../molecules/MentionList.svelte'
  import type { Who } from '@vos/kit/members'
  import { matches, pick, typing, type MentionGroup } from '../lib/mentions'
  import type { Mentionable } from '../lib/teams.svelte'

  interface Props {
    /** The channel's name, for the field's hint. */
    name: string
    draft: string
    mentionable: Mentionable
    archived: boolean
    /** The mention list takes the whole width (a narrow window). */
    narrow?: boolean
    ondraft: (text: string) => void
    /** Someone was picked from the mention list: their `@Name` is a mention. */
    onpick: (who: Who) => void
    onsend: () => void
    onunarchive: () => void
  }

  let { name, draft, mentionable, archived, narrow = false, ondraft, onpick, onsend, onunarchive }: Props = $props()

  const LIST = 'teams-mention-list'
  // the most lines the field grows to before it scrolls in itself, in px
  const TALLEST = 160

  let field = $state<HTMLTextAreaElement>()
  let caret = $state(0)
  let marked = $state(0)
  // Escape put the list away: it comes back when something is typed
  let dismissed = $state(false)

  const mention = $derived(dismissed ? null : typing(draft, caret))
  const groups: MentionGroup[] = $derived.by(() => {
    if (!mention) return []
    const of = (options: Who[]): Who[] => options.filter((who) => matches(who, mention.query))
    return [
      { label: 'People', options: of(mentionable.people) },
      { label: 'Agents', options: of(mentionable.agents) },
      { label: 'Not in this channel', options: of(mentionable.others) }
    ].filter((group) => group.options.length > 0)
  })
  const options = $derived(groups.flatMap((group) => group.options))
  const listing = $derived(options.length > 0)

  // the field grows with what is typed, up to a point, and shrinks again when it is sent
  $effect(() => {
    void draft
    if (!field) return
    field.style.height = 'auto'
    field.style.height = `${Math.min(field.scrollHeight, TALLEST)}px`
  })

  function typed(event: Event & { currentTarget: HTMLTextAreaElement }): void {
    ondraft(event.currentTarget.value)
    caret = event.currentTarget.selectionStart
    dismissed = false
    marked = 0
  }

  async function choose(who: Who): Promise<void> {
    if (!mention) return
    const next = pick(draft, mention, who)
    ondraft(next.draft)
    onpick(who)
    caret = next.caret
    await tick()
    field?.focus()
    field?.setSelectionRange(next.caret, next.caret)
  }

  function keyed(event: KeyboardEvent): void {
    if (event.isComposing) return
    if (listing) {
      if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
        event.preventDefault()
        marked = (marked + (event.key === 'ArrowDown' ? 1 : options.length - 1)) % options.length
        return
      }
      if (event.key === 'Enter' || event.key === 'Tab') {
        event.preventDefault()
        const who = options[marked] ?? options[0]
        if (who) void choose(who)
        return
      }
      if (event.key === 'Escape') {
        event.preventDefault()
        dismissed = true
        return
      }
    }
    if (event.key === 'Enter' && !event.shiftKey) {
      event.preventDefault()
      onsend()
    }
  }
</script>

{#if archived}
  <div class="archived" data-testid="teams-archived-note">
    <p>This channel is archived</p>
    <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <ui-button variant="tinted" size="small" hit onclick={onunarchive} data-testid="teams-unarchive">Unarchive</ui-button>
  </div>
{:else}
  <form
    class="composer"
    class:narrow
    onsubmit={(e) => {
      e.preventDefault()
      onsend()
    }}
  >
    {#if listing}
      <div class="mentions">
        <MentionList {groups} {marked} id={LIST} onpick={(who) => void choose(who)} />
      </div>
    {/if}
    <div class="box">
      <textarea
        bind:this={field}
        rows="1"
        aria-label="Message #{name}"
        aria-autocomplete="list"
        aria-controls={listing ? LIST : undefined}
        aria-activedescendant={listing ? `${LIST}-${marked}` : undefined}
        placeholder="Message #{name}"
        enterkeyhint="send"
        maxlength={8000}
        value={draft}
        oninput={typed}
        onkeydown={keyed}
        onkeyup={(e) => (caret = e.currentTarget.selectionStart)}
        onclick={(e) => (caret = e.currentTarget.selectionStart)}
        data-testid="teams-composer-input"
      ></textarea>
      <ui-button type="submit" square shape="circle" hit label="Send" disabled={draft.trim() === ''} data-testid="teams-composer-send">
        <ui-icon slot="icon" name="arrow.up" size={18} weight={2.5}></ui-icon>
      </ui-button>
    </div>
  </form>
{/if}

<style>
  .composer {
    position: relative;
    padding: 6px 12px 12px;
  }
  /* the list opens over the field, from its start: the whole width in a narrow window */
  .mentions {
    position: absolute;
    bottom: calc(100% - 2px);
    left: 12px;
    width: min(340px, calc(100% - 24px));
    z-index: 5;
  }
  .narrow .mentions {
    right: 12px;
    width: auto;
  }
  .box {
    display: flex;
    align-items: flex-end;
    gap: 6px;
    padding: 4px 4px 4px 14px;
    border: 1px solid var(--separator);
    border-radius: var(--radius-xl);
    background: var(--bg);
  }
  .box:focus-within {
    border-color: var(--link);
  }
  textarea {
    flex: 1;
    min-width: 0;
    box-sizing: border-box;
    min-height: 36px;
    max-height: 160px;
    margin: 0;
    padding: 7px 0;
    border: 0;
    background: none;
    color: var(--label);
    font: var(--type-body);
    line-height: 22px;
    resize: none;
    outline: none;
  }
  textarea::placeholder {
    color: var(--placeholder);
  }
  .archived {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 12px;
    flex-wrap: wrap;
    padding: 12px 16px 16px;
    border-top: 1px solid var(--separator);
    font: var(--type-subheadline);
    color: var(--label-secondary);
  }
  .archived p {
    margin: 0;
  }
</style>
