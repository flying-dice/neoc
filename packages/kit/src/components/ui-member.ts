import { LitElement, css, html, nothing, type TemplateResult } from 'lit'
import { styleMap } from 'lit/directives/style-map.js'
import { define } from '../define'
import { described } from '../members'
import { base } from '../styles'
import './ui-avatar'

/**
 * A member of the host (a person or an agent) inline, as an app says who did something ("Changed by …"): their avatar
 * (`ui-avatar`: an agent's is a rounded square) and their name, which says so when they are no longer active. The name
 * is the text: a screen reader is told an agent is one, and the avatar says nothing more to it. A tooltip says it all.
 *
 * The attributes are a member as `@vos/kit/members` gives them (`Who`): for an id that names nobody now, its name is
 * `Unknown member` and its avatar `person`.
 *
 * @tag ui-member
 * @csspart name - The name, cut short with an ellipsis when there is no room for it.
 */
export class UiMember extends LitElement {
  static properties = {
    /** The member's name. */
    name: { type: String },
    /** The member's avatar as `ui-avatar` takes it: a picture's `data:` URL, an icon name or a colour; empty for none. */
    avatar: { type: String },
    /** An agent: its avatar is a rounded square, and a screen reader is told it is one. */
    agent: { type: Boolean, reflect: true },
    /** `active` (default); `deactivated`, who can no longer act, said after the name; or `unknown`, an id that names nobody now. */
    state: { type: String, reflect: true },
    /** The avatar's width and height in px. */
    size: { type: Number }
  }
  declare name: string
  declare avatar: string
  declare agent: boolean
  declare state: 'active' | 'deactivated' | 'unknown'
  declare size: number

  static styles = [
    base,
    css`
      :host {
        display: inline-flex;
        min-width: 0;
        max-width: 100%;
        vertical-align: middle;
      }
      .member {
        display: inline-flex;
        align-items: center;
        /* 6px beside a small avatar, a third of a larger one */
        gap: max(6px, calc(var(--size) / 3));
        min-width: 0;
        max-width: 100%;
      }
      .name {
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
      }
      /* read, not shown: the avatar's shape shows it */
      .unseen {
        position: absolute;
        width: 1px;
        height: 1px;
        overflow: hidden;
        clip-path: inset(50%);
        white-space: nowrap;
      }
    `
  ]

  constructor() {
    super()
    this.name = ''
    this.avatar = ''
    this.agent = false
    this.state = 'active'
    this.size = 18
  }

  render(): TemplateResult {
    const size = Math.max(0, Number(this.size) || 0)
    const who = { name: this.name, agent: this.agent, state: this.state }
    // the name is the text: the avatar beside it says nothing more to a screen reader, which is told an agent is one
    return html`<span
      class="member"
      title=${described(who)}
      style=${styleMap({ '--size': `${size}px` })}
      ><ui-avatar
        name=${this.name}
        avatar=${this.avatar}
        ?agent=${this.agent}
        size=${size}
        aria-hidden="true"
      ></ui-avatar
      ><span class="name" part="name"
        >${this.name}${this.agent ? html`<span class="unseen">, an agent</span>` : nothing}${
          this.state === 'deactivated' ? ' (no longer active)' : nothing
        }</span
      ></span
    >`
  }
}

define('ui-member', UiMember)
declare global {
  interface HTMLElementTagNameMap {
    'ui-member': UiMember
  }
}
