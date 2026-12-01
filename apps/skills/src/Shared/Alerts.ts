import { UIAlertAction, UIAlertController, type UIBarButtonItem, type UINavigationController, type UIViewController } from 'uikit-lit'
import type { Skills } from '../lib/skills'

/**
 * The questions and notices (story 006, 007, 008), as `UIAlertController`s: an alert before a delete (Cancel leading,
 * Delete trailing and destructive), an alert for a change the backend refused, and an action sheet before unsaved
 * changes are discarded (a popover from Cancel at regular width; Escape or a tap outside keeps editing).
 */
export abstract class Alerts {
  static presentDeleteConfirmation(skills: Skills, options: { from: UIViewController }): void {
    const confirm = skills.confirm
    if (!confirm) return
    const name = confirm.kind === 'delete-skill' ? confirm.name : confirm.path
    const alert = new UIAlertController({
      title: `Delete “${name}”?`,
      message:
        confirm.kind === 'delete-skill'
          ? 'Agents that ask for it are told there is no such skill. An agent given it before keeps its copy.'
          : 'Agents given this skill earlier keep their copy.',
      preferredStyle: 'alert'
    })
    alert.addAction(new UIAlertAction({ title: 'Cancel', style: 'cancel', handler: () => (skills.confirm = null) }))
    alert.addAction(new UIAlertAction({ title: 'Delete', style: 'destructive', handler: () => void skills.confirmDelete() }))
    void options.from.present(alert, true)
  }

  /** A notice the window holds (a refused delete, a copy that failed) is told in an alert, once. */
  static presentNoticeIfNeeded(skills: Skills, presenter: UIViewController | UINavigationController): void {
    const notice = skills.notice
    if (!notice || Alerts.#showing.has(notice)) return
    Alerts.#showing.add(notice)
    const alert = new UIAlertController({ title: notice.title, message: notice.message, preferredStyle: 'alert' })
    alert.addAction(new UIAlertAction({ title: 'OK', style: 'default', handler: () => (skills.notice = null) }))
    void presenter.present(alert, true)
  }
  static readonly #showing = new WeakSet<object>()

  static presentDiscard(skills: Skills, options: { from: UIViewController; barButtonItem: UIBarButtonItem }): void {
    const path = skills.editor?.path ?? 'this file'
    const sheet = new UIAlertController({ title: null, message: `You have unsaved changes to ${path}.`, preferredStyle: 'actionSheet' })
    sheet.addAction(new UIAlertAction({ title: 'Discard Changes', style: 'destructive', handler: () => skills.closeEditor() }))
    sheet.addAction(new UIAlertAction({ title: 'Keep Editing', style: 'cancel', handler: () => (skills.discarding = false) }))
    sheet.source = options.barButtonItem
    void options.from.present(sheet, true)
  }
}
