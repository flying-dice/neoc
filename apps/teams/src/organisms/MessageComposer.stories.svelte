<script module lang="ts">
  import { defineMeta } from '@storybook/addon-svelte-csf'
  import { expect, fn, waitFor } from 'storybook/test'
  import { readText } from '@vos/storybook/kit'
  import MessageComposer from './MessageComposer.svelte'
  import type { Mentionable } from '../lib/teams.svelte'
  import { ALAN, CODER, GRACE, who } from '../lib/samples'

  const mentionable: Mentionable = { people: [who(GRACE.id)], agents: [who(CODER.id)], others: [who(ALAN.id)] }

  interface Args {
    draft: string
    archived: boolean
    narrow?: boolean
  }

  /** Where a message is typed: Enter sends, Shift+Enter starts a new line, @ opens who can be mentioned. */
  const { Story } = defineMeta({
    title: 'Organisms/MessageComposer',
    component: MessageComposer,
    tags: ['autodocs'],
    args: { draft: '', archived: false },
    render: template
  })
</script>

{#snippet template(args: Args)}
  {@const state = { draft: args.draft }}
  <div style="width:560px;padding-top:280px;background:var(--bg);color:var(--label)">
    <MessageComposer
      name="general"
      draft={args.draft}
      {mentionable}
      archived={args.archived}
      narrow={args.narrow}
      ondraft={(text) => (state.draft = text)}
      onpick={fn()}
      onsend={fn()}
      onunarchive={fn()}
    />
  </div>
{/snippet}

<Story name="Empty" />

<Story name="Something typed" args={{ draft: 'The footer says 2025.\nCan someone look?' }} />

<!-- `@` lists the channel's people, its agents, then everyone else under Not in This Channel; the first is marked. -->
<Story
  name="Mentioning"
  args={{ draft: '@' }}
  play={async ({ canvas, userEvent }) => {
    const field = canvas.getByTestId('teams-composer-input') as HTMLTextAreaElement
    await userEvent.click(field)
    // the caret after the @: where a mention is being typed
    field.setSelectionRange(1, 1)
    await userEvent.keyboard('{ArrowRight}')
    await waitFor(() => expect(canvas.getByTestId('teams-mentions')).toBeVisible())
    await expect(readText(canvas.getByTestId('teams-mentions'))).toContain('Not in This Channel')
    await expect(canvas.getByTestId(`teams-mention-${CODER.id}`)).toBeVisible()
    await expect(canvas.getByTestId(`teams-mention-${GRACE.id}`)).toHaveProperty('selected', true)
    await expect(field).toHaveAttribute('aria-activedescendant', 'teams-mention-list-0')
  }}
/>

<!-- An archived channel takes no message: it says so, with Unarchive. -->
<Story
  name="Archived"
  args={{ archived: true }}
  play={async ({ canvas }) => {
    await expect(canvas.getByTestId('teams-archived-note')).toHaveTextContent('This channel is archived')
    await expect(canvas.queryByTestId('teams-composer-input')).toBeNull()
  }}
/>
