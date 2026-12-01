import { UINavigationController, UISplitViewController, define } from 'uikit-lit'
import { SKILL_MD } from '../lib/skill'
import type { Skills } from '../lib/skills'
import { LibraryViewController } from '../Screens/Library/LibraryViewController'
import { SkillDetailViewController } from '../Screens/SkillDetail/SkillDetailViewController'
import { SkillListViewController } from '../Screens/SkillList/SkillListViewController'
import { Alerts } from '../Shared/Alerts'
import { EditorViewController } from '../Screens/Editor/EditorViewController'

/**
 * The window's root (decision 005): `UISplitViewController(style: .tripleColumn)` with the Library in the primary
 * column, the skills in the supplementary column and the open skill in the secondary column. Wide, all three tile;
 * narrower, the Library is behind the display-mode button and opens over the list; in compact width the split
 * collapses to the `.compact` column, a navigation stack of its own controllers (Library → skills → skill → file), as a
 * triple-column split view's compact column holds its own.
 */
export class SkillsSplitViewController extends UISplitViewController {
  /** Three columns from here up (decision 005); below it the Library is behind the sidebar button. */
  static readonly tilesFrom = 900

  readonly primaryNavigation: UINavigationController
  readonly supplementaryNavigation: UINavigationController
  readonly secondaryNavigation: UINavigationController
  readonly compactNavigation: UINavigationController
  readonly #unobserve: () => void
  #wide: boolean | null = null

  constructor(readonly skills: Skills) {
    super()
    this.splitStyle = 'tripleColumn'
    this.primaryBackgroundStyle = 'sidebar'
    // Design: sidebar min(280, max(200, w × 0.286)), list min(340, max(280, w × 0.34)).
    this.preferredPrimaryColumnWidthFraction = 0.286
    this.minimumPrimaryColumnWidth = 200
    this.maximumPrimaryColumnWidth = 280
    this.preferredSupplementaryColumnWidthFraction = 0.34
    this.minimumSupplementaryColumnWidth = 280
    this.maximumSupplementaryColumnWidth = 340

    this.primaryNavigation = new UINavigationController(new LibraryViewController(skills, { compact: false }))
    this.primaryNavigation.navigationBar.prefersLargeTitles = true
    this.supplementaryNavigation = new UINavigationController(new SkillListViewController(skills, { compact: false }))
    this.secondaryNavigation = new UINavigationController(new SkillDetailViewController(skills, { path: SKILL_MD, compact: false }))
    this.compactNavigation = new UINavigationController(new LibraryViewController(skills, { compact: true }))
    this.compactNavigation.navigationBar.prefersLargeTitles = true
    this.primaryNavigation.slot = 'primary'
    this.supplementaryNavigation.slot = 'supplementary'
    this.secondaryNavigation.slot = 'secondary'
    this.compactNavigation.slot = 'compact'
    this.append(this.primaryNavigation, this.supplementaryNavigation, this.secondaryNavigation, this.compactNavigation)

    this.addEventListener('didCollapse', () => this.syncCompactStack())
    this.addEventListener('didExpand', () => this.syncSecondaryStack())
    this.#unobserve = skills.observe(() => this.skillsDidChange())
  }

  override connectedCallback(): void {
    super.connectedCallback()
    this.#resize.observe(this)
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback()
    this.#resize.disconnect()
    this.#unobserve()
  }

  /** Tile the three columns when wide; narrower, the Library overlays the list on demand (HIG split views). */
  readonly #resize = new ResizeObserver(([entry]) => {
    const wide = (entry?.contentRect.width ?? 0) >= SkillsSplitViewController.tilesFrom
    if (wide === this.#wide) return
    this.#wide = wide
    this.preferredSplitBehavior = wide ? 'tile' : 'overlay'
    this.preferredDisplayMode = wide ? 'twoBesideSecondary' : 'oneBesideSecondary'
    this.displayMode = 'automatic'
  })

  /** The Library was used while it overlays the list: it goes away again. */
  hideLibraryIfOverlaying(): void {
    if (!this.#wide && !this.isCollapsed) this.hideColumn('primary')
  }

  /** The compact stack shows where the person is: the Library, the skills, the open skill and its open file. */
  syncCompactStack(): void {
    const skills = this.skills
    const stack: (LibraryViewController | SkillListViewController | SkillDetailViewController)[] = [this.compactNavigation.viewControllers[0] as LibraryViewController]
    if (skills.column !== 'library') stack.push(new SkillListViewController(skills, { compact: true }))
    if (skills.column === 'detail' && skills.skill) {
      stack.push(new SkillDetailViewController(skills, { path: SKILL_MD, compact: true }))
      const file = skills.file?.path
      if (file && file !== SKILL_MD) stack.push(new SkillDetailViewController(skills, { path: file, compact: true }))
    }
    this.compactNavigation.setViewControllers(stack, false)
  }

  /** The secondary column shows the open skill, with its open file pushed on top. */
  syncSecondaryStack(): void {
    const root = this.secondaryNavigation.viewControllers[0] as SkillDetailViewController
    const file = this.skills.file?.path
    const stack: SkillDetailViewController[] = [root]
    if (file && file !== SKILL_MD) stack.push(new SkillDetailViewController(this.skills, { path: file, compact: false }))
    this.secondaryNavigation.setViewControllers(stack, false)
  }

  private skillsDidChange(): void {
    // The split view's visible column presents (the presentation context is this split view controller).
    const presenter = this.isCollapsed ? this.compactNavigation : this.secondaryNavigation
    Alerts.presentNoticeIfNeeded(this.skills, presenter)
    // The draft being edited (Edit, ⌘E, or a file just added) is in the full-window editor.
    if (this.skills.editor) EditorViewController.present(this.skills, { from: presenter })
  }
}
define('skills-split-view-controller', SkillsSplitViewController)
