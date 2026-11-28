<script module lang="ts">
  import { defineMeta } from '@storybook/addon-svelte-csf'
  import { expect } from 'storybook/test'
  import Member from './Member.svelte'
  import type { Who } from '../lib/members'
  import { ADA, BUILDER, GONE, LINUS } from '../lib/fakeApi'
  import { who } from '../lib/samples'

  interface Args {
    who: Who
    size?: number
  }

  /** A person or an agent on an issue: their avatar and their name, as they are now. */
  const { Story } = defineMeta({
    title: 'Atoms/Member',
    component: Member,
    tags: ['autodocs'],
    args: { who: who(ADA.id)! },
    render: template
  })
</script>

{#snippet template(args: Args)}
  <p style="margin:0;padding:12px;width:240px;background:var(--bg-grouped);color:var(--label);font:var(--type-subheadline)">
    <Member {...args} />
  </p>
{/snippet}

<Story name="A person" />

<!-- An agent's avatar is a rounded square, and a screen reader is told it is an agent. -->
<Story
  name="An agent"
  args={{ who: who(BUILDER.id)! }}
  play={async ({ canvasElement }) => {
    await expect(canvasElement).toHaveTextContent('Builder, an agent')
  }}
/>

<!-- A person who can no longer sign in keeps their name, and it says so. -->
<Story name="No longer active" args={{ who: who(LINUS.id)! }} />

<!-- An id that names nobody now: an agent that was removed. -->
<Story
  name="Nobody now"
  args={{ who: who(GONE)! }}
  play={async ({ canvasElement }) => {
    await expect(canvasElement).toHaveTextContent('Unknown member')
  }}
/>
