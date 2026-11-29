import { LitElement, css, html, nothing, type TemplateResult } from 'lit'
import { styleMap } from 'lit/directives/style-map.js'
import { avatarLook } from 'kit:avatar'
import { define } from '../define'
import { base } from '../styles'
import './ui-icon'

/**
 * A member of the host (a person or an agent) as a picture: their own, or else an icon or their initials on a colour,
 * the same as the shell draws them. A person is a circle and an agent (`agent`) a rounded square, so an agent is never
 * taken for a person.
 *
 * `avatar` is the member's avatar as `vos.members` gives it: a picture (a PNG, JPEG or WebP `data:` URL), an icon name
 * or a colour (a palette token or a `#rrggbb`). Without one, the initials of `name` are drawn on a palette colour the
 * name picks, always the same for it, in black or white, whichever reads on it. Anything else is not drawn: no app text
 * is ever loaded as a picture from elsewhere, or read as markup. The avatar is an image named by `name`.
 *
 * @tag ui-avatar
 * @csspart avatar - The avatar's box: the picture, or the colour with the initials or the icon.
 */
export class UiAvatar extends LitElement {
  static properties = {
    /** The member's name: the initials, the colour behind them, and what a screen reader says. */
    name: { type: String },
    /** The member's avatar: a picture's `data:` URL, an icon name or a colour; empty for none. */
    avatar: { type: String },
    /** An agent: a rounded square instead of a circle. */
    agent: { type: Boolean, reflect: true },
    /** Width and height in px. */
    size: { type: Number }
  }
  declare name: string
  declare avatar: string
  declare agent: boolean
  declare size: number

  static styles = [
    base,
    css`
      :host {
        display: inline-flex;
        flex: none;
        vertical-align: middle;
      }
      .avatar {
        display: grid;
        place-items: center;
        width: var(--size);
        height: var(--size);
        border-radius: 50%;
        overflow: hidden;
        object-fit: cover;
        background: var(--fill);
        color: var(--ink);
        font: 600 calc(var(--size) * 0.4) / 1 var(--font-text);
        letter-spacing: 0;
        user-select: none;
      }
      :host([agent]) .avatar {
        border-radius: calc(var(--size) * 0.24);
      }
      .avatar[data-initials]::before {
        content: attr(data-initials);
      }
    `
  ]

  constructor() {
    super()
    this.name = ''
    this.avatar = ''
    this.agent = false
    this.size = 32
  }

  render(): TemplateResult {
    const look = avatarLook(this.name, this.avatar)
    const size = `${Math.max(0, Number(this.size) || 0)}px`
    if (look.kind === 'picture') {
      return html`<img
        class="avatar"
        part="avatar"
        src=${look.src}
        alt=${this.name}
        width=${this.size}
        height=${this.size}
        style=${styleMap({ '--size': size })}
      />`
    }
    // the fill and the ink are made by avatarLook from a palette token or a hex, never from the app's text as it is
    const style = styleMap({ '--size': size, '--fill': look.fill, '--ink': look.ink })
    // the initials are drawn, not written (`data-initials`): the avatar is a picture named by `name`, with no text of
    // its own, so a screen reader says the name and not the letters, and a row that names the member says it once
    return html`<span
      class="avatar"
      part="avatar"
      role="img"
      aria-label=${this.name}
      data-initials=${look.kind === 'initials' ? look.initials : nothing}
      style=${style}
      >${
        look.kind === 'icon'
          ? html`<ui-icon
              name=${look.icon}
              size=${Math.round(this.size * 0.55)}
              weight="2.2"
            ></ui-icon>`
          : nothing
      }</span
    >`
  }
}

define('ui-avatar', UiAvatar)
declare global {
  interface HTMLElementTagNameMap {
    'ui-avatar': UiAvatar
  }
}
