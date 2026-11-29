type Focusable = HTMLElement & { focusRow?: () => void; updateComplete?: Promise<unknown> }

/**
 * Put the keyboard focus on a kit element or a native one. A kit control keeps the part that takes focus in its shadow
 * root (a field's input, a button's button), so the host is not focused itself; a row has a method for it. Answers
 * whether there was something to focus.
 */
export async function focusOn(element: Element | null | undefined): Promise<boolean> {
  const target = element as Focusable | null | undefined
  if (!target) return false
  await target.updateComplete
  if (target.focusRow) {
    target.focusRow()
    return true
  }
  const inner = target.shadowRoot?.querySelector<HTMLElement>('input, textarea, button')
  ;(inner ?? target).focus()
  return true
}
