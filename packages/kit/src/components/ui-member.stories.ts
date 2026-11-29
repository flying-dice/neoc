import type { Meta, StoryObj } from '@storybook/web-components-vite'
import { html } from 'lit'
import { expect } from 'storybook/test'
import { UNKNOWN } from '../members'
import './ui-member'

/** What a member reads as: the name, with what a screen reader is told and what is shown after it. */
const said = (member: Element): string =>
  member.shadowRoot!.querySelector('[part=name]')!.textContent!

/** The tooltip: the name, and what the member is when it is not plain. */
const tooltip = (member: Element): string | null =>
  member.shadowRoot!.querySelector('[title]')!.getAttribute('title')

const meta: Meta = {
  title: 'Display/Member',
  component: 'ui-member',
  tags: ['autodocs'],
  args: { name: 'Ada Lovelace', avatar: 'indigo', agent: false, state: 'active', size: 18 },
  render: (a) =>
    html`<p
      style="margin:0;padding:12px;width:240px;background:var(--bg-grouped);color:var(--label);font:var(--type-subheadline)"
    >
      Changed by
      <ui-member
        name=${a.name}
        avatar=${a.avatar}
        ?agent=${a.agent}
        state=${a.state}
        size=${a.size}
      ></ui-member>
    </p>`
}
export default meta
type Story = StoryObj

/** A person: their avatar and their name, and nothing more. */
export const Person: Story = {
  play: async ({ canvasElement }) => {
    const member = canvasElement.querySelector('ui-member')!
    await expect(said(member)).toBe('Ada Lovelace')
    await expect(tooltip(member)).toBe('Ada Lovelace')
    // the name is the text: the avatar says nothing more to a screen reader
    await expect(member.shadowRoot!.querySelector('ui-avatar')).toHaveAttribute(
      'aria-hidden',
      'true'
    )
  }
}

/** An agent: its avatar is a rounded square, and a screen reader is told it is one. */
export const Agent: Story = {
  args: { name: 'Builder', avatar: 'sparkles', agent: true },
  play: async ({ canvasElement }) => {
    const member = canvasElement.querySelector('ui-member')!
    await expect(said(member)).toBe('Builder, an agent')
    await expect(tooltip(member)).toBe('Builder, an agent')
    await expect(member.shadowRoot!.querySelector('ui-avatar')).toHaveAttribute('agent')
  }
}

/** A person who can no longer sign in keeps their name, and it says so. */
export const NoLongerActive: Story = {
  args: { name: 'Linus Torvalds', avatar: '', state: 'deactivated' },
  play: async ({ canvasElement }) => {
    const member = canvasElement.querySelector('ui-member')!
    await expect(said(member)).toBe('Linus Torvalds (no longer active)')
    await expect(tooltip(member)).toBe('Linus Torvalds, no longer active')
  }
}

/** An id that names nobody now: an agent that was removed. */
export const NobodyNow: Story = {
  args: { name: UNKNOWN, avatar: 'person', state: 'unknown' },
  play: async ({ canvasElement }) => {
    const member = canvasElement.querySelector('ui-member')!
    await expect(said(member)).toBe('Unknown member')
    await expect(tooltip(member)).toBe('Unknown member')
  }
}

/** A long name in a narrow space is cut short; the tooltip has all of it. */
export const LongName: Story = {
  parameters: { controls: { disable: true } },
  render: () =>
    html`<p
      style="margin:0;padding:12px;width:160px;background:var(--bg-grouped);color:var(--label);font:var(--type-subheadline)"
    >
      <ui-member
        name="Augusta Ada King, Countess of Lovelace"
        avatar="indigo"
        state="deactivated"
      ></ui-member>
    </p>`,
  play: async ({ canvasElement }) => {
    const member = canvasElement.querySelector('ui-member')!
    await expect(member.getBoundingClientRect().width).toBeLessThanOrEqual(136)
    await expect(tooltip(member)).toBe('Augusta Ada King, Countess of Lovelace, no longer active')
  }
}

/** The sizes an app uses: beside a line of small type, and in a list. */
export const Sizes: Story = {
  parameters: { controls: { disable: true } },
  render: () =>
    html`<div style="display:grid;gap:12px;color:var(--label);font:var(--type-subheadline)">
      ${[16, 18, 24].map(
        (size) =>
          html`<span
            ><ui-member name="Ada Lovelace" avatar="indigo" size=${size}></ui-member> ·
            <ui-member name="Builder" avatar="sparkles" agent size=${size}></ui-member
          ></span>`
      )}
    </div>`
}
