<script module lang="ts">
  import { defineMeta } from '@storybook/addon-svelte-csf'
  import { expect, fn } from 'storybook/test'
  import ChannelSheet from './ChannelSheet.svelte'

  interface Args {
    mode: 'new' | 'rename'
    name: string
    problem: string | null
    refused: string | null
    ready: boolean
  }

  /** The sheet that starts a channel or renames one: its name, and what is wrong with it. */
  const { Story } = defineMeta({
    title: 'Organisms/ChannelSheet',
    component: ChannelSheet,
    tags: ['autodocs'],
    args: { mode: 'new', name: '', problem: null, refused: null, ready: false },
    render: template
  })
</script>

{#snippet template(args: Args)}
  <!-- the window the sheet is over -->
  <div style="width:560px;height:640px;background:var(--bg)">
    <ChannelSheet {...args} onname={fn()} onsave={fn()} oncancel={fn()} />
  </div>
{/snippet}

<Story name="A new channel" />

<Story
  name="A name with a space"
  args={{ name: 'design review', problem: 'Use letters, digits and dashes, with no spaces.' }}
  play={async ({ canvas }) => {
    await expect(canvas.getByTestId('teams-sheet-form')).toBeVisible()
  }}
/>

<!-- The backend refused the name: another channel has it. -->
<Story name="A name another channel has" args={{ name: 'General', refused: 'Another channel is called #General.', ready: true }} />

<Story name="Renaming" args={{ mode: 'rename', name: 'general', ready: true }} />
