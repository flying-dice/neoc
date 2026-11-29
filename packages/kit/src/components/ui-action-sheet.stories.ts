import type { Meta, StoryObj } from '@storybook/web-components-vite'
import { html, type TemplateResult } from 'lit'
import { expect, fn, userEvent, waitFor, within } from 'storybook/test'
import './ui-action-sheet'
import './ui-button'

const meta: Meta = {
  title: 'Feedback/Action sheet',
  component: 'ui-action-sheet',
  tags: ['autodocs'],
  parameters: { controls: { disable: true }, layout: 'fullscreen' }
}
export default meta
type Story = StoryObj

type Sheet = HTMLElement & { open: boolean; updateComplete: Promise<unknown> }

const unsaved = [
  { value: 'keep', label: 'Keep Editing' },
  { value: 'discard', label: 'Discard Changes', destructive: true }
]

const choice = (sheet: HTMLElement, value: string): HTMLElement =>
  sheet.shadowRoot!.querySelector<HTMLElement>(`[data-testid="${sheet.dataset.testid}-${value}"]`)!
const focused = (sheet: HTMLElement): Element | null => sheet.shadowRoot!.activeElement
const surface = (sheet: HTMLElement): HTMLElement =>
  sheet.shadowRoot!.querySelector<HTMLElement>('.pop, dialog')!

/** The page a sheet is asked from: the Cancel of a form, which opens it, and the sheet pointing at it. */
const asking = (sheet: TemplateResult): TemplateResult =>
  html`<div style="height:100vh;display:grid;place-items:center">
    <ui-button
      id="cancel-form"
      data-testid="ask"
      variant="gray"
      hit
      @click=${(e: Event) => {
        ;((e.currentTarget as HTMLElement).nextElementSibling as Sheet).open = true
      }}
      >Cancel</ui-button
    >
    ${sheet}
  </div>`

/** A regular-width window: a popover from the control that opened it, with no Cancel. */
export const Popover: Story = {
  render: () =>
    asking(
      html`<ui-action-sheet
        data-testid="sheet"
        open
        anchor="cancel-form"
        heading="You have unsaved changes."
        .options=${unsaved}
      ></ui-action-sheet>`
    ),
  play: async ({ canvasElement }) => {
    const sheet = within(canvasElement).getByTestId('sheet')
    const pop = surface(sheet)
    await expect(pop.matches(':popover-open')).toBe(true)
    // the destructive choice is first, and the focus is on the one that deletes nothing
    const [first] = sheet.shadowRoot!.querySelectorAll('ui-button')
    await expect(first).toBe(choice(sheet, 'discard'))
    await waitFor(() => expect(focused(sheet)).toBe(choice(sheet, 'keep')))
    // no Cancel in the popover form, and it does not cover the control it points at
    await expect(sheet.shadowRoot!.querySelector('[part=cancel]')).toBeNull()
    const ask = within(canvasElement).getByTestId('ask').getBoundingClientRect()
    const card = pop.querySelector('.card')!.getBoundingClientRect()
    await expect(card.top >= ask.bottom || card.bottom <= ask.top).toBe(true)
  }
}

/** A compact window (Slide Over, a phone): it rises from the bottom over the dimmed page, with Cancel. */
export const Compact: Story = {
  render: () =>
    asking(
      html`<ui-action-sheet
        data-testid="sheet"
        open
        compact
        anchor="cancel-form"
        heading="You have unsaved changes."
        .options=${unsaved}
      ></ui-action-sheet>`
    ),
  play: async ({ canvasElement }) => {
    const sheet = within(canvasElement).getByTestId('sheet')
    const dialog = surface(sheet) as HTMLDialogElement
    await expect(dialog.matches(':modal')).toBe(true)
    await waitFor(() => expect(focused(sheet)).toBe(choice(sheet, 'keep')))
    await expect(choice(sheet, 'cancel')).toBeTruthy()
  }
}

/** Several choices: the destructive one is still first, the rest follow in the order given. */
export const ManyChoices: Story = {
  render: () =>
    asking(
      html`<ui-action-sheet
        data-testid="sheet"
        open
        anchor="cancel-form"
        heading="This note has not been saved."
        .options=${[
          { value: 'save', label: 'Save Draft' },
          { value: 'share', label: 'Share Draft' },
          { value: 'delete', label: 'Delete Draft', destructive: true }
        ]}
      ></ui-action-sheet>`
    ),
  play: async ({ canvasElement }) => {
    const sheet = within(canvasElement).getByTestId('sheet')
    const order = [...sheet.shadowRoot!.querySelectorAll('ui-button')].map((b) => b.textContent)
    await expect(order).toEqual(['Delete Draft', 'Save Draft', 'Share Draft'])
  }
}

/** A heading that is long: it wraps, and nothing scrolls. */
export const LongHeading: Story = {
  render: () =>
    asking(
      html`<ui-action-sheet
        data-testid="sheet"
        open
        compact
        anchor="cancel-form"
        heading="The notebook Things-I-mean-to-read-one-day has changes that are not saved, and leaving now loses them."
        .options=${unsaved}
      ></ui-action-sheet>`
    )
}

/** Opened from a button: Escape is Cancel, the sheet closes and the focus goes back to the button. */
export const EscapeCancels: Story = {
  tags: ['play-only'],
  render: () =>
    asking(
      html`<ui-action-sheet
        data-testid="sheet"
        anchor="cancel-form"
        heading="You have unsaved changes."
        .options=${unsaved}
      ></ui-action-sheet>`
    ),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement)
    const sheet = canvas.getByTestId('sheet') as Sheet
    const ask = canvas.getByTestId('ask')
    const oncancel = fn()
    const onchoose = fn()
    sheet.addEventListener('cancel', oncancel)
    sheet.addEventListener('choose', onchoose)
    ask.focus()
    await userEvent.keyboard('{Enter}')
    await waitFor(() => expect(focused(sheet)).toBe(choice(sheet, 'keep')))
    await userEvent.keyboard('{Escape}')
    await expect(oncancel).toHaveBeenCalledTimes(1)
    await expect(onchoose).not.toHaveBeenCalled()
    await expect(sheet.open).toBe(false)
    await waitFor(() => expect(ask.matches(':focus-within')).toBe(true))
  }
}

/** A choice closes the sheet and says which one it was. */
export const ChoosingSaysWhich: Story = {
  tags: ['play-only'],
  render: () =>
    asking(
      html`<ui-action-sheet
        data-testid="sheet"
        open
        anchor="cancel-form"
        heading="You have unsaved changes."
        .options=${unsaved}
      ></ui-action-sheet>`
    ),
  play: async ({ canvasElement }) => {
    const sheet = within(canvasElement).getByTestId('sheet') as Sheet
    const onchoose = fn()
    const oncancel = fn()
    sheet.addEventListener('choose', onchoose)
    sheet.addEventListener('cancel', oncancel)
    await waitFor(() => expect(focused(sheet)).toBe(choice(sheet, 'keep')))
    await userEvent.click(choice(sheet, 'discard'))
    await expect(onchoose).toHaveBeenCalledTimes(1)
    await expect(onchoose.mock.calls[0]![0].detail).toEqual({ value: 'discard' })
    await expect(oncancel).not.toHaveBeenCalled()
    await expect(sheet.open).toBe(false)
  }
}
