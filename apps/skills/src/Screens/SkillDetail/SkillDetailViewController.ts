import {
  IndexPath,
  NSCollectionLayoutSection,
  NSDiffableDataSourceSnapshot,
  UIAction,
  UIBackgroundConfiguration,
  UIBarButtonItem,
  UICellAccessory,
  UICollectionLayoutListConfiguration,
  UICollectionView,
  UICollectionViewCompositionalLayout,
  UICollectionViewDiffableDataSource,
  UIColor,
  UIContentUnavailableConfiguration,
  UIListContentConfiguration,
  UIMenu,
  UIViewController,
  define,
  type UICollectionViewDelegate,
  type UICollectionViewListCell,
  type UIContentUnavailableConfigurationState
} from 'uikit-lit'
import { HostBridge } from '../../App/HostBridge'
import { copyText } from '../../lib/clipboard'
import { SKILL_MD, fileOf, frontMatter, glyphOf, isMarkdown, keyLabel, linesOf, othersOf, tagsOf } from '../../lib/skill'
import type { Skills } from '../../lib/skills'
import { Alerts } from '../../Shared/Alerts'
import { MarkdownView } from '../../Shared/MarkdownView'
import { SourceView } from '../../Shared/SourceView'
import { Toast } from '../../Shared/Toast'
import { NameSheetViewController } from '../NameSheet/NameSheetViewController'
import { BodyCell, PropertyCell, SegmentedControlCell } from './DetailCells'

type Section = 'switch' | 'properties' | 'files' | 'body'
/** `tabs` · `prop:<index>` · `noFrontMatter` · `file:<path>` · `addFile` · `body` */
type Item = 'tabs' | `prop:${number}` | `file:${string}` | 'addFile' | 'body'

/**
 * The open skill (its SKILL.md), or one of its files pushed on top (story 002): Copy, Edit and More in the bar; a
 * Preview and Source switch; Properties (the front matter) and Files as cards on the reading ground; then the text,
 * rendered or numbered (decision 010). On Source, Files comes first and the text follows, so the cards never move.
 * Nothing here can be typed into: Edit opens the editor.
 */
export class SkillDetailViewController extends UIViewController implements UICollectionViewDelegate {
  readonly path: string
  readonly compact: boolean
  private collectionView!: UICollectionView
  private dataSource!: UICollectionViewDiffableDataSource<Section, Item>
  #unobserve: (() => void) | null = null
  /** The body view, rebuilt only when what it shows changes. */
  #body: { key: string; view: MarkdownView | SourceView } | null = null
  readonly #editButton = new UIBarButtonItem({ title: 'Edit', primaryAction: new UIAction({ title: 'Edit', handler: () => this.edit() }) })
  readonly #copyButton = new UIBarButtonItem({ image: 'document.on.document', primaryAction: new UIAction({ title: 'Copy', handler: () => void this.copy() }) })
  readonly #moreButton = new UIBarButtonItem({ image: 'ellipsis.circle' })

  constructor(
    readonly skills: Skills,
    options: { path: string; compact: boolean }
  ) {
    super()
    this.path = options.path
    this.compact = options.compact
  }

  /** This screen is the skill itself (its SKILL.md), not one of its files. */
  get isSkill(): boolean {
    return this.path === SKILL_MD
  }

  override viewDidLoad(): void {
    super.viewDidLoad()
    this.navigationItem.largeTitleDisplayMode = 'never'
    this.view.backgroundColor = UIColor.systemBackground
    this.#copyButton.accessibilityLabel = 'Copy'
    this.#moreButton.accessibilityLabel = this.isSkill ? 'More for skill' : 'More for file'
    this.collectionView = new UICollectionView({ collectionViewLayout: this.makeLayout() })
    this.collectionView.backgroundColor = UIColor.systemBackground
    this.collectionView.delegate = this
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

  /** Back on the skill from one of its files: the skill's SKILL.md is open again. */
  override viewDidAppear(animated: boolean): void {
    super.viewDidAppear(animated)
    const file = this.skills.file?.path
    if (this.skills.skill && file !== undefined && file !== this.path) this.skills.open(this.path)
    else if (this.compact && this.skills.column !== 'detail' && this.skills.skill) this.skills.column = 'detail'
  }

  private makeLayout(): UICollectionViewCompositionalLayout {
    return new UICollectionViewCompositionalLayout((index, environment) => {
      const section = this.dataSource?.sectionIdentifier(index) ?? 'body'
      const card = section === 'properties' || section === 'files'
      const configuration = new UICollectionLayoutListConfiguration(card ? 'insetGrouped' : 'plain')
      configuration.backgroundColor = UIColor.clear
      configuration.showsSeparators = card
      configuration.headerMode = card ? 'supplementary' : 'none'
      configuration.footerMode = section === 'files' || (section === 'properties' && this.frontMatterProps().length === 0) ? 'supplementary' : 'none'
      return NSCollectionLayoutSection.list(configuration, environment)
    })
  }

  /** The cards are grey on the white ground (decision 010). */
  private static cardBackground(): UIBackgroundConfiguration {
    const background = UIBackgroundConfiguration.listCell()
    background.backgroundColor = UIColor.secondarySystemBackground
    return background
  }

  private frontMatterProps(): [string, string][] {
    const file = this.file
    return file && this.isSkill ? frontMatter(file.text).props : []
  }

  private get file(): VosApp.Skills.SkillFile | null {
    const skill = this.skills.skill
    return skill ? (fileOf(skill, this.path) ?? null) : null
  }

  private get readable(): boolean {
    return this.isSkill || isMarkdown(this.path)
  }

  private get showsSource(): boolean {
    return !this.readable || this.skills.tab === 'source'
  }

  private configureDataSource(): void {
    const tabsRegistration = new UICollectionView.CellRegistration<SegmentedControlCell, Item>(
      (cell) => {
        cell.configure(
          [
            new UIAction({ title: 'Preview', handler: () => (this.skills.tab = 'preview') }),
            new UIAction({ title: 'Source', handler: () => (this.skills.tab = 'source') })
          ],
          { selectedIndex: this.skills.tab === 'source' ? 1 : 0, accessibilityLabel: this.isSkill ? 'Show the skill as' : 'Show the file as' }
        )
      },
      SegmentedControlCell
    )
    const propertyRegistration = new UICollectionView.CellRegistration<PropertyCell, Item>(
      (cell, _indexPath, item) => {
        const [key, value] = this.frontMatterProps()[Number(item.slice(5))] ?? ['', '']
        const file = this.file
        if (key === 'tags' && file) cell.configure(keyLabel(key), tagsOf(file.text))
        else cell.configure(keyLabel(key), key === 'version' && value !== '' ? `v${value}` : value)
        cell.backgroundConfiguration = SkillDetailViewController.cardBackground()
      },
      PropertyCell
    )
    const rowRegistration = new UICollectionView.CellRegistration<UICollectionViewListCell, Item>((cell, _indexPath, item) => {
      const content = UIListContentConfiguration.subtitleCell()
      if (item === 'addFile') {
        content.text = 'Add File…'
        content.textProperties.color = UIColor.tintColor
        content.image = 'plus.circle.fill'
        cell.accessories = []
      } else {
        const path = item.slice(5)
        const file = this.skills.skill?.files.find((f) => f.path === path)
        content.text = path
        content.textProperties.numberOfLines = 1
        content.textProperties.lineBreakMode = 'byTruncatingMiddle'
        content.secondaryText = file ? linesOf(file) : null
        content.image = glyphOf(path)
        cell.accessories = [UICellAccessory.disclosureIndicator()]
      }
      cell.contentConfiguration = content
      cell.backgroundConfiguration = SkillDetailViewController.cardBackground()
    })
    const bodyRegistration = new UICollectionView.CellRegistration<BodyCell, Item>((cell) => {
      const body = this.bodyView()
      if (body) cell.body = body
    }, BodyCell)

    this.dataSource = new UICollectionViewDiffableDataSource<Section, Item>(this.collectionView, (collectionView, indexPath, item) => {
      if (item === 'tabs') return collectionView.dequeueConfiguredReusableCell(tabsRegistration, indexPath, item)
      if (item === 'body') return collectionView.dequeueConfiguredReusableCell(bodyRegistration, indexPath, item)
      if (item.startsWith('prop:')) return collectionView.dequeueConfiguredReusableCell(propertyRegistration, indexPath, item)
      return collectionView.dequeueConfiguredReusableCell(rowRegistration, indexPath, item)
    })

    const headerRegistration = new UICollectionView.SupplementaryRegistration<UICollectionViewListCell>(
      UICollectionView.elementKindSectionHeader,
      (header, _kind, indexPath) => {
        const content = UIListContentConfiguration.header()
        content.text = this.dataSource.sectionIdentifier(indexPath.section) === 'files' ? 'Files' : 'Properties'
        header.contentConfiguration = content
        header.accessibilityTraits = ['header']
      }
    )
    const footerRegistration = new UICollectionView.SupplementaryRegistration<UICollectionViewListCell>(
      UICollectionView.elementKindSectionFooter,
      (footer, _kind, indexPath) => {
        const content = UIListContentConfiguration.footer()
        content.text =
          this.dataSource.sectionIdentifier(indexPath.section) === 'files'
            ? 'Agents given this skill earlier keep their copy.'
            : 'SKILL.md has no front matter. Add a description there to show it in the list.'
        footer.contentConfiguration = content
      }
    )
    this.dataSource.supplementaryViewProvider = (collectionView, kind, indexPath) =>
      kind === UICollectionView.elementKindSectionHeader
        ? collectionView.dequeueConfiguredReusableSupplementary(headerRegistration, indexPath)
        : collectionView.dequeueConfiguredReusableSupplementary(footerRegistration, indexPath)
  }

  /** The text of the file: rendered Markdown (SKILL.md without its front matter), or numbered source. */
  private bodyView(): MarkdownView | SourceView | null {
    const file = this.file
    if (!file) return null
    const source = this.showsSource
    const key = `${source ? 'source' : 'preview'}\u0000${file.text}`
    if (this.#body?.key === key) return this.#body.view
    const view = source
      ? new SourceView(file.text, { accessibilityLabel: `Source of ${file.path}` })
      : new MarkdownView(this.isSkill ? frontMatter(file.text).body : file.text)
    this.#body = { key, view }
    return view
  }

  private skillsDidChange(): void {
    const skill = this.skills.skill
    const file = this.file
    // A file renamed or removed elsewhere, or a skill closed: this pushed screen goes.
    if (!this.isSkill && (!skill || !file || this.skills.file?.path !== this.path)) {
      if (this.navigationController?.topViewController === this) void this.navigationController.popViewController(true)
      return
    }
    if (this.compact && !skill && this.navigationController?.topViewController === this) {
      void this.navigationController.popViewController(true)
      return
    }
    this.title = !skill || !file ? '' : this.isSkill ? skill.name : file.path
    this.updateBarItems()
    const snapshot = new NSDiffableDataSourceSnapshot<Section, Item>()
    if (skill && file) {
      if (this.readable) {
        snapshot.appendSections(['switch'])
        snapshot.appendItems(['tabs'], 'switch')
      }
      if (this.isSkill && !this.showsSource) {
        snapshot.appendSections(['properties'])
        snapshot.appendItems(
          this.frontMatterProps().map((_, i) => `prop:${i}` as Item),
          'properties'
        )
      }
      if (this.isSkill) {
        snapshot.appendSections(['files'])
        snapshot.appendItems([...othersOf(skill).map((f) => `file:${f.path}` as Item), 'addFile'], 'files')
      }
      snapshot.appendSections(['body'])
      snapshot.appendItems(['body'], 'body')
    }
    snapshot.reconfigureItems(snapshot.itemIdentifiers)
    this.dataSource.apply(snapshot, false)
    // A skill opened here from the list starts at the top (Swift: scrollToItem on a new skill).
    this.setNeedsUpdateContentUnavailableConfiguration()
  }

  private updateBarItems(): void {
    const skill = this.skills.skill
    if (!skill || !this.file) {
      this.navigationItem.rightBarButtonItems = []
      return
    }
    const copy = new UIAction({ title: 'Copy', image: 'document.on.document', handler: () => void this.copy() })
    const items = this.isSkill
      ? [
          new UIMenu({ options: ['displayInline'], children: this.compact ? [copy] : [] }),
          new UIAction({ title: 'Add File…', image: 'plus', handler: () => this.presentSheet('new-file') }),
          new UIAction({ title: 'Rename Skill…', image: 'pencil', handler: () => this.presentSheet('rename-skill') }),
          new UIAction({ title: 'Delete Skill', image: 'trash', attributes: ['destructive'], handler: () => this.askDelete() })
        ]
      : [
          new UIMenu({ options: ['displayInline'], children: this.compact ? [copy] : [] }),
          new UIAction({ title: 'Rename File…', image: 'pencil', handler: () => this.presentSheet('rename-file') }),
          new UIAction({ title: 'Delete File', image: 'trash', attributes: ['destructive'], handler: () => this.askDelete() })
        ]
    this.#moreButton.menu = new UIMenu({ children: items })
    // Copy is a button when wide and an item of More when narrow, so the back button keeps its room (design: Develop).
    this.navigationItem.rightBarButtonItems = this.compact ? [this.#moreButton, this.#editButton] : [this.#moreButton, this.#editButton, this.#copyButton]
  }

  override updateContentUnavailableConfiguration(_state: UIContentUnavailableConfigurationState): void {
    if (this.skills.skill || !this.skills.loaded || this.skills.skills.length === 0) {
      this.contentUnavailableConfiguration = null
      return
    }
    const configuration = UIContentUnavailableConfiguration.empty()
    configuration.image = 'bolt'
    configuration.text = 'No Skill Selected'
    configuration.secondaryText = 'Choose a skill to read it.'
    this.contentUnavailableConfiguration = configuration
  }

  // MARK: - Actions

  edit(): void {
    if (!this.file) return
    // The split view controller presents the editor for the draft (also for a file just added).
    this.skills.startEdit()
  }

  private presentSheet(kind: 'new-file' | 'rename-skill' | 'rename-file'): void {
    this.skills.openSheet(kind)
    if (this.skills.sheet) NameSheetViewController.present(this.skills, { from: this })
  }

  private askDelete(): void {
    if (this.isSkill) this.skills.askDeleteSkill()
    else this.skills.askDeleteFile()
    Alerts.presentDeleteConfirmation(this.skills, { from: this })
  }

  /** Copy the shown file's text, and say so briefly (shown and announced). */
  async copy(): Promise<void> {
    const file = this.file
    if (!file) return
    try {
      await copyText(file.text)
      Toast.show('Copied', { in: this.view })
    } catch (error) {
      HostBridge.warn('could not copy the file’s text', { error: String(error), path: file.path })
      this.skills.notice = { title: 'Couldn’t Copy', message: 'This window isn’t allowed to use the clipboard. Select the text and copy it instead.' }
    }
  }

  // MARK: - UICollectionViewDelegate

  shouldSelectItemAt(_collectionView: UICollectionView, indexPath: IndexPath): boolean {
    const item = this.dataSource.itemIdentifier(indexPath)
    return item !== null && (item === 'addFile' || item.startsWith('file:'))
  }

  didSelectItemAt(collectionView: UICollectionView, indexPath: IndexPath): void {
    const item = this.dataSource.itemIdentifier(indexPath)
    collectionView.deselectItem(indexPath, { animated: true })
    if (item === 'addFile') {
      this.presentSheet('new-file')
    } else if (item?.startsWith('file:')) {
      const path = item.slice(5)
      this.skills.open(path)
      void this.navigationController?.pushViewController(new SkillDetailViewController(this.skills, { path, compact: this.compact }), true)
    }
  }
}
define('skills-skill-detail-view-controller', SkillDetailViewController)
