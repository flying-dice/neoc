import type { Meta, StoryObj } from '@storybook/web-components-vite'
import { html } from 'lit'
import { expect, fn, userEvent, within } from 'storybook/test'
import { expectHitArea } from '../story-support'
import './ui-date-field'
import './ui-list'
import './ui-row'
import './ui-section'

const meta: Meta = {
  title: 'Controls/Date field',
  component: 'ui-date-field',
  tags: ['autodocs'],
  parameters: { controls: { disable: true } }
}
export default meta
type Story = StoryObj

type DateField = HTMLElement & { value: string; updateComplete: Promise<unknown> }
const input = (field: HTMLElement): HTMLInputElement => field.shadowRoot!.querySelector('input')!
const capsule = (field: HTMLElement): HTMLElement =>
  field.shadowRoot!.querySelector<HTMLElement>('.capsule')!

export const States: Story = {
  render: () =>
    html`<div style="display:grid;gap:12px;width:320px;justify-items:start">
      <ui-date-field data-testid="date-empty" label="Due date"></ui-date-field>
      <ui-date-field data-testid="date-filled" label="Due date" value="2026-11-28"></ui-date-field>
      <ui-date-field
        data-testid="date-range"
        label="Due date"
        value="2026-11-28"
        min="2026-11-01"
        max="2026-12-31"
      ></ui-date-field>
      <ui-date-field
        data-testid="date-disabled"
        label="Due date"
        value="2026-11-28"
        disabled
      ></ui-date-field>
    </div>`,
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement)
    // an empty field says so; a filled one shows the day, and the input under it holds the ISO date
    await expect(capsule(canvas.getByTestId('date-empty')).textContent).toContain('No Date')
    await expect(input(canvas.getByTestId('date-filled')).value).toBe('2026-11-28')
    await expect(input(canvas.getByTestId('date-range')).min).toBe('2026-11-01')
    await expect(input(canvas.getByTestId('date-disabled')).disabled).toBe(true)
    // the capsule is drawn 34 pt high inside the 44 pt hit area the field owns
    const filled = canvas.getByTestId('date-filled')
    await expect(filled.getBoundingClientRect().height).toBe(44)
    await expect(capsule(filled).getBoundingClientRect().height).toBe(34)
    await expectHitArea(filled)
  }
}

/** A row of a form: the capsule starts where a text field's text would, after the label. */
export const InARow: Story = {
  render: () =>
    html`<div style="width:420px">
      <ui-list label="Reminder">
        <ui-section header="Reminder">
          <ui-row
            ><span style="min-width:90px">Date</span
            ><ui-date-field
              data-testid="row-date"
              variant="bare"
              label="Date"
              value="2026-11-28"
            ></ui-date-field
          ></ui-row>
          <ui-row
            ><span style="min-width:90px">Until</span
            ><ui-date-field data-testid="row-empty" variant="bare" label="Until"></ui-date-field
          ></ui-row>
        </ui-section>
      </ui-list>
    </div>`
}

/** The date arrives as an ISO date in the form's data, by typing as by the chooser. */
export const Typing: Story = {
  tags: ['play-only'],
  render: () =>
    html`<form data-testid="form" style="width:320px" @submit=${(e: Event) => e.preventDefault()}>
      <ui-date-field data-testid="typed" name="due" label="Due date"></ui-date-field>
    </form>`,
  play: async ({ canvasElement }) => {
    const field = within(canvasElement).getByTestId('typed') as DateField
    const onchange = fn()
    field.addEventListener('change', onchange)
    // the input is the control: its day, month and year segments take typed digits (the order is the locale's)
    const el = input(field)
    el.value = '2026-11-28'
    el.dispatchEvent(new Event('input', { bubbles: true, composed: true }))
    await field.updateComplete
    await expect(field.value).toBe('2026-11-28')
    await expect(
      new FormData(canvasElement.querySelector('form') as HTMLFormElement).get('due')
    ).toBe('2026-11-28')
    await expect(capsule(field).textContent).toMatch(/2026/)
    await userEvent.tab()
    el.dispatchEvent(new Event('change', { bubbles: true }))
    await expect(onchange).toHaveBeenCalled()
  }
}
