import {
  NSDiffableDataSourceSnapshot,
  UIAction,
  UIButton,
  UICellAccessory,
  UICollectionLayoutListConfiguration,
  UICollectionView,
  UICollectionViewCompositionalLayout,
  UICollectionViewDiffableDataSource,
  UIContentUnavailableConfiguration,
  UIListContentConfiguration,
  UIViewController,
  define,
  type IndexPath,
  type UICollectionViewDelegate,
  type UICollectionViewListCell,
  type UIContentUnavailableConfigurationState
} from 'uikit-lit'
import type { RootSplitViewController } from '../App/RootSplitViewController'

type Section = 'library' | 'tags'
/** All Skills, or a tag: `tag:<name>`. */
type Item = 'all' | `tag:${string}`

/**
 * The Library column (`LibraryViewController.swift`): a sidebar-appearance list with a Library group (All Skills) and a
 * Tags group (each tag in use), every row with its count side by side. Large title "Skills". In the compact stack each
 * row has a disclosure indicator and no selection is kept.
 */
export class LibraryViewController extends UIViewController implements UICollectionViewDelegate {
  readonly compact: boolean
  private collectionView!: UICollectionView
  private dataSource!: UICollectionViewDiffableDataSource<Section, Item>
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
    this.title = 'Skills'
    this.navigationItem.largeTitleDisplayMode = 'always'
    this.collectionView = new UICollectionView({ collectionViewLayout: this.layout() })
    this.collectionView.delegate = this
    this.collectionView.accessibilityLabel = 'Library'
    this.view.addSubview(this.collectionView)

    const cellRegistration = new UICollectionView.CellRegistration<UICollectionViewListCell, Item>((cell, _indexPath, item) => {
      const tag = item === 'all' ? null : item.slice(4)
      const title = tag ?? 'All Skills'
      const count = this.skills.count(tag)
      const content = UIListContentConfiguration.cell()
      content.text = title
      content.image = tag === null ? 'square.stack.3d.up' : 'tag'
      content.secondaryText = String(count)
      content.prefersSideBySideTextAndSecondaryText = true
      content.textProperties.numberOfLines = 1
      cell.contentConfiguration = content
      cell.accessories = this.compact ? [UICellAccessory.disclosureIndicator()] : []
      // The reference's selected Library row is the sidebar's tinted selection (the kit draws an unfocused, label-coloured
      // one unless asked; see UIKIT_MAPPING.md).
      cell.selectionTint = !this.compact
      cell.accessibilityLabel = `${title}, ${count} skill${count === 1 ? '' : 's'}`
    })
    const header = new UICollectionView.SupplementaryRegistration<UICollectionViewListCell>(UICollectionView.elementKindSectionHeader, (view, _kind, indexPath) => {
      const content = UIListContentConfiguration.header()
      content.text = indexPath.section === 0 ? 'Library' : 'Tags'
      view.contentConfiguration = content
      view.accessibilityTraits = ['header']
    })
    this.dataSource = new UICollectionViewDiffableDataSource<Section, Item>(this.collectionView, (cv, indexPath, item) =>
      cv.dequeueConfiguredReusableCell(cellRegistration, indexPath, item)
    )
    this.dataSource.supplementaryViewProvider = (cv, _kind, indexPath) => cv.dequeueConfiguredReusableSupplementary(header, indexPath)
    this.reload()
    this.#unobserve = this.skills.observe(() => this.reload())
  }

  /** The reference's `.list(using: config)`: a sidebar list, collapsed or not. */
  private layout(): UICollectionViewCompositionalLayout {
    const configuration = new UICollectionLayoutListConfiguration('sidebar')
    configuration.headerMode = 'supplementary'
    return UICollectionViewCompositionalLayout.list(configuration)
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
    if (this.compact && this.skills.column !== 'library' && this.isViewLoaded) this.skills.column = 'library'
  }

  private reload(): void {
    if (!this.dataSource) return
    const snapshot = new NSDiffableDataSourceSnapshot<Section, Item>()
    if (this.skills.loaded && this.skills.loadFailure === null) {
      snapshot.appendSections(['library'])
      snapshot.appendItems(['all'], 'library')
      const tags = this.skills.tags
      if (tags.length > 0) {
        snapshot.appendSections(['tags'])
        snapshot.appendItems(tags.map(({ tag }) => `tag:${tag}` as Item), 'tags')
      }
      snapshot.reconfigureItems(snapshot.itemIdentifiers)
    }
    this.dataSource.apply(snapshot, false)
    if (!this.compact) {
      const indexPath = this.dataSource.indexPath(this.skills.library === null ? 'all' : `tag:${this.skills.library}`)
      if (indexPath) this.collectionView.selectItem(indexPath, { animated: false })
    }
    this.setNeedsUpdateContentUnavailableConfiguration()
  }

  override updateContentUnavailableConfiguration(_state: UIContentUnavailableConfigurationState): void {
    // The list column says why nothing loaded; a compact Library (the first screen) says it too.
    const failure = this.skills.loadFailure
    if (failure === null || !this.compact) {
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
    this.root.chooseLibrary(item === 'all' ? null : item.slice(4))
    if (this.compact) collectionView.deselectItem(indexPath, { animated: true })
  }
}
define('skills-library-view-controller', LibraryViewController)
