/**
 * Focus for Framework7's modals (sheets, the editor, alerts, action sheets, menus), which Framework7 opens and closes
 * but does not move focus for: while one is open the focus is inside it (Tab and Shift-Tab go round its controls), it
 * starts on its first field (else its first control), and when it closes the focus goes back to what opened it. Each
 * modal is told to assistive technology as a modal dialog.
 */

/** The part of a Framework7 modal this reads (`app.on('modalOpened', …)` hands one over). */
export interface ModalLike {
  el: HTMLElement
  type?: string
}
/** The part of the Framework7 app this listens to. */
export interface ModalEvents {
  on(event: 'modalOpen' | 'modalOpened' | 'modalClosed', fn: (modal: ModalLike) => void): unknown
  off(event: 'modalOpen' | 'modalOpened' | 'modalClosed', fn: (modal: ModalLike) => void): unknown
}

/** Framework7's alert and action sheet buttons, which are not buttons. */
const PRESSABLE = '.dialog-button, .actions-button'
/** Framework7's modals, by their classes. */
const MODALS = '.popup, .popover, .dialog, .actions-modal, .sheet-modal'
const FOCUSABLE =
  'a[href], button:not([disabled]), input:not([disabled]), textarea:not([disabled]), select:not([disabled]), [tabindex]:not([tabindex="-1"])'

/** The controls of `root` a person can reach with Tab, in order. */
export function focusables(root: HTMLElement): HTMLElement[] {
  return [...root.querySelectorAll<HTMLElement>(FOCUSABLE)].filter(
    (el) =>
      !el.closest('[aria-hidden="true"], .disabled, [inert]') &&
      el.getAttribute('aria-disabled') !== 'true' &&
      el.getClientRects().length > 0 &&
      !(el instanceof HTMLInputElement && el.type === 'radio' && !tabStop(el, root))
  )
}

/** A group of radio buttons is one Tab stop: its chosen one, else its first. */
function tabStop(radio: HTMLInputElement, root: HTMLElement): boolean {
  if (radio.checked || !radio.name) return true
  const group = [...root.querySelectorAll<HTMLInputElement>('input[type="radio"]')].filter((r) => r.name === radio.name)
  return !group.some((r) => r.checked) && group[0] === radio
}

/** Where focus starts in a modal: what asks for it, else the first field, else the first control. */
function firstOf(root: HTMLElement): HTMLElement | undefined {
  return (
    root.querySelector<HTMLElement>('[data-autofocus]') ??
    focusables(root).find((el) => el.matches('input, textarea')) ??
    focusables(root)[0]
  )
}

interface Open {
  modal: ModalLike
  returnTo: HTMLElement | null
}

export interface ModalFocus {
  /** The modal on top, if one is open. */
  top(): ModalLike | null
  stop(): void
}

/** Manage focus for every modal of `app` under `root`, with `fallback` taking focus when what opened a modal is gone. */
export function manageModalFocus(app: ModalEvents, doc: Document, fallback: () => HTMLElement | null): ModalFocus {
  const open: Open[] = []
  // where focus goes back to from each modal opened so far: a modal opened from inside another (a menu item that asks a
  // question) sends it back to what opened that one, which is still there when the menu is gone
  const returns = new WeakMap<HTMLElement, HTMLElement | null>()

  // as it starts to open: what opened it (focus is still there), and what it is to assistive technology
  const opening = (modal: ModalLike): void => {
    if (modal.type === 'toast' || !modal.el) return
    const el = modal.el
    // an alert's and an action sheet's buttons are spans and divs: made reachable and pressable from the keyboard
    for (const button of el.querySelectorAll<HTMLElement>(PRESSABLE)) {
      button.setAttribute('role', 'button')
      button.tabIndex = 0
    }
    if (!el.hasAttribute('role')) el.setAttribute('role', modal.type === 'dialog' ? 'alertdialog' : 'dialog')
    el.setAttribute('aria-modal', 'true')
    const title = el.querySelector<HTMLElement>('.dialog-title, .navbar .title, .actions-label')
    if (title && !el.hasAttribute('aria-label')) {
      title.id ||= `todos-modal-title-${Math.random().toString(36).slice(2)}`
      el.setAttribute('aria-labelledby', title.id)
    }
    const active = doc.activeElement instanceof HTMLElement && doc.activeElement !== doc.body ? doc.activeElement : null
    const owner = active?.closest<HTMLElement>(MODALS)
    const returnTo = owner && owner !== el && returns.has(owner) ? (returns.get(owner) ?? null) : active
    returns.set(el, returnTo)
    open.push({ modal, returnTo })
  }
  // once it is open: the focus goes in, unless it is closing already or another opened on top of it
  const opened = (modal: ModalLike): void => {
    if (open.at(-1)?.modal.el === modal.el) firstOf(modal.el)?.focus()
  }
  const closed = (modal: ModalLike): void => {
    const i = open.findIndex((o) => o.modal.el === modal.el)
    if (i < 0) return
    const [entry] = open.splice(i, 1)
    // another modal opened meanwhile keeps the focus
    if (open.length > i) return
    queueMicrotask(() => {
      // focus already went into another modal, or somewhere on purpose
      if (doc.activeElement && doc.activeElement !== doc.body && !doc.activeElement.closest(MODALS)) return
      const back = entry?.returnTo
      if (back?.isConnected && back.getClientRects().length > 0) back.focus()
      else fallback()?.focus()
    })
  }
  const onKey = (event: KeyboardEvent): void => {
    const top = open.at(-1)
    const target = event.target
    if ((event.key === 'Enter' || event.key === ' ') && target instanceof HTMLElement && target.matches(PRESSABLE)) {
      event.preventDefault()
      target.click()
      return
    }
    if (event.key !== 'Tab' || !top) return
    const items = focusables(top.modal.el)
    if (items.length === 0) {
      event.preventDefault()
      return
    }
    const first = items[0]!
    const last = items[items.length - 1]!
    const inside = doc.activeElement instanceof HTMLElement && top.modal.el.contains(doc.activeElement)
    if (event.shiftKey && (doc.activeElement === first || !inside)) {
      event.preventDefault()
      last.focus()
    } else if (!event.shiftKey && (doc.activeElement === last || !inside)) {
      event.preventDefault()
      first.focus()
    }
  }

  app.on('modalOpen', opening)
  app.on('modalOpened', opened)
  app.on('modalClosed', closed)
  doc.addEventListener('keydown', onKey, true)
  return {
    top: () => open.at(-1)?.modal ?? null,
    stop: () => {
      app.off('modalOpen', opening)
      app.off('modalOpened', opened)
      app.off('modalClosed', closed)
      doc.removeEventListener('keydown', onKey, true)
    }
  }
}
