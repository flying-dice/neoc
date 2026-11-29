<script module lang="ts">
  import { defineMeta } from '@storybook/addon-svelte-csf'
  import { expect, fn, waitFor } from 'storybook/test'
  import ChannelSheet from './ChannelSheet.svelte'

  /** A choice of an action sheet: the sheet draws its choices in its shadow root, so the canvas never finds them by id. */
  function sheetChoice(canvas: { getByTestId(id: string): HTMLElement }, sheet: string, value: string): HTMLElement | null {
    return canvas.getByTestId(sheet).shadowRoot!.querySelector<HTMLElement>(`[data-testid="${sheet}-${value}"]`)
  }
  /** Wait for a choice of an action sheet to be drawn (a plain error while it is not, so the wait logs nothing), and give it. */
  const choice = (canvas: { getByTestId(id: string): HTMLElement }, sheet: string, value: string): Promise<HTMLElement> =>
    waitFor(() => {
      const found = sheetChoice(canvas, sheet, value)
      if (!found) throw new Error(`${sheet}-${value} is not drawn yet`)
      return found
    })

  interface Args {
    mode: 'new' | 'rename'
    name: string
    problem: string | null
    refused: string | null
    ready: boolean
    busy?: boolean
    changed?: boolean
    failure?: string | null
  }

  /** The sheet that starts a channel or renames one, in the channel's column: its name, and what is wrong with it. */
  const { Story } = defineMeta({
    title: 'Organisms/ChannelSheet',
    component: ChannelSheet,
    tags: ['autodocs'],
    args: { mode: 'new', name: '', problem: null, refused: null, ready: false },
    render: template
  })
</script>

{#snippet template(args: Args)}
  <!-- the channel's column the sheet takes -->
  <div style="width:560px;height:640px;background:var(--bg);color:var(--label)">
    <ChannelSheet {...args} onname={fn()} onsave={fn()} oncancel={fn()} />
  </div>
{/snippet}

<Story
  name="A new channel"
  play={async ({ canvas }) => {
    await expect(canvas.getByTestId('teams-sheet-save')).toHaveProperty('disabled', true)
    await expect(canvas.getByTestId('teams-sheet-form')).toHaveProperty('footer', 'Letters, digits and dashes, like design-review.')
  }}
/>

<Story
  name="A name with a space"
  args={{ name: 'design review', problem: 'Use letters, digits and dashes, with no spaces.', changed: true }}
  play={async ({ canvas }) => {
    await expect(canvas.getByTestId('teams-sheet-form')).toHaveProperty('footer', 'Use letters, digits and dashes, with no spaces.')
    await expect(canvas.getByTestId('teams-sheet-name')).toHaveProperty('invalid', true)
  }}
/>

<!-- The backend refused the name: another channel has it. -->
<Story name="A name another channel has" args={{ name: 'General', refused: 'Another channel is called #General.', ready: true, changed: true }} />

<Story name="Renaming" args={{ mode: 'rename', name: 'general', ready: true }} />

<!-- The name is being sent: the bar says so, and nothing more can be sent or cancelled until it is answered. -->
<Story name="Creating" args={{ name: 'launch', ready: true, busy: true, changed: true }} />

<!-- The backend could not be reached: the banner says so, and Create tries again. -->
<Story name="Not sent" args={{ name: 'launch', ready: true, changed: true, failure: 'The Teams app is not running.' }} />

<!-- Cancel with a name typed asks first: Discard Changes, Keep Editing. -->
<Story
  name="Leaving with a name typed"
  tags={['keep-focus']}
  args={{ name: 'launch', ready: true, changed: true }}
  play={async ({ canvas, userEvent }) => {
    await userEvent.click(canvas.getByTestId('teams-sheet-cancel'))
    await waitFor(() => expect(canvas.getByTestId('teams-sheet-discard')).toHaveProperty('open', true))
    await expect(await choice(canvas, 'teams-sheet-discard', 'keep')).toBeVisible()
    await expect(await choice(canvas, 'teams-sheet-discard', 'discard')).toHaveTextContent('Discard Changes')
  }}
/>
