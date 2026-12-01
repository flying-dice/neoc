import {
  IndexPath,
  NSAttributedString,
  NSCollectionLayoutSection,
  NSDiffableDataSourceSnapshot,
  NSMutableAttributedString,
  UIAction,
  UIBarButtonItem,
  UIButton,
  UICellAccessory,
  UICollectionLayoutListConfiguration,
  UICollectionView,
  UICollectionViewCompositionalLayout,
  UICollectionViewDiffableDataSource,
  UIColor,
  UIContentUnavailableConfiguration,
  UIFont,
  UIListContentConfiguration,
  UISearchController,
  UIViewController,
  define,
  type UICollectionViewDelegate,
  type UICollectionViewListCell,
  type UIContentUnavailableConfigurationState,
  type UISearchResultsUpdating
} from 'uikit-lit'
import { SKILL_MD, metaOf, versionOf } from '../../lib/skill'
import type { Skills } from '../../lib/skills'
import { NameSheetViewController } from '../NameSheet/NameSheetViewController'
import { SkillDetailViewController } from '../SkillDetail/SkillDetailViewController'
import { SkillTile } from '../../Shared/SkillTile'

type Section = 'skills'

/**
 * The skills of the chosen library (story 001, 003): Add trailing, a search under the bar, "7 skills", then one rich
 * row per skill on an inset-grouped card: its tile, name and version, tags and file count, and two lines of its
 * description. The open skill is selected; in the compact stack rows lead on with a chevron.
 */
export class SkillListViewController extends UIViewController implements UICollectionViewDelegate, UISearchResultsUpdating {
  readonly compact: boolean
  private readonly searchController = new UISearchController(null)
  private collectionView!: UICollectionView
  private dataSource!: UICollectionViewDiffableDataSource<Section, string>
  #addButton!: UIBarButtonItem
  #unobserve: (() => void) | null = null

  constructor(
    readonly skills: Skills,
    options: { compact: boolean }
  ) {
    super()
    this.compact = options.compact
  }

  override viewDidLoad(): void {
    super.viewDidLoad()
    this.navigationItem.largeTitleDisplayMode = 'never'
    this.#addButton = new UIBarButtonItem({ systemItem: 'add', primaryAction: new UIAction({ handler: () => this.addSkill() }) })
    this.#addButton.accessibilityLabel = 'Add Skill'
    this.navigationItem.rightBarButtonItem = this.#addButton
    this.searchController.obscuresBackgroundDuringPresentation = false
    this.searchController.searchResultsUpdater = this
    this.searchController.searchBar.placeholder = 'Search'
    this.searchController.searchBar.accessibilityLabel = 'Search skills'
    this.navigationItem.searchController = this.searchController
    this.navigationItem.hidesSearchBarWhenScrolling = false
    this.collectionView = new UICollectionView({ collectionViewLayout: this.makeLayout() })
    this.collectionView.backgroundColor = UIColor.systemGroupedBackground
    this.collectionView.delegate = this
    this.collectionView.accessibilityLabel = 'Skills'
    this.view.addSubview(this.collectionView)
    this.configureDataSource()
    this.skillsDidChange()
    this.#unobserve = this.skills.observe(() => this.skillsDidChange())
  }

  override connectedCallback(): void {
    super.connectedCallback()
    if (this.collectionView && !this.#unobserve) this.#unobserve = this.skills.observe(() => this.skillsDidChange())
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback()
    this.#unobserve?.()
    this.#unobserve = null
  }

  /** Back to the list in the compact stack. */
  override viewDidAppear(animated: boolean): void {
    super.viewDidAppear(animated)
    if (this.compact && this.skills.column !== 'list') this.skills.column = 'list'
  }

  private makeLayout(): UICollectionViewCompositionalLayout {
    return new UICollectionViewCompositionalLayout((_index, environment) => {
      const configuration = new UICollectionLayoutListConfiguration('insetGrouped')
      configuration.headerMode = 'supplementary'
      return NSCollectionLayoutSection.list(configuration, environment)
    })
  }

  private configureDataSource(): void {
    const cellRegistration = new UICollectionView.CellRegistration<UICollectionViewListCell, string>((cell, _indexPath, id) => {
      const skill = this.skills.skills.find((s) => s.id === id)
      if (!skill) return
      const content = UIListContentConfiguration.subtitleCell()
      content.image = SkillTile.image(skill.name)
      content.text = skill.name
      content.textProperties.font = UIFont.preferredFont('headline')
      content.textProperties.numberOfLines = 1
      const secondary = new NSMutableAttributedString()
      secondary.append(new NSAttributedString(metaOf(skill), { font: UIFont.preferredFont('footnote'), foregroundColor: UIColor.secondaryLabel }))
      if (skill.description !== '') {
        secondary.append(new NSAttributedString(`\n${skill.description}`, { font: UIFont.preferredFont('subheadline'), foregroundColor: UIColor.secondaryLabel }))
      }
      content.secondaryAttributedText = secondary
      content.secondaryTextProperties.numberOfLines = 3
      content.textToSecondaryTextVerticalPadding = 2
      cell.contentConfiguration = content
      const version = versionOf(skill.text)
      const accessories = version === '' ? [] : [UICellAccessory.label(`v${version}`)]
      if (this.compact) accessories.push(UICellAccessory.disclosureIndicator())
      cell.accessories = accessories
      cell.accessibilityLabel = skill.description === '' ? skill.name : `${skill.name}, ${skill.description}`
    })
    this.dataSource = new UICollectionViewDiffableDataSource<Section, string>(this.collectionView, (collectionView, indexPath, id) =>
      collectionView.dequeueConfiguredReusableCell(cellRegistration, indexPath, id)
    )
    const headerRegistration = new UICollectionView.SupplementaryRegistration<UICollectionViewListCell>(
      UICollectionView.elementKindSectionHeader,
      (header) => {
        const content = UIListContentConfiguration.header()
        const n = this.skills.visible.length
        content.text = `${n} ${n === 1 ? 'skill' : 'skills'}`
        content.textProperties.transform = 'none'
        header.contentConfiguration = content
        header.accessibilityTraits = ['header']
      }
    )
    this.dataSource.supplementaryViewProvider = (collectionView, _kind, indexPath) =>
      collectionView.dequeueConfiguredReusableSupplementary(headerRegistration, indexPath)
  }

  private skillsDidChange(): void {
    this.title = this.skills.title
    this.#addButton.isEnabled = this.skills.loaded
    if (this.searchController.searchBar.text !== this.skills.query) this.searchController.searchBar.text = this.skills.query
    const snapshot = new NSDiffableDataSourceSnapshot<Section, string>()
    const visible = this.skills.visible
    if (visible.length > 0) {
      snapshot.appendSections(['skills'])
      snapshot.appendItems(visible.map((s) => s.id))
    }
    snapshot.reconfigureItems(snapshot.itemIdentifiers)
    // The header counts the skills shown: it is configured again with them.
    if (visible.length > 0) snapshot.reloadSections(['skills'])
    this.dataSource.apply(snapshot, false)
    if (!this.compact) {
      const open = this.skills.skill
      const indexPath = open ? this.dataSource.indexPath(open.id) : null
      this.collectionView.selectItem(indexPath, { animated: false })
    }
    this.setNeedsUpdateContentUnavailableConfiguration()
  }

  override updateContentUnavailableConfiguration(_state: UIContentUnavailableConfigurationState): void {
    const skills = this.skills
    let configuration: UIContentUnavailableConfiguration | null = null
    if (skills.loadFailure !== null) {
      configuration = UIContentUnavailableConfiguration.empty()
      configuration.image = 'exclamationmark.triangle'
      configuration.text = 'Skills Didn’t Load'
      configuration.secondaryText = skills.loadFailure
      const button = UIButton.Configuration.filled()
      button.title = 'Try Again'
      configuration.button = button
      configuration.buttonProperties.primaryAction = new UIAction({ handler: () => void skills.load() })
    } else if (!skills.loaded) {
      configuration = UIContentUnavailableConfiguration.loading()
      configuration.text = 'Loading skills'
    } else if (skills.skills.length === 0) {
      configuration = UIContentUnavailableConfiguration.empty()
      configuration.image = 'bolt'
      configuration.text = 'No Skills'
      configuration.secondaryText = 'Skills you add appear here, each a SKILL.md and the files beside it.'
      const button = UIButton.Configuration.filled()
      button.title = 'Add Skill…'
      configuration.button = button
      configuration.buttonProperties.primaryAction = new UIAction({ handler: () => this.addSkill() })
    } else if (skills.visible.length === 0) {
      configuration = UIContentUnavailableConfiguration.search()
      configuration.text = 'No Results'
      configuration.secondaryText = `No skill matches “${skills.query.trim()}”.`
    }
    this.contentUnavailableConfiguration = configuration
  }

  private addSkill(): void {
    this.skills.openSheet('new-skill')
    NameSheetViewController.present(this.skills, { from: this })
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
    this.skills.choose(id)
    if (this.compact) {
      collectionView.deselectItem(indexPath, { animated: true })
      void this.navigationController?.pushViewController(new SkillDetailViewController(this.skills, { path: SKILL_MD, compact: true }), true)
    }
  }
}
define('skills-skill-list-view-controller', SkillListViewController)
