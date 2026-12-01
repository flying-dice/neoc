import {
  IndexPath,
  NSCollectionLayoutSection,
  NSDiffableDataSourceSnapshot,
  UIAction,
  UIButton,
  UICellAccessory,
  UICollectionLayoutListConfiguration,
  UICollectionView,
  UICollectionViewCompositionalLayout,
  UICollectionViewDiffableDataSource,
  UIColor,
  UIContentUnavailableConfiguration,
  UIListContentConfiguration,
  UIViewController,
  define,
  type UICollectionViewDelegate,
  type UICollectionViewListCell,
  type UIContentUnavailableConfigurationState
} from 'uikit-lit'
import type { Skills } from '../../lib/skills'
import { SkillListViewController } from '../SkillList/SkillListViewController'

type Section = 'library' | 'tags'
/** All Skills, or a tag: `tag:<name>`. */
type Item = 'all' | `tag:${string}`

/**
 * The Library (story 001, 012): All Skills and one row per tag in use, each with its count. In the split view's primary
 * column it is a sidebar list with the chosen library selected; in the compact stack it is the first screen, an
 * inset-grouped list whose rows lead on to the skills.
 */
export class LibraryViewController extends UIViewController implements UICollectionViewDelegate {
  readonly compact: boolean
  private collectionView!: UICollectionView
  private dataSource!: UICollectionViewDiffableDataSource<Section, Item>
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
    this.title = 'Skills'
    this.navigationItem.largeTitleDisplayMode = 'always'
    this.collectionView = new UICollectionView({ collectionViewLayout: this.makeLayout() })
    // A sidebar list sits on the split view's sidebar background; the compact Library is an inset-grouped list.
    this.collectionView.backgroundColor = this.compact ? UIColor.systemGroupedBackground : UIColor.clear
    this.collectionView.delegate = this
    this.collectionView.accessibilityLabel = 'Library'
    this.view.addSubview(this.collectionView)
    this.configureDataSource()
    this.applySnapshot()
    this.#unobserve = this.skills.observe(() => this.applySnapshot())
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback()
    this.#unobserve?.()
    this.#unobserve = null
  }

  override connectedCallback(): void {
    super.connectedCallback()
    if (this.collectionView && !this.#unobserve) this.#unobserve = this.skills.observe(() => this.applySnapshot())
  }

  /** Back to the Library in the compact stack. */
  override viewDidAppear(animated: boolean): void {
    super.viewDidAppear(animated)
    if (this.compact && this.skills.column !== 'library') this.skills.column = 'library'
  }

  private makeLayout(): UICollectionViewCompositionalLayout {
    return new UICollectionViewCompositionalLayout((_index, environment) => {
      const configuration = new UICollectionLayoutListConfiguration(this.compact ? 'insetGrouped' : 'sidebar')
      configuration.headerMode = 'supplementary'
      return NSCollectionLayoutSection.list(configuration, environment)
    })
  }

  private configureDataSource(): void {
    const cellRegistration = new UICollectionView.CellRegistration<UICollectionViewListCell, Item>((cell, _indexPath, item) => {
      const content = this.compact ? UIListContentConfiguration.cell() : UIListContentConfiguration.sidebarCell()
      const tag = item === 'all' ? null : item.slice(4)
      content.text = tag ?? 'All Skills'
      content.image = tag === null ? 'square.stack.3d.up.fill' : 'tag.fill'
      cell.contentConfiguration = content
      const accessories = [UICellAccessory.label(String(this.skills.count(tag)))]
      if (this.compact) accessories.push(UICellAccessory.disclosureIndicator())
      cell.accessories = accessories
    })
    this.dataSource = new UICollectionViewDiffableDataSource<Section, Item>(this.collectionView, (collectionView, indexPath, item) =>
      collectionView.dequeueConfiguredReusableCell(cellRegistration, indexPath, item)
    )
    const headerRegistration = new UICollectionView.SupplementaryRegistration<UICollectionViewListCell>(
      UICollectionView.elementKindSectionHeader,
      (header, _kind, indexPath) => {
        const content = this.compact ? UIListContentConfiguration.header() : UIListContentConfiguration.sidebarHeader()
        content.text = this.dataSource.sectionIdentifier(indexPath.section) === 'tags' ? 'Tags' : 'Library'
        header.contentConfiguration = content
        header.accessibilityTraits = ['header']
      }
    )
    this.dataSource.supplementaryViewProvider = (collectionView, _kind, indexPath) =>
      collectionView.dequeueConfiguredReusableSupplementary(headerRegistration, indexPath)
  }

  applySnapshot(): void {
    const snapshot = new NSDiffableDataSourceSnapshot<Section, Item>()
    if (this.skills.loaded) {
      snapshot.appendSections(['library'])
      snapshot.appendItems(['all'], 'library')
      const tags = this.skills.tags
      if (tags.length > 0) {
        snapshot.appendSections(['tags'])
        snapshot.appendItems(
          tags.map(({ tag }) => `tag:${tag}` as Item),
          'tags'
        )
      }
    }
    snapshot.reconfigureItems(snapshot.itemIdentifiers)
    this.dataSource.apply(snapshot, false)
    if (!this.compact) {
      const chosen: Item = this.skills.library === null ? 'all' : `tag:${this.skills.library}`
      const indexPath = this.dataSource.indexPath(chosen)
      if (indexPath) this.collectionView.selectItem(indexPath, { animated: false })
    }
    this.setNeedsUpdateContentUnavailableConfiguration()
  }

  override updateContentUnavailableConfiguration(_state: UIContentUnavailableConfigurationState): void {
    const failure = this.skills.loadFailure
    if (failure === null) {
      this.contentUnavailableConfiguration = null
      return
    }
    const configuration = UIContentUnavailableConfiguration.empty()
    configuration.image = 'exclamationmark.triangle'
    configuration.text = 'Skills Didn’t Load'
    configuration.secondaryText = failure
    const button = UIButton.Configuration.filled()
    button.title = 'Try Again'
    configuration.button = button
    configuration.buttonProperties.primaryAction = new UIAction({ handler: () => void this.skills.load() })
    this.contentUnavailableConfiguration = configuration
  }

  // MARK: - UICollectionViewDelegate

  didSelectItemAt(collectionView: UICollectionView, indexPath: IndexPath): void {
    const item = this.dataSource.itemIdentifier(indexPath)
    if (item === null) return
    this.skills.chooseLibrary(item === 'all' ? null : item.slice(4))
    if (this.compact) {
      collectionView.deselectItem(indexPath, { animated: true })
      void this.navigationController?.pushViewController(new SkillListViewController(this.skills, { compact: true }), true)
    } else {
      ;(this.splitViewController as { hideLibraryIfOverlaying?: () => void } | null)?.hideLibraryIfOverlaying?.()
    }
  }
}
define('skills-library-view-controller', LibraryViewController)
