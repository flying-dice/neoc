<script module lang="ts">
  import { defineMeta } from '@storybook/addon-svelte-csf'
  import { expect, fn } from 'storybook/test'
  import Composer from './Composer.svelte'

  interface Args {
    draft: string
    busy: boolean
    holding?: boolean
    onrelease: () => void
    ondraft: (text: string) => void
    onsend: () => void
    onstop: () => void
  }

  const ondraft = fn<(text: string) => void>()
  const onsend = fn<() => void>()
  const onstop = fn<() => void>()
  const onrelease = fn<() => void>()

  /** The kit's text field holds the real input in its shadow tree. */
  const input = (canvas: { getByTestId(id: string): HTMLElement }): HTMLInputElement =>
    canvas.getByTestId('chat-composer-input').shadowRoot!.querySelector('input')!

  /** Where a message is typed. It keeps nothing: the text comes in, what was typed and the wish to send go out. */
  const { Story } = defineMeta({
    title: 'Molecules/Composer',
    component: Composer,
    tags: ['autodocs'],
    args: { draft: '', busy: false, ondraft, onsend, onstop, onrelease },
    beforeEach: () => {
      ondraft.mockClear()
      onsend.mockClear()
      onstop.mockClear()
      onrelease.mockClear()
    },
    render: template
  })
</script>

{#snippet template(args: Args)}
  <div style="width:420px;background:var(--bg);color:var(--label)">
    <Composer {...args} testid="chat" />
  </div>
{/snippet}

<!-- Nothing typed: there is nothing to send. -->
<Story
  name="Empty"
  play={async ({ canvas }) => {
    await expect(canvas.getByTestId('chat-composer-send')).toHaveAttribute('disabled')
  }}
/>

<Story
  name="With a message"
  args={{ draft: 'What is 12 times 7?' }}
  play={async ({ canvas }) => {
    await expect(input(canvas)).toHaveValue('What is 12 times 7?')
    await expect(canvas.getByTestId('chat-composer-send')).not.toHaveAttribute('disabled')
  }}
/>

<!-- The agent is answering: the button stops it. -->
<Story
  name="While the agent answers"
  args={{ busy: true }}
  play={async ({ canvas, userEvent }) => {
    await userEvent.click(canvas.getByTestId('chat-composer-stop'))
    await expect(onstop).toHaveBeenCalledTimes(1)
  }}
/>

<!-- The agent has work going in the background and is not answering: a labelled button above the field stops it. -->
<Story
  name="Holding work in the background"
  args={{ holding: true }}
  play={async ({ canvas, userEvent }) => {
    await expect(canvas.getByTestId('chat-composer-send')).toBeVisible()
    await userEvent.click(canvas.getByTestId('chat-composer-release'))
    await expect(onrelease).toHaveBeenCalledTimes(1)
    await expect(onstop).not.toHaveBeenCalled()
  }}
/>

<!-- Typing reports the text; Enter and the button both send. -->
<Story
  name="Typing and sending"
  tags={['play-only']}
  args={{ draft: 'hi' }}
  play={async ({ canvas, userEvent }) => {
    await userEvent.type(input(canvas), '!')
    await expect(ondraft).toHaveBeenLastCalledWith('hi!')
    await userEvent.keyboard('{Enter}')
    await expect(onsend).toHaveBeenCalledTimes(1)
    await userEvent.click(canvas.getByTestId('chat-composer-send'))
    await expect(onsend).toHaveBeenCalledTimes(2)
  }}
/>
