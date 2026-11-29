type Focusable = HTMLElement & { focusRow?: () => void; updateComplete?: Promise<unknown> }

/**
 * Put the keyboard focus on a kit element or a native one. A kit control keeps the part that takes focus in its shadow
 * root (a field's input, a button's button), so the host is not focused itself; a row has a method for it.
 */
export async function focusOn(element: Element | null | undefined): Promise<void> {
  const target = element as Focusable | null | undefined
  if (!target) return
  await target.updateComplete
  if (target.focusRow) {
    target.focusRow()
    return
  }
  const inner = target.shadowRoot?.querySelector<HTMLElement>('input, textarea, button, [role="switch"]')
  ;(inner ?? target).focus()
}

/** The test id of the control that has the focus, so that it can be found again once the page around it was drawn again. */
export function focusedTestId(): string | null {
  let at: Element | null = document.activeElement
  while (at) {
    const id = at.getAttribute('data-testid')
    if (id) return id
    at = at.parentElement ?? (at.getRootNode() as ShadowRoot).host ?? null
  }
  return null
}
