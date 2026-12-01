/**
 * Copy text to the clipboard from the app's sandboxed frame: the Clipboard API where the frame may use it, else the
 * older copy command on a field made for it. Rejects when neither copied it.
 */
export async function copyText(text: string, doc: Document = document): Promise<void> {
  try {
    await navigator.clipboard.writeText(text)
    return
  } catch (error) {
    // the frame may not be allowed the Clipboard API: try the copy command
    const active = doc.activeElement instanceof HTMLElement ? doc.activeElement : null
    const field = doc.createElement('textarea')
    field.value = text
    field.setAttribute('readonly', '')
    field.setAttribute('aria-hidden', 'true')
    // added, selected, copied and removed in one task: it is never painted, so it needs no styles of its own
    doc.body.append(field)
    field.focus({ preventScroll: true })
    field.select()
    const copied = doc.execCommand('copy')
    field.remove()
    active?.focus()
    if (!copied) throw error instanceof Error ? error : new Error(String(error))
  }
}
