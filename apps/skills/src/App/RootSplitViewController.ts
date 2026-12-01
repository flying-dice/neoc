import { UIAlertAction, UIAlertController, UINavigationController, UISplitViewController, define, type UIViewController } from 'uikit-lit'
import { SKILL_MD } from '../lib/skill'
import type { Skills } from '../lib/skills'
import { EditorViewController } from '../Screens/EditorViewController'
import { FormSheetViewController } from '../Screens/FormSheetViewController'
import { LibraryViewController } from '../Screens/LibraryViewController'
import { SkillDetailViewController } from '../Screens/SkillDetailViewController'
import { SkillListViewController } from '../Screens/SkillListViewController'

/**
 * Library, skills and skill (decision 005): `UISplitViewController(style: .tripleColumn)` with
 * `preferredDisplayMode = .twoBesideSecondary`, `.tile` and the sidebar background, as the reference
 * (`RootSplitViewController.swift`). Compact, the split view shows its `.compact` column: a navigation stack of its own
 * controllers (Library → skills → skill → file), kept in step with the window's state, where UIKit collapses the three
 * columns into the primary's stack (the kit's split view has no automatic collapse; see UIKIT_MAPPING.md).
 */
export class RootSplitViewController extends UISplitViewController {
  readonly libraryVC: LibraryViewController
  readonly listVC: SkillListViewController
  readonly detailVC: SkillDetailViewController
  readonly compactNavigation: UINavigationController
  #unobserve: (() => void) | null = null

  constructor(readonly skills: Skills) {
    super()
    this.splitStyle = 'tripleColumn'
    this.libraryVC = new LibraryViewController(this, { compact: false })
    this.listVC = new SkillListViewController(this, { compact: false })
    this.detailVC = new SkillDetailViewController(this, { filePath: null, compact: false })
    const libraryNav = new UINavigationController(this.libraryVC)
    libraryNav.navigationBar.prefersLargeTitles = true
    const listNav = new UINavigationController(this.listVC)
    const detailNav = new UINavigationController(this.detailVC)
    this.compactNavigation = new UINavigationController(new LibraryViewController(this, { compact: true }))
    this.compactNavigation.navigationBar.prefersLargeTitles = true
    libraryNav.slot = 'primary'
    listNav.slot = 'supplementary'
    detailNav.slot = 'secondary'
    this.compactNavigation.slot = 'compact'
    this.append(libraryNav, listNav, detailNav, this.compactNavigation)
    // Decision 005: three columns wherever the split view is expanded.
    this.preferredDisplayMode = 'twoBesideSecondary'
    this.preferredSplitBehavior = 'tile'
    this.primaryBackgroundStyle = 'sidebar'
    this.addEventListener('didCollapse', () => this.syncCompactStack())
    this.addEventListener('didExpand', () => this.syncDetailStack())
  }

  override connectedCallback(): void {
    super.connectedCallback()
    this.#unobserve ??= this.skills.observe(() => this.modelChanged())
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback()
    this.#unobserve?.()
    this.#unobserve = null
  }

  private modelChanged(): void {
    this.presentNoticeIfNeeded()
    // The draft being edited (Edit, ⌘E, or a file just added) is in the full-screen editor.
    if (this.skills.editor) this.presentEditor()
  }

  // MARK: Navigation (what a tap does)

  chooseLibrary(library: string | null): void {
    this.skills.chooseLibrary(library)
    if (this.isCollapsed) void this.compactNavigation.pushViewController(new SkillListViewController(this, { compact: true }), true)
    else if (this.displayMode === 'twoOverSecondary' || this.displayMode === 'oneOverSecondary') this.hideColumn('primary')
  }

  chooseSkill(id: string): void {
    this.skills.choose(id)
    if (this.isCollapsed) void this.compactNavigation.pushViewController(new SkillDetailViewController(this, { filePath: null, compact: true }), true)
    else if (this.displayMode === 'twoOverSecondary') this.hideColumn('primary')
  }

  /** A file other than SKILL.md is pushed inside the skill; back pops it. */
  openFile(path: string, from: SkillDetailViewController): void {
    this.skills.open(path)
    void from.navigationController?.pushViewController(new SkillDetailViewController(this, { filePath: path, compact: from.compact }), true)
  }

  /** The compact stack shows where the person is: the Library, the skills, the open skill and its open file. */
  syncCompactStack(): void {
    const skills = this.skills
    const stack: UIViewController[] = [this.compactNavigation.viewControllers[0]!]
    if (skills.column !== 'library') stack.push(new SkillListViewController(this, { compact: true }))
    if (skills.column === 'detail' && skills.skill) {
      stack.push(new SkillDetailViewController(this, { filePath: null, compact: true }))
      const file = skills.file?.path
      if (file && file !== SKILL_MD) stack.push(this.reuse(this.compactNavigation, file) ?? new SkillDetailViewController(this, { filePath: file, compact: true }))
    }
    this.compactNavigation.setViewControllers(stack, false)
  }

  /** The detail stack follows the model: the open file is pushed on the skill. */
  syncDetailStack(): void {
    const nav = this.detailVC.navigationController
    if (!nav) return
    const file = this.skills.file?.path
    const stack: UIViewController[] = [this.detailVC]
    if (file && file !== SKILL_MD) stack.push(this.reuse(nav, file) ?? new SkillDetailViewController(this, { filePath: file, compact: false }))
    nav.setViewControllers(stack, false)
  }

  /** The file's controller already on `nav`, kept rather than replaced (a replaced one would close the file). */
  private reuse(nav: UINavigationController, path: string): SkillDetailViewController | null {
    return (nav.viewControllers.find((vc) => vc instanceof SkillDetailViewController && vc.filePath === path) as SkillDetailViewController | undefined) ?? null
  }

  /** The controller presentations start from: the visible column's navigation controller. */
  get topPresenter(): UINavigationController {
    return this.isCollapsed ? this.compactNavigation : (this.detailVC.navigationController ?? this.compactNavigation)
  }

  // MARK: Presentations

  presentEditor(): void {
    EditorViewController.present(this.skills, { from: this.topPresenter })
  }

  presentSheet(): void {
    FormSheetViewController.present(this, { from: this.topPresenter })
  }

  /** The question before a skill or a file is deleted: Cancel, and Delete in red. */
  presentAlert(): void {
    const confirm = this.skills.confirm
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
    alert.addAction(new UIAlertAction({ title: 'Cancel', style: 'cancel', handler: () => (this.skills.confirm = null) }))
    alert.addAction(new UIAlertAction({ title: 'Delete', style: 'destructive', handler: () => void this.skills.confirmDelete() }))
    void this.topPresenter.present(alert, true)
  }

  /** A notice the window holds (a refused delete, a copy that failed) is told in an alert, once. */
  #shownNotices = new WeakSet<object>()
  private presentNoticeIfNeeded(): void {
    const notice = this.skills.notice
    if (!notice || this.#shownNotices.has(notice)) return
    this.#shownNotices.add(notice)
    const alert = new UIAlertController({ title: notice.title, message: notice.message, preferredStyle: 'alert' })
    alert.addAction(new UIAlertAction({ title: 'OK', style: 'default', handler: () => (this.skills.notice = null) }))
    void this.topPresenter.present(alert, true)
  }
}
define('skills-root-split-view-controller', RootSplitViewController)
