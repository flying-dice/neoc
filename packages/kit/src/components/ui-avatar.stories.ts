import type { Meta, StoryObj } from '@storybook/web-components-vite'
import { html } from 'lit'
import { expect } from 'storybook/test'
import './ui-avatar'

/** A picture a member can have: a sun over the sea, 24 pixels across. */
const PICTURE =
  'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAABgAAAAYCAIAAABvFaqvAAAARUlEQVR42mOIOvGLKohh1CDqGPT/DANFBgH1YyKSDcJqCh6zhopBeEzBZdaICyNy0hFD1X+CCKifsDJiDCIKjRo0kg0CANYoHLfSsIESAAAAAElFTkSuQmCC'

const TINTS = [
  'blue',
  'red',
  'green',
  'orange',
  'yellow',
  'purple',
  'pink',
  'indigo',
  'teal',
  'mint',
  'cyan',
  'brown'
]

/** The box inside an avatar: the picture, or the colour with the initials or the icon. */
const box = (avatar: Element): HTMLElement =>
  avatar.shadowRoot!.querySelector<HTMLElement>('[part=avatar]')!

const meta: Meta = {
  title: 'Display/Avatar',
  component: 'ui-avatar',
  tags: ['autodocs'],
  args: { name: 'Ada Lovelace', avatar: '', agent: false, size: 44 },
  render: (a) =>
    html`<ui-avatar
      data-testid="avatar"
      name=${a.name}
      avatar=${a.avatar}
      ?agent=${a.agent}
      size=${a.size}
    ></ui-avatar>`
}
export default meta
type Story = StoryObj

/** A person without a picture: their initials on the colour their name picks. */
export const Initials: Story = {
  play: async ({ canvasElement }) => {
    const avatar = canvasElement.querySelector('ui-avatar')!
    await expect(box(avatar)).toHaveAttribute('aria-label', 'Ada Lovelace')
    await expect(box(avatar)).toHaveAttribute('data-initials', 'AL')
    await expect(getComputedStyle(box(avatar)).borderRadius).toBe('50%')
  }
}

/** A person with a picture. */
export const Picture: Story = { args: { name: 'Grace Hopper', avatar: PICTURE } }

/** An agent: a rounded square, never a circle, so it is not taken for a person. */
export const Agent: Story = {
  args: { name: 'Coder', avatar: 'sparkles', agent: true },
  play: async ({ canvasElement }) => {
    const avatar = canvasElement.querySelector('ui-avatar')!
    await expect(getComputedStyle(box(avatar)).borderRadius).not.toBe('50%')
    await expect(box(avatar).querySelector('ui-icon')).toHaveAttribute('name', 'sparkles')
  }
}

/** People and agents side by side, in each form: a picture, an icon, a colour of their own, and none. */
export const PeopleAndAgents: Story = {
  parameters: { controls: { disable: true } },
  render: () =>
    html`<div style="display:flex;flex-wrap:wrap;align-items:center;gap:12px">
      <ui-avatar name="Ada Lovelace" size="44"></ui-avatar>
      <ui-avatar name="Grace Hopper" avatar=${PICTURE} size="44"></ui-avatar>
      <ui-avatar name="Linus" avatar="#ffd60a" size="44"></ui-avatar>
      <ui-avatar name="Coder" avatar="sparkles" agent size="44"></ui-avatar>
      <ui-avatar name="Writer" avatar=${PICTURE} agent size="44"></ui-avatar>
      <ui-avatar name="Scripted agent" avatar="indigo" agent size="44"></ui-avatar>
    </div>`
}

/** Every palette colour behind initials: they read on each, in light and dark. */
export const EveryColour: Story = {
  parameters: { controls: { disable: true } },
  render: () =>
    html`<div style="display:flex;flex-wrap:wrap;gap:10px;max-width:420px">
      ${TINTS.map((tint) => html`<ui-avatar name="${tint} member" avatar=${tint} size="36"></ui-avatar>`)}
    </div>`
}

/** What is not a picture, an icon or a colour is not drawn as one: the initials are shown instead. */
export const NotAPicture: Story = {
  args: { name: 'Mallory', avatar: 'https://example.com/tracker.png' },
  play: async ({ canvasElement }) => {
    const avatar = canvasElement.querySelector('ui-avatar')!
    await expect(avatar.shadowRoot!.querySelector('img')).toBeNull()
    await expect(box(avatar)).toHaveAttribute('data-initials', 'M')
  }
}

/** The sizes a page uses. */
export const Sizes: Story = {
  parameters: { controls: { disable: true } },
  render: () =>
    html`<div style="display:flex;align-items:center;gap:12px">
      ${[24, 32, 44, 64].map(
        (size) =>
          html`<ui-avatar name="Ada Lovelace" size=${size}></ui-avatar
            ><ui-avatar name="Coder" agent size=${size}></ui-avatar>`
      )}
    </div>`
}
