import {
  NSDiffableDataSourceSnapshot,
  UIAction,
  UIBarButtonItem,
  UIButton,
  UICellAccessory,
  UICollectionLayoutListConfiguration,
  UICollectionView,
  UICollectionViewCompositionalLayout,
  UICollectionViewDiffableDataSource,
  UIContentUnavailableConfiguration,
  UIListContentConfiguration,
  UISearchController,
  UIViewController,
  define,
  type IndexPath,
  type UICollectionViewDelegate,
  type UICollectionViewListCell,
  type UIContentUnavailableConfigurationState,
  type UISearchResultsUpdating
} from 'uikit-lit'
import type { RootSplitViewController } from '../App/RootSplitViewController'
import { metaOf, versionOf } from '../lib/skill'
import { SkillRowCell } from '../Shared/SkillRow'

/**
 * The skills of the chosen library (`SkillListViewController.swift`): an inset-grouped list under a stacked search
 * field, the count as the section header ("7 SKILLS"), one `SkillRow` per skill with its version as a label accessory,
 * and Add in the bar. Loading, a failed load, no skills and no results are content-unavailable configurations.
 */
export class SkillListViewController extends UIViewController implements UICollectionViewDelegate, UISearchResultsUpdating {
  readonly compact: boolean
  private readonly search = new UISearchController(null)
  private collectionView!: UICollectionView
  private dataSource!: UICollectionViewDiffableDataSource<number, string>
  #unobserve: (() => void) | null = null

  constructor(
    readonly root: RootSplitViewController,
    options: { compact: boolean }
  ) {
    super()
    this.compact = options.compact
  }

  private get skills() {
    return this.root.skills
  }

  override viewDidLoad(): void {
    super.viewDidLoad()
    this.navigationItem.largeTitleDisplayMode = 'never'
    const configuration = new UICollectionLayoutListConfiguration('insetGrouped')
    configuration.headerMode = 'supplementary'
    this.collectionView = new UICollectionView({ collectionViewLayout: UICollectionViewCompositionalLayout.list(configuration) })
    this.collectionView.delegate = this
    this.collectionView.accessibilityLabel = 'Skills'
    this.view.addSubview(this.collectionView)

    const cell = new UICollectionView.CellRegistration<SkillRowCell, string>(
      (cell, _indexPath, id) => {
        const s = this.skills.skills.find((x) => x.id === id)
        if (!s) return
        cell.configure(s.name, metaOf(s), s.description)
        const accessories: ReturnType<typeof UICellAccessory.label>[] = []
        const version = versionOf(s.text)
        if (version !== '') accessories.push(UICellAccessory.label(`v${version}`, { font: 'footnote' }))
        if (this.compact) accessories.push(UICellAccessory.disclosureIndicator())
        cell.accessories = accessories
        cell.accessibilityLabel = `${s.name}${s.description === '' ? '' : `, ${s.description}`}`
      },
      SkillRowCell
    )
    const header = new UICollectionView.SupplementaryRegistration<UICollectionViewListCell>(UICollectionView.elementKindSectionHeader, (view) => {
      const content = UIListContentConfiguration.header()
      const n = this.skills.visible.length
      content.text = `${n} skill${n === 1 ? '' : 's'}`
      view.contentConfiguration = content
      view.accessibilityTraits = ['header']
    })
    this.dataSource = new UICollectionViewDiffableDataSource<number, string>(this.collectionView, (cv, indexPath, item) =>
      cv.dequeueConfiguredReusableCell(cell, indexPath, item)
    )
    this.dataSource.supplementaryViewProvider = (cv, _kind, indexPath) => cv.dequeueConfiguredReusableSupplementary(header, indexPath)

    this.search.searchResultsUpdater = this
    this.search.obscuresBackgroundDuringPresentation = false
    this.search.searchBar.placeholder = 'Search'
    this.search.searchBar.accessibilityLabel = 'Search skills'
    this.navigationItem.searchController = this.search
    this.navigationItem.hidesSearchBarWhenScrolling = false
    this.navigationItem.preferredSearchBarPlacement = 'stacked'
    this.reload()
    this.#unobserve = this.skills.observe(() => this.reload())
  }

  override connectedCallback(): void {
    super.connectedCallback()
    if (this.dataSource && !this.#unobserve) this.#unobserve = this.skills.observe(() => this.reload())
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback()
    this.#unobserve?.()
    this.#unobserve = null
  }

  override viewWillAppear(animated: boolean): void {
    super.viewWillAppear(animated)
    if (this.compact && this.isViewLoaded && this.skills.column === 'detail' && this.navigationController?.topViewController === this) this.skills.column = 'list'
  }

  private reload(): void {
    if (!this.dataSource) return
    const skills = this.skills
    this.title = skills.title
    const unavailable = skills.loadFailure !== null || !skills.loaded
    if (unavailable) this.navigationItem.rightBarButtonItem = null
    else if (!this.navigationItem.rightBarButtonItem) {
      const add = new UIBarButtonItem({ systemItem: 'add', primaryAction: new UIAction({ handler: () => this.addSkill() }) })
      add.accessibilityLabel = 'Add Skill'
      this.navigationItem.rightBarButtonItem = add
    }
    const searchable = !unavailable && skills.skills.length > 0
    if ((this.navigationItem.searchController !== null) !== searchable) this.navigationItem.searchController = searchable ? this.search : null
    if (this.search.searchBar.text !== skills.query) this.search.searchBar.text = skills.query
    const snapshot = new NSDiffableDataSourceSnapshot<number, string>()
    const rows = unavailable ? [] : skills.visible.map((s) => s.id)
    if (rows.length > 0) {
      snapshot.appendSections([0])
      snapshot.appendItems(rows)
      snapshot.reconfigureItems(rows)
      // The header counts the skills shown: it is configured again with them.
      snapshot.reloadSections([0])
    }
    this.dataSource.apply(snapshot, false)
    if (!this.compact) {
      const open = skills.skill
      this.collectionView.selectItem(open ? this.dataSource.indexPath(open.id) : null, { animated: false })
    }
    this.setNeedsUpdateContentUnavailableConfiguration()
  }

  override updateContentUnavailableConfiguration(_state: UIContentUnavailableConfigurationState): void {
    const skills = this.skills
    let c: UIContentUnavailableConfiguration | null = null
    if (skills.loadFailure !== null) {
      c = UIContentUnavailableConfiguration.empty()
      c.image = 'exclamationmark.triangle'
      c.text = 'Skills Didn’t Load'
      c.secondaryText = skills.loadFailure
      const b = UIButton.Configuration.filled()
      b.title = 'Try Again'
      c.button = b
      c.buttonProperties.primaryAction = new UIAction({ handler: () => void skills.load() })
    } else if (!skills.loaded) {
      c = UIContentUnavailableConfiguration.loading()
      c.text = 'Loading Skills…'
    } else if (skills.skills.length === 0) {
      c = UIContentUnavailableConfiguration.empty()
      c.image = 'bolt'
      c.text = 'No Skills'
      c.secondaryText = 'Skills you add appear here, each a SKILL.md and the files beside it.'
      const b = UIButton.Configuration.filled()
      b.title = 'Add Skill…'
      c.button = b
      c.buttonProperties.primaryAction = new UIAction({ handler: () => this.addSkill() })
    } else if (skills.visible.length === 0) {
      c = UIContentUnavailableConfiguration.search()
      c.text = `No Results for “${skills.query}”`
    }
    this.contentUnavailableConfiguration = c
  }

  private addSkill(): void {
    this.skills.openSheet('new-skill')
    this.root.presentSheet()
  }

  // MARK: - UISearchResultsUpdating

  updateSearchResults(searchController: UISearchController): void {
    const text = searchController.searchBar.text ?? ''
    if (text !== this.skills.query) this.skills.query = text
  }

  // MARK: - UICollectionViewDelegate

  didSelectItemAt(collectionView: UICollectionView, indexPath: IndexPath): void {
    const id = this.dataSource.itemIdentifier(indexPath)
    if (id === null) return
    this.root.chooseSkill(id)
    if (this.compact) collectionView.deselectItem(indexPath, { animated: true })
  }
}
define('skills-skill-list-view-controller', SkillListViewController)
