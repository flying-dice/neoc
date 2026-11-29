<!-- @atom MentionText — what a person said, as text: their line breaks kept, and each mention the member's name as it is now, highlighted (more strongly when it is you) -->
<script lang="ts">
  import { segments } from '../lib/mentions'

  interface Props {
    /** The text, each mention written `<@memberId>`. */
    text: string
    /** The member ids it mentions: only these references are mentions. */
    mentions: readonly string[]
    /** The name a member is shown with. */
    nameOf: (id: string) => string
    /** The person reading: a mention of them stands out more. */
    me?: string
  }

  let { text, mentions, nameOf, me }: Props = $props()

  const pieces = $derived(segments(text, mentions))
</script>

<!-- no space between the pieces: the text is pre-wrapped, so any would show -->
<span class="text"
  >{#each pieces as piece, i (i)}{#if 'mention' in piece}<span class="mention" class:me={piece.mention === me}>@{nameOf(piece.mention)}</span
      >{:else}{piece.text}{/if}{/each}</span
>

<style>
  /* the person's line breaks are kept; the markup's own are not */
  .text {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    user-select: text;
  }
  /* a mention acts on nothing, so it is in the label colour on a fill, not the tint */
  .mention {
    padding: 0 2px;
    border-radius: var(--radius-xs);
    background: var(--fill-tertiary);
    color: var(--label);
    font-weight: 600;
  }
  /* you: the stronger fill, as a name called out to you */
  .mention.me {
    background: var(--fill);
  }
</style>
