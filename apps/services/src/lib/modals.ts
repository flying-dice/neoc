/**
 * Opening and closing Framework7's modals and panel from the window's state. Framework7-Svelte 8 watches its `opened`
 * prop with a Svelte 4 reactive statement and also sets that prop itself; under Svelte 5 a later `false` from the app
 * does not reach it, so the app drives the instance (`instance()` of the component) instead.
 */

/** What the app drives of a Framework7 popup, popover, action sheet or panel. */
export interface ModalInstance {
  opened: boolean
  open(...args: unknown[]): unknown
  close(): unknown
}

/**
 * Open or close the modal of `component` to match `open`. A popover is anchored to the control `target` selects,
 * found as it opens (Framework7 resolves a selector only when the popover is created, before that control is there).
 */
export function drive(component: unknown, open: boolean, target?: string): void {
  const modal = (component as { instance?: () => ModalInstance | undefined } | undefined)?.instance?.()
  if (!modal) return
  if (open && !modal.opened) {
    if (target === undefined) modal.open()
    else modal.open(target)
  } else if (!open && modal.opened) modal.close()
}
