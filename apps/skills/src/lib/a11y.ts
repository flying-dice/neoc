/**
 * What Framework7's controls leave to the app for screen readers and the keyboard: the chosen row of a list told as
 * current, a name for a field that has only a placeholder, Space on a link that acts as a button, and text made safe
 * for the dialogs Framework7 builds from HTML strings.
 */

/** Keep `aria-current` on the link of each chosen row (`.item-selected`, Framework7's class) under `node`. */
export function markCurrent(node: HTMLElement): { destroy(): void } {
  const sync = (): void => {
    for (const link of node.querySelectorAll<HTMLElement>('a.item-link')) {
      const current = link.classList.contains('item-selected')
      if (current && link.getAttribute('aria-current') !== 'true') link.setAttribute('aria-current', 'true')
      else if (!current && link.hasAttribute('aria-current')) link.removeAttribute('aria-current')
    }
  }
  sync()
  const observer = new MutationObserver(sync)
  observer.observe(node, { subtree: true, childList: true, attributes: true, attributeFilter: ['class'] })
  return { destroy: () => observer.disconnect() }
}

/** Give the first field under `node` an accessible name (Framework7's search field has only its placeholder). */
export function labelField(node: HTMLElement, label: string): { update(label: string): void } {
  const apply = (text: string): void => node.querySelector('input, textarea')?.setAttribute('aria-label', text)
  apply(label)
  return { update: apply }
}

/** Space presses a link that acts as a button (`role="button"`), as it presses a button: Enter already does. */
export function pressWithSpace(node: HTMLElement): { destroy(): void } {
  const onKey = (event: KeyboardEvent): void => {
    const target = event.target
    if (event.key !== ' ' || !(target instanceof HTMLAnchorElement) || target.getAttribute('role') !== 'button') return
    event.preventDefault()
    target.click()
  }
  node.addEventListener('keydown', onKey)
  return { destroy: () => node.removeEventListener('keydown', onKey) }
}

/** Text as HTML that shows it as it is: Framework7's dialogs and toasts take HTML strings. */
export const escapeHtml = (text: string): string =>
  text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;').replace(/'/g, '&#39;')
