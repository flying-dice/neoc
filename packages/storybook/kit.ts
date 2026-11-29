/**
 * What a story needs to reach inside a kit element. The testing library's queries stop at a shadow root, so a story
 * that answers a `ui-alert`, reads what it asks, or types into a field asks here for the element inside.
 */

const inside = <T extends HTMLElement>(host: HTMLElement, selector: string, what: string): T => {
  const found = host.shadowRoot?.querySelector<T>(selector)
  if (!found) throw new Error(`no ${what} inside <${host.localName}>`)
  return found
}

/** The dialog of a `ui-alert`: what it asks (its heading and message) is this element's text. */
export const alertDialog = (alert: HTMLElement): HTMLDialogElement =>
  inside(alert, 'dialog', 'dialog')

/** The textarea a `ui-text-area` wraps: what a story types into and reads the value of. */
export const textArea = (area: HTMLElement): HTMLTextAreaElement =>
  inside(area, 'textarea', 'textarea')

/** The select a `ui-picker` wraps: what a story chooses an option of. */
export const pickerSelect = (picker: HTMLElement): HTMLSelectElement =>
  inside(picker, 'select', 'select')

/** The button of a `ui-alert` that answers it: `cancel`, or `action` (the answer the alert was raised for). */
export function alertButton(alert: HTMLElement, answer: 'cancel' | 'action'): HTMLElement {
  return inside(alert, `[part=${answer}]`, `${answer} button`)
}

/** The box inside a `ui-avatar`: the `<img>` of a picture, or the colour with the initials or the icon. */
export const avatarBox = (avatar: HTMLElement): HTMLElement => inside(avatar, '[part=avatar]', 'avatar')

/**
 * The text an element reads as, a kit element's included: `toHaveTextContent` stops at a shadow root, so it misses the
 * name in a `ui-member`. A part a screen reader is not told (`aria-hidden`, such as the initials of an avatar beside a
 * name) is left out; the spaces are collapsed.
 */
export function readText(element: Element): string {
  const text = (node: Node): string => {
    if (node.nodeType === Node.TEXT_NODE) return node.textContent ?? ''
    if (node instanceof Element) {
      if (node.getAttribute('aria-hidden') === 'true' || node.localName === 'style') return ''
      if (node instanceof HTMLSlotElement) {
        const assigned = node.assignedNodes()
        return (assigned.length > 0 ? assigned : [...node.childNodes]).map(text).join('')
      }
      if (node.shadowRoot) return text(node.shadowRoot)
    }
    return [...node.childNodes].map(text).join('')
  }
  return text(element).replace(/\s+/g, ' ').trim()
}
