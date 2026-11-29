<script module lang="ts">
  import { defineMeta } from '@storybook/addon-svelte-csf'
  import { expect, fn } from 'storybook/test'
  import Question from './Question.svelte'
  import Framework7Frame from '../templates/Framework7Frame.svelte'

  /**
   * Wait (up to two seconds) until something holds. It asserts nothing: a failed try inside `waitFor` would be logged as
   * an error, so the assertion comes after.
   */
  async function until(holds: () => boolean): Promise<void> {
    for (let tries = 0; tries < 80 && !holds(); tries++) await new Promise((done) => setTimeout(done, 25))
  }

  interface Args {
    open: boolean
    heading: string
    message?: string
    action: string
    keep?: string
    testid: string
    confirm?: string
    cancel?: string
    onconfirm: () => void
    oncancel: () => void
  }

  const onconfirm = fn<() => void>()
  const oncancel = fn<() => void>()

  type Canvas = { getByTestId(id: string): HTMLElement }
  /** The sheet slides up: wait until it is in place. */
  async function up(canvas: Canvas, id: string): Promise<void> {
    await until(() => canvas.getByTestId(id).classList.contains('modal-in'))
    await expect(canvas.getByTestId(id)).toHaveClass('modal-in')
  }

  /** An action sheet that asks before something is lost. It keeps nothing: the answer goes out. */
  const { Story } = defineMeta({
    title: 'Molecules/Question',
    component: Question,
    tags: ['autodocs'],
    args: {
      open: true,
      heading: 'Delete “Website”?',
      message: 'Its issues and its pages are deleted with it.',
      action: 'Delete Project',
      testid: 'projects-confirm',
      onconfirm,
      oncancel
    },
    beforeEach: () => {
      onconfirm.mockClear()
      oncancel.mockClear()
    },
    render: template
  })
</script>

{#snippet template(args: Args)}
  <div style="width:520px;height:360px">
    <Framework7Frame>
      <Question {...args} />
    </Framework7Frame>
  </div>
{/snippet}

<!-- Deleting asks first; the red button goes ahead. -->
<Story
  name="Deleting"
  play={async ({ canvas, userEvent }) => {
    await up(canvas, 'projects-confirm')
    await userEvent.click(canvas.getByTestId('projects-confirm-confirm'))
    await expect(onconfirm).toHaveBeenCalledTimes(1)
  }}
/>

<!-- Leaving with something typed: Keep Editing goes back to it. -->
<Story
  name="Unsaved changes"
  args={{
    heading: 'You have unsaved changes.',
    message: undefined,
    action: 'Discard Changes',
    keep: 'Keep Editing',
    testid: 'projects-form-discard',
    confirm: 'discard',
    cancel: 'keep'
  }}
  play={async ({ canvas, userEvent }) => {
    await up(canvas, 'projects-form-discard')
    await userEvent.click(canvas.getByTestId('projects-form-discard-keep'))
    await expect(oncancel).toHaveBeenCalledTimes(1)
    await expect(onconfirm).not.toHaveBeenCalled()
  }}
/>
