import { LitElement, css, html, nothing, type TemplateResult } from 'lit'
import { ifDefined } from 'lit/directives/if-defined.js'
import { repeat } from 'lit/directives/repeat.js'
import { define } from '../define'
import { base } from '../styles'
import './ui-button'
import type { UiButton } from './ui-button'

/** A window narrower than this is compact (Slide Over, a phone): modals.md, MODAL-15 and MODAL-21. */
const COMPACT = '(max-width: 699.98px)'
/** The room the popover's arrow takes between it and the control it points at. */
const ARROW = 10
/** The gap kept between the popover and the window's edge. */
const EDGE = 8

/**
 * The choices about something the person just started (UIAlertController's action sheet), above all "you have unsaved
 * changes": `Discard Changes` and `Keep Editing`. It is not an alert (nothing went wrong) and not a menu (the person
 * was not asked to pick from a list).
 *
 * In a regular-width window it is a popover pointing at the control that opened it (`anchor`), with no Cancel: a click
 * outside it, or Escape, cancels. The page behind is not dimmed. In a compact window (under 700 px: Slide Over, a
 * phone) it rises from the bottom of the window, dims what is behind it and has a Cancel of its own. `compact` forces
 * that form.
 *
 * The destructive choice is red and first; the others follow in the order given. Focus goes to the first choice that
 * is not destructive (so a stray Return deletes nothing), Tab and the arrow keys stay inside the sheet, and when it
 * closes the focus goes back to what had it when the sheet opened (a field the person pressed Escape in, the control they pressed), or to the anchor when that is gone. Escape is Cancel.
 *
 * A choice closes the sheet (`open` becomes false, the focus goes back) and then raises `choose`. The choices have the
 * test ids `<data-testid of the sheet>-<value>`, and the compact Cancel `<data-testid of the sheet>-cancel`.
 *
 * @tag ui-action-sheet
 * @fires {CustomEvent<{ value: string }>} choose - The person chose an answer; `value` is its `value`. The sheet has closed. It does not bubble.
 * @fires {Event} cancel - Cancel, Escape, a click outside, or the sheet's window going out of sight. The sheet has closed. It does not bubble.
 * @csspart choice - A choice's button.
 * @csspart cancel - The compact form's Cancel button.
 */
export class UiActionSheet extends LitElement {
  static properties = {
    /** Shows the sheet. */
    open: { type: Boolean, reflect: true },
    /** What the choices are about, above them (`You have unsaved changes.`). It also names the sheet for a screen reader. */
    heading: { type: String },
    /** The choices: `[{ value, label, destructive? }]`. A JSON attribute works too. The destructive ones are shown first. */
    options: { type: Array },
    /** The control the popover points at: the element, or the `id` of one in the same document or shadow root. */
    anchor: { attribute: 'anchor' },
    /** Always the bottom form, as in a compact window, whatever the window's width. */
    compact: { type: Boolean, reflect: true },
    /** The word on the compact form's Cancel button (default `Cancel`). */
    cancelLabel: { type: String, attribute: 'cancel-label' },
    /** The test id; the choices' are this followed by `-<value>`, and the compact Cancel's by `-cancel`. */
    testid: { type: String, attribute: 'data-testid' }
  }
  declare open: boolean
  declare heading: string
  declare options: { value: string; label: string; destructive?: boolean }[]
  declare anchor: Element | string | null
  declare compact: boolean
  declare cancelLabel: string
  declare testid: string | null

  static styles = [
    base,
    css`
      /* the sheet is in the top layer: the element itself takes no room where it is written */
      :host {
        display: contents;
      }

      /* the thick material, with a half-opaque layer of the tertiary background over it (the elevated one in light, a step
         lighter than the window in dark, where the window is --bg-elevated itself), so that the red choice keeps 4.5:1
         over whatever is behind (the dimmed page of the compact form too) and a popover stands off a dark window */
      :host {
        --sheet-material: linear-gradient(
            color-mix(in srgb, var(--bg-tertiary) 50%, transparent),
            color-mix(in srgb, var(--bg-tertiary) 50%, transparent)
          )
          var(--material-thick);
      }
      .card {
        border-radius: var(--radius-lg);
        background: var(--sheet-material);
        backdrop-filter: var(--material-blur);
        color: var(--label);
        overflow: hidden;
      }
      .title {
        margin: 0;
        padding: 12px 16px 10px;
        font: var(--type-footnote);
        letter-spacing: var(--tracking-footnote);
        font-weight: 600;
        text-align: center;
        color: var(--label-secondary);
        overflow-wrap: anywhere;
        border-bottom: var(--hairline) solid var(--separator);
      }
      /* every choice is a 44 pt row of Body text, with a hairline between them (as the shell's menu draws it) */
      ui-button {
        display: flex;
        width: 100%;
        /* a row is as high as its text: not the card's height, which a grid cell would give a button that fills it */
        height: auto;
      }
      ui-button::part(button) {
        border-radius: 0;
        font-weight: 400;
        min-height: 44px;
        padding-inline: 16px;
        outline-offset: -3px;
      }
      ui-button + ui-button {
        border-top: var(--hairline) solid var(--separator);
      }
      ui-button.cancel::part(button) {
        font-weight: 600;
      }
      /* the card's own corners round the first and last choice, so that the ring drawn inside it follows the curve and is
         not cut by it (A11Y-11); under a title the first choice has square corners */
      .card > ui-button:first-child::part(button) {
        border-start-start-radius: var(--radius-lg);
        border-start-end-radius: var(--radius-lg);
      }
      .card > ui-button:last-child::part(button) {
        border-end-start-radius: var(--radius-lg);
        border-end-end-radius: var(--radius-lg);
      }

      /* the regular form: a popover in the top layer, placed by script next to its anchor */
      .pop {
        position: fixed;
        inset: auto;
        margin: 0;
        border: 0;
        padding: 0;
        width: max-content;
        min-width: 220px;
        max-width: calc(100vw - 2 * ${EDGE}px);
        background: transparent;
        color: inherit;
        overflow: visible;
        animation: pop var(--duration-fast) var(--ease-ios);
      }
      .pop[data-side='below'] {
        padding-top: ${ARROW}px;
        transform-origin: var(--arrow-x, 50%) 0;
      }
      .pop[data-side='above'] {
        padding-bottom: ${ARROW}px;
        transform-origin: var(--arrow-x, 50%) 100%;
      }
      .pop .card {
        /* a hairline round the card: dark in light, light in dark, where the shadow alone does not set it off the window */
        box-shadow:
          0 0 0 0.5px light-dark(rgb(0 0 0 / 0.1), rgb(255 255 255 / 0.2)),
          var(--shadow-popover);
      }
      .arrow {
        position: absolute;
        left: var(--arrow-x, 50%);
        width: 20px;
        height: ${ARROW}px;
        translate: -50% 0;
        background: var(--sheet-material);
        backdrop-filter: var(--material-blur);
      }
      .pop[data-side='below'] .arrow {
        top: 0;
        clip-path: polygon(50% 0, 100% 100%, 0 100%);
      }
      .pop[data-side='above'] .arrow {
        bottom: 0;
        clip-path: polygon(0 0, 100% 0, 50% 100%);
      }
      .pop[data-side='none'] .arrow {
        display: none;
      }
      @keyframes pop {
        from {
          opacity: 0;
          scale: 0.92;
        }
      }

      /* the compact form: rises from the bottom of the window over the dimmed page, Cancel in a card of its own */
      dialog {
        position: fixed;
        inset: auto 0 0 0;
        margin: 0;
        width: 100%;
        max-width: none;
        max-height: none;
        border: 0;
        padding: 0 ${EDGE}px max(${EDGE}px, env(safe-area-inset-bottom));
        background: transparent;
        color: var(--label);
        overflow: visible;
      }
      dialog::backdrop {
        background: var(--dimming);
      }
      .stack {
        display: grid;
        gap: ${EDGE}px;
        width: min(100%, 480px);
        margin-inline: auto;
      }
      dialog[open] .stack {
        animation: rise var(--duration) var(--ease-ios);
      }
      @keyframes rise {
        from {
          transform: translateY(calc(100% + 16px));
        }
      }
    `
  ]

  constructor() {
    super()
    this.open = false
    this.heading = ''
    this.options = []
    this.anchor = null
    this.compact = false
    this.cancelLabel = 'Cancel'
    this.testid = null
  }

  /** What had the focus when the sheet opened: where it goes back when there is no anchor. */
  private opener: Element | null = null
  /** Whether the sheet has been shown since it was last closed (a change of form while open is not a new opening). */
  private shown = false
  private readonly mq = window.matchMedia(COMPACT)
  /** Watches that the open sheet is still drawn. */
  private drawn: ResizeObserver | undefined
  private swallowing: (() => void) | undefined

  /** The choices as given (a string an app passed is data, not a list), the destructive ones first. */
  private get choices(): { value: string; label: string; destructive: boolean }[] {
    const list = Array.isArray(this.options) ? this.options : []
    const all = list
      .filter((o) => o && typeof o.value === 'string' && typeof o.label === 'string')
      .map((o) => ({ value: o.value, label: o.label, destructive: !!o.destructive }))
    return [...all.filter((o) => o.destructive), ...all.filter((o) => !o.destructive)]
  }

  private get isCompact(): boolean {
    return this.compact || this.mq.matches
  }

  private get anchorElement(): HTMLElement | null {
    const a = this.anchor
    if (a instanceof HTMLElement) return a
    if (typeof a !== 'string' || !a) return null
    const root = this.getRootNode() as Document | ShadowRoot
    return root.getElementById?.(a) ?? null
  }

  /** The popover or the dialog, whichever this form draws. */
  private get surface(): HTMLElement | null {
    return this.renderRoot.querySelector<HTMLElement>('.pop, dialog')
  }

  private static isShown(surface: HTMLElement): boolean {
    return surface instanceof HTMLDialogElement ? surface.open : surface.matches(':popover-open')
  }

  /** The element with the focus, through every shadow root on the way to it. */
  private static focused(): Element | null {
    let at = document.activeElement
    while (at?.shadowRoot?.activeElement) at = at.shadowRoot.activeElement
    return at
  }

  private buttons(): UiButton[] {
    return Array.from(this.renderRoot.querySelectorAll<UiButton>('ui-button'))
  }

  connectedCallback(): void {
    super.connectedCallback()
    this.mq.addEventListener('change', this.onWindow)
    // moved while open: it is shown again once it is in a document again
    if (this.hasUpdated) this.sync()
  }

  disconnectedCallback(): void {
    super.disconnectedCallback()
    this.mq.removeEventListener('change', this.onWindow)
    const surface = this.surface
    if (!this.shown || !surface) return
    // taken out of the page while open: it is closed, and the focus goes back, as no dialog gives it back from there
    this.dismiss(surface)
    this.restoreFocus()
  }

  private onWindow = (): void => this.requestUpdate()

  protected updated(): void {
    this.sync()
  }

  /** Brings the surface in step with `open`, and with the form the window calls for. */
  private sync(): void {
    const surface = this.surface
    if (!surface || !this.isConnected) return
    const shown = UiActionSheet.isShown(surface)
    if (this.open && !shown) this.present(surface)
    else if (!this.open && shown) this.dismiss(surface)
    else if (this.open && shown) this.place(surface)
  }

  private present(surface: HTMLElement): void {
    if (!this.shown) {
      this.opener = UiActionSheet.focused()
      this.shown = true
      window.addEventListener('keydown', this.onWindowKeydown, true)
      document.addEventListener('pointerdown', this.onOutside, true)
      window.addEventListener('resize', this.onResize)
      window.addEventListener('scroll', this.onResize, true)
    }
    if (surface instanceof HTMLDialogElement) surface.showModal()
    else {
      surface.showPopover()
      this.place(surface)
    }
    this.drawn?.disconnect()
    this.drawn = new ResizeObserver(() => {
      if (this.open && UiActionSheet.isShown(surface) && surface.getClientRects().length === 0)
        this.answer(null)
    })
    this.drawn.observe(surface)
    // at once, so that a key pressed next goes where the focus is seen to be; buttons that are not drawn yet wait
    const first = this.renderRoot.querySelector<UiButton>('ui-button.first')
    if (!first) return
    if (first.hasUpdated) first.focus()
    else
      void first.updateComplete.then(() => {
        if (this.open && UiActionSheet.isShown(surface)) first.focus()
      })
  }

  private dismiss(surface: HTMLElement): void {
    this.drawn?.disconnect()
    window.removeEventListener('keydown', this.onWindowKeydown, true)
    document.removeEventListener('pointerdown', this.onOutside, true)
    window.removeEventListener('resize', this.onResize)
    window.removeEventListener('scroll', this.onResize, true)
    this.shown = false
    if (!UiActionSheet.isShown(surface)) return
    if (surface instanceof HTMLDialogElement) surface.close()
    else surface.hidePopover()
  }

  /** Puts the popover next to its anchor: below it, or above where there is no room, with the arrow on the anchor. */
  private place(surface: HTMLElement): void {
    if (surface instanceof HTMLDialogElement) return
    const root = document.documentElement
    const vw = root.clientWidth
    const vh = root.clientHeight
    const w = surface.offsetWidth
    const h = surface.offsetHeight
    const anchor = this.anchorElement
    const a = anchor?.getBoundingClientRect()
    if (!a || (a.width === 0 && a.height === 0)) {
      // nothing to point at: centred in the window, without an arrow
      surface.dataset.side = 'none'
      surface.style.left = `${Math.max(EDGE, (vw - w) / 2)}px`
      surface.style.top = `${Math.max(EDGE, (vh - h) / 3)}px`
      surface.style.removeProperty('--arrow-x')
      return
    }
    const below = a.bottom + h <= vh - EDGE || a.top - h < EDGE
    surface.dataset.side = below ? 'below' : 'above'
    const left = Math.min(
      Math.max(EDGE, a.left + a.width / 2 - w / 2),
      Math.max(EDGE, vw - w - EDGE)
    )
    const top = below ? a.bottom : a.top - h
    surface.style.left = `${left}px`
    surface.style.top = `${Math.max(EDGE, top)}px`
    // the arrow stays on the card's straight edge, clear of its rounded corners
    const x = Math.min(Math.max(a.left + a.width / 2 - left, 24), Math.max(24, w - 24))
    surface.style.setProperty('--arrow-x', `${x}px`)
  }

  private onResize = (): void => {
    const surface = this.surface
    if (this.open && surface) this.place(surface)
  }

  /**
   * Where the focus goes when the sheet closes: where it was before the sheet opened (a field the person pressed
   * Escape in, the control they pressed), when that is still there; else the anchor.
   */
  private restoreFocus(): void {
    for (const target of [this.opener, this.anchorElement]) {
      if (!(target instanceof HTMLElement) || !target.isConnected || target === document.body)
        continue
      target.focus()
      const now = document.activeElement
      if (now && now !== document.body && now !== this) return
    }
  }

  /** Closes the sheet, puts the focus back, and then tells who is listening which way it was answered. */
  private answer(value: string | null): void {
    if (!this.open) return
    this.open = false
    const surface = this.surface
    if (surface) this.dismiss(surface)
    this.restoreFocus()
    // heard on the sheet only: an answer is not for an ancestor (a dialog around it would take a bubbling `cancel` for
    // its own)
    this.dispatchEvent(
      value === null ? new Event('cancel') : new CustomEvent('choose', { detail: { value } })
    )
  }

  /**
   * A press outside the popover cancels it, and the click that ends the press does nothing: the person tapped to put
   * the popover away, not to press what is under it (the anchor included, which would open it again).
   */
  private onOutside = (e: Event): void => {
    const surface = this.surface
    if (!surface || surface instanceof HTMLDialogElement || e.composedPath().includes(surface))
      return
    this.swallowing?.()
    const stop = (click: Event): void => {
      click.stopPropagation()
      click.preventDefault()
      end()
    }
    const end = (): void => {
      window.removeEventListener('click', stop, true)
      window.removeEventListener('pointerdown', end, true)
      this.swallowing = undefined
    }
    window.addEventListener('click', stop, true)
    // a press that never becomes a click (a drag) must not swallow the next click
    window.addEventListener('pointerdown', end, true)
    this.swallowing = end
    this.answer(null)
  }

  /** Escape is Cancel, wherever the focus is; and Tab and the arrows move between the choices and never leave them. */
  private onWindowKeydown = (e: KeyboardEvent): void => {
    if (e.key === 'Escape') {
      e.preventDefault()
      e.stopPropagation()
      this.answer(null)
      return
    }
    const forward = e.key === 'ArrowDown' || (e.key === 'Tab' && !e.shiftKey)
    const backward = e.key === 'ArrowUp' || (e.key === 'Tab' && e.shiftKey)
    if (!forward && !backward) return
    const buttons = this.buttons()
    if (buttons.length === 0) return
    e.preventDefault()
    const at = buttons.findIndex((b) => b === (this.renderRoot as ShadowRoot).activeElement)
    const next = forward ? (at + 1) % buttons.length : (at - 1 + buttons.length) % buttons.length
    buttons[at === -1 ? (forward ? 0 : buttons.length - 1) : next]?.focus()
  }

  /** The browser asks to close the modal form (a back gesture): that is Cancel. */
  private onDialogCancel = (e: Event): void => {
    e.preventDefault()
    this.answer(null)
  }

  /** A click on the dialog's own box is a click beside the choices, on the dimmed page: Cancel. */
  private onDialogClick = (e: Event): void => {
    if (e.target === e.currentTarget) this.answer(null)
  }

  private choiceButtons(
    choices: { value: string; label: string; destructive: boolean }[]
  ): TemplateResult {
    const first = choices.find((c) => !c.destructive) ?? choices[0]
    return html`${repeat(
      choices,
      (c) => c.value,
      (c) =>
        html`<ui-button
          part="choice"
          class=${c === first ? 'first' : ''}
          data-testid=${ifDefined(this.testid ? `${this.testid}-${c.value}` : undefined)}
          variant="plain"
          size="fill"
          ?destructive=${c.destructive}
          @click=${() => this.answer(c.value)}
          >${c.label}</ui-button
        >`
    )}`
  }

  render(): TemplateResult {
    const choices = this.choices
    const name = this.heading || 'Choose an action'
    const title = this.heading ? html`<p class="title" id="heading">${this.heading}</p>` : nothing
    if (this.isCompact)
      return html`<dialog
        aria-label=${name}
        @cancel=${this.onDialogCancel}
        @click=${this.onDialogClick}
      >
        <div class="stack">
          <div class="card">${title}${this.choiceButtons(choices)}</div>
          <div class="card">
            <ui-button
              part="cancel"
              class="cancel"
              data-testid=${ifDefined(this.testid ? `${this.testid}-cancel` : undefined)}
              variant="plain"
              size="fill"
              @click=${() => this.answer(null)}
              >${this.cancelLabel}</ui-button
            >
          </div>
        </div>
      </dialog>`
    return html`<div class="pop" popover="manual" role="dialog" aria-label=${name}>
      <div class="arrow"></div>
      <div class="card">${title}${this.choiceButtons(choices)}</div>
    </div>`
  }
}

define('ui-action-sheet', UiActionSheet)
declare global {
  interface HTMLElementTagNameMap {
    'ui-action-sheet': UiActionSheet
  }
}
