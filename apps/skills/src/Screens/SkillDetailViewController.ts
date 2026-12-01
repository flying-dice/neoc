import {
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
  type IndexPath,
  type UICollectionViewDelegate,
  type UICollectionViewListCell,
  type UIContentUnavailableConfigurationState,
  type UIMenuElement
} from 'uikit-lit'
import { HostBridge } from '../App/HostBridge'
import type { RootSplitViewController } from '../App/RootSplitViewController'
import { copyText } from '../lib/clipboard'
import { SKILL_MD, fileOf, frontMatter, glyphOf, isMarkdown, keyLabel, linesOf, othersOf, tagsOf } from '../lib/skill'
import { MarkdownView, SourceLinesView, wrappingLabel, Fonts } from '../Shared/MarkdownView'
import { BodyCell, SegmentCell, TagsCell, ToastView } from '../Shared/Pieces'
import { NSAttributedString } from 'uikit-lit'

type Section = 'control' | 'properties' | 'files' | 'body'
/** `segmented` · `prop:<index>` · `tags` · `file:<path>` · `addFile` · `body` */
type Item = 'segmented' | `prop:${number}` | 'tags' | `file:${string}` | 'addFile' | 'body'

/**
 * The open skill (its SKILL.md), or one of its files pushed on top (`SkillDetailViewController.swift`): one collection
 * view of inset-grouped list sections on systemBackground — the Preview and Source switch, Properties (value cells,
 * the tags as chips), Files (subtitle cells, middle truncation, Add File… in the tint), then the text in a clear cell.
 * Copy (regular width only), Edit and More in the bar.
 */
export class SkillDetailViewController extends UIViewController implements UICollectionViewDelegate {
  readonly filePath: string | null
  readonly compact: boolean
  private collectionView!: UICollectionView
  private dataSource!: UICollectionViewDiffableDataSource<Section, Item>
  #unobserve: (() => void) | null = null
  #body: { key: string; view: MarkdownView | SourceLinesView | ReturnType<typeof wrappingLabel> } | null = null

  constructor(
    readonly root: RootSplitViewController,
    options: { filePath: string | null; compact: boolean }
  ) {
    super()
    this.filePath = options.filePath
    this.compact = options.compact
  }

  private get skills() {
    return this.root.skills
  }
  private get skill() {
    return this.skills.skill
  }
  private get file(): VosApp.Skills.SkillFile | null {
    const s = this.skill
    return s ? (fileOf(s, this.filePath ?? SKILL_MD) ?? null) : null
  }
  private get isSkillFile(): boolean {
    return this.filePath === null
  }

  override viewDidLoad(): void {
    super.viewDidLoad()
    this.navigationItem.largeTitleDisplayMode = 'never'
    this.view.backgroundColor = UIColor.systemBackground
    const layout = new UICollectionViewCompositionalLayout((index, environment) => {
      const section = this.dataSource?.sectionIdentifier(index) ?? 'body'
      const c = new UICollectionLayoutListConfiguration('insetGrouped')
      c.backgroundColor = UIColor.systemBackground
      if (section === 'control' || section === 'body') c.showsSeparators = false
      if (section === 'properties') {
        c.headerMode = 'supplementary'
        c.footerMode = frontMatter(this.file?.text ?? '').props.length === 0 ? 'supplementary' : 'none'
      }
      if (section === 'files') {
        c.headerMode = 'supplementary'
        c.footerMode = 'supplementary'
      }
      const s = NSCollectionLayoutSection.list(c, environment)
      if (section === 'control') s.contentInsets = { ...s.contentInsets, bottom: 0 }
      return s
    })
    this.collectionView = new UICollectionView({ collectionViewLayout: layout })
    this.collectionView.backgroundColor = UIColor.systemBackground
    this.collectionView.delegate = this
    this.view.addSubview(this.collectionView)

    const card = (): UIBackgroundConfiguration => {
      const bg = UIBackgroundConfiguration.listCell()
      bg.backgroundColor = UIColor.secondarySystemBackground
      return bg
    }
    const segmentCell = new UICollectionView.CellRegistration<SegmentCell, Item>((cell) => {
      cell.configure(['Preview', 'Source'], { selected: this.skills.tab === 'source' ? 1 : 0, label: 'Preview or source', onChange: (i) => (this.skills.tab = i === 1 ? 'source' : 'preview') })
    }, SegmentCell)
    const propCell = new UICollectionView.CellRegistration<UICollectionViewListCell, Item>((cell, _ip, item) => {
      const f = this.file
      if (!f) return
      const [k, v] = frontMatter(f.text).props[Number(item.slice(5))] ?? ['', '']
      const c = UIListContentConfiguration.valueCell()
      c.text = keyLabel(k)
      c.secondaryText = k === 'version' ? `v${v}` : v
      c.secondaryTextProperties.numberOfLines = 0
      cell.contentConfiguration = c
      cell.backgroundConfiguration = card()
    })
    const tagsCell = new UICollectionView.CellRegistration<TagsCell, Item>((cell) => {
      const f = this.file
      if (!f) return
      cell.configure(tagsOf(f.text), (t) => this.root.chooseLibrary(t))
      cell.backgroundConfiguration = card()
    }, TagsCell)
    const fileCell = new UICollectionView.CellRegistration<UICollectionViewListCell, Item>((cell, _ip, item) => {
      const path = item.slice(5)
      const f = this.skill?.files.find((x) => x.path === path)
      if (!f) return
      const c = UIListContentConfiguration.subtitleCell()
      c.image = glyphOf(path)
      c.text = path
      c.textProperties.numberOfLines = 1
      c.textProperties.lineBreakMode = 'byTruncatingMiddle' // keeps the ending (.md) of a long name (decision 009)
      c.secondaryText = linesOf(f)
      cell.contentConfiguration = c
      cell.accessories = [UICellAccessory.disclosureIndicator()]
      cell.backgroundConfiguration = card()
    })
    const addCell = new UICollectionView.CellRegistration<UICollectionViewListCell, Item>((cell) => {
      const c = UIListContentConfiguration.cell()
      c.image = 'plus.circle.fill'
      c.text = 'Add File…'
      c.textProperties.color = UIColor.tintColor
      cell.contentConfiguration = c
      cell.backgroundConfiguration = card()
    })
    const bodyCell = new UICollectionView.CellRegistration<BodyCell, Item>((cell) => {
      const view = this.bodyView()
      if (view) cell.set(view)
    }, BodyCell)
    this.dataSource = new UICollectionViewDiffableDataSource<Section, Item>(this.collectionView, (cv, ip, item) => {
      if (item === 'segmented') return cv.dequeueConfiguredReusableCell(segmentCell, ip, item)
      if (item === 'tags') return cv.dequeueConfiguredReusableCell(tagsCell, ip, item)
      if (item === 'addFile') return cv.dequeueConfiguredReusableCell(addCell, ip, item)
      if (item === 'body') return cv.dequeueConfiguredReusableCell(bodyCell, ip, item)
      if (item.startsWith('prop:')) return cv.dequeueConfiguredReusableCell(propCell, ip, item)
      return cv.dequeueConfiguredReusableCell(fileCell, ip, item)
    })
    const header = new UICollectionView.SupplementaryRegistration<UICollectionViewListCell>(UICollectionView.elementKindSectionHeader, (v, _k, ip) => {
      const c = UIListContentConfiguration.header()
      c.text = this.dataSource.sectionIdentifier(ip.section) === 'properties' ? 'Properties' : 'Files'
      v.contentConfiguration = c
      v.accessibilityTraits = ['header']
    })
    const footer = new UICollectionView.SupplementaryRegistration<UICollectionViewListCell>(UICollectionView.elementKindSectionFooter, (v, _k, ip) => {
      const c = UIListContentConfiguration.footer()
      c.text =
        this.dataSource.sectionIdentifier(ip.section) === 'properties'
          ? 'SKILL.md has no front matter. Add a description there to show it in the list.'
          : 'Agents given this skill earlier keep their copy.'
      v.contentConfiguration = c
    })
    this.dataSource.supplementaryViewProvider = (cv, kind, ip) =>
      kind === UICollectionView.elementKindSectionHeader ? cv.dequeueConfiguredReusableSupplementary(header, ip) : cv.dequeueConfiguredReusableSupplementary(footer, ip)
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
    // Back from a file returns to SKILL.md.
    if (this.filePath !== null && this.skills.file?.path === this.filePath) this.skills.open(SKILL_MD)
  }

  override viewWillAppear(animated: boolean): void {
    super.viewWillAppear(animated)
    if (this.compact && this.isSkillFile && this.skills.skill && this.skills.column !== 'detail') this.skills.column = 'detail'
  }

  /** The text of the file: rendered Markdown (SKILL.md without its front matter), or its lines. */
  private bodyView() {
    const f = this.file
    if (!f) return null
    const source = this.skills.tab === 'source' || (!this.isSkillFile && !isMarkdown(f.path))
    const key = `${source}\u0000${f.text}`
    if (this.#body?.key === key) return this.#body.view
    const view = source
      ? f.text === ''
        ? wrappingLabel(new NSAttributedString('This file is empty.', { font: Fonts.mono, foregroundColor: UIColor.secondaryLabel }))
        : new SourceLinesView(f.text)
      : new MarkdownView(this.isSkillFile ? frontMatter(f.text).body : f.text)
    this.#body = { key, view }
    return view
  }

  private reload(): void {
    if (!this.dataSource) return
    const s = this.skill
    const f = this.file
    if (!s || !f) {
      this.title = ''
      this.navigationItem.rightBarButtonItems = []
      this.dataSource.apply(new NSDiffableDataSourceSnapshot(), false)
      this.setNeedsUpdateContentUnavailableConfiguration()
      if ((this.filePath !== null || this.compact) && this.navigationController?.topViewController === this) void this.navigationController.popViewController(true)
      return
    }
    if (this.filePath !== null && this.skills.file?.path !== this.filePath) {
      if (this.navigationController?.topViewController === this) void this.navigationController.popViewController(true)
      return
    }
    this.title = this.isSkillFile ? s.name : f.path
    this.updateBarItems()
    const snap = new NSDiffableDataSourceSnapshot<Section, Item>()
    if (this.isSkillFile || isMarkdown(f.path)) {
      snap.appendSections(['control'])
      snap.appendItems(['segmented'], 'control')
    }
    if (this.isSkillFile) {
      const props = frontMatter(f.text).props
      if (this.skills.tab === 'preview') {
        snap.appendSections(['properties'])
        snap.appendItems(props.map(([k], i) => (k === 'tags' ? 'tags' : (`prop:${i}` as Item))), 'properties')
      }
      snap.appendSections(['files'])
      snap.appendItems([...othersOf(s).map((x) => `file:${x.path}` as Item), 'addFile'], 'files')
    }
    snap.appendSections(['body'])
    snap.appendItems(['body'], 'body')
    snap.reconfigureItems(snap.itemIdentifiers)
    this.dataSource.apply(snap, false)
    this.setNeedsUpdateContentUnavailableConfiguration()
  }

  override updateContentUnavailableConfiguration(_state: UIContentUnavailableConfigurationState): void {
    const skills = this.skills
    if (!this.skill && this.isSkillFile && skills.skills.length > 0 && skills.loadFailure === null && skills.loaded) {
      const c = UIContentUnavailableConfiguration.empty()
      c.image = 'bolt'
      c.text = 'No Skill Selected'
      c.secondaryText = 'Choose a skill to read it.'
      this.contentUnavailableConfiguration = c
    } else this.contentUnavailableConfiguration = null
  }

  private updateBarItems(): void {
    const copy = new UIAction({ title: 'Copy', image: 'doc.on.doc', handler: () => void this.copyText() })
    const children: UIMenuElement[] = this.compact ? [copy] : []
    if (this.isSkillFile) {
      children.push(
        new UIAction({ title: 'Add File…', image: 'plus', handler: () => this.presentSheet('new-file') }),
        new UIAction({ title: 'Rename Skill…', image: 'pencil', handler: () => this.presentSheet('rename-skill') }),
        new UIAction({ title: 'Delete Skill', image: 'trash', attributes: ['destructive'], handler: () => this.askDelete() })
      )
    } else {
      children.push(
        new UIAction({ title: 'Rename File…', image: 'pencil', handler: () => this.presentSheet('rename-file') }),
        new UIAction({ title: 'Delete File', image: 'trash', attributes: ['destructive'], handler: () => this.askDelete() })
      )
    }
    const more = new UIBarButtonItem({ image: 'ellipsis.circle', menu: new UIMenu({ children }) })
    more.accessibilityLabel = this.isSkillFile ? 'More for skill' : 'More for file'
    const edit = new UIBarButtonItem({ title: 'Edit', primaryAction: new UIAction({ title: 'Edit', handler: () => this.edit() }) })
    const items = [more, edit]
    if (!this.compact) {
      const copyItem = new UIBarButtonItem({ image: 'doc.on.doc', primaryAction: new UIAction({ handler: () => void this.copyText() }) })
      copyItem.accessibilityLabel = 'Copy'
      items.push(copyItem)
    }
    this.navigationItem.rightBarButtonItems = items
  }

  private edit(): void {
    if (this.skills.file?.path !== (this.filePath ?? SKILL_MD)) this.skills.open(this.filePath ?? SKILL_MD)
    // The split view controller presents the editor for the draft.
    this.skills.startEdit()
  }

  private presentSheet(kind: 'new-file' | 'rename-skill' | 'rename-file'): void {
    this.skills.openSheet(kind)
    if (this.skills.sheet) this.root.presentSheet()
  }

  private askDelete(): void {
    if (this.isSkillFile) this.skills.askDeleteSkill()
    else this.skills.askDeleteFile()
    this.root.presentAlert()
  }

  async copyText(): Promise<void> {
    const f = this.file
    if (!f) return
    try {
      await copyText(f.text)
      this.showCopied()
    } catch (error) {
      HostBridge.warn('could not copy the file’s text', { error: String(error), path: f.path })
      this.skills.notice = { title: 'Couldn’t Copy', message: 'This window isn’t allowed to use the clipboard. Select the text and copy it instead.' }
    }
  }

  showCopied(options: { stays?: boolean } = {}): void {
    ToastView.show('Copied', { in: this.view, stays: options.stays })
  }

  // MARK: - UICollectionViewDelegate

  /**
   * Only the rows that act (a file, Add File…) light up under a finger: the segmented row, the properties and the body
   * do nothing on tap, so touching them gives no feedback. The reference leaves this to `shouldSelectItemAt`, which in
   * UIKit still highlights the row on touch-down.
   */
  shouldHighlightItemAt(cv: UICollectionView, indexPath: IndexPath): boolean {
    return this.shouldSelectItemAt(cv, indexPath)
  }

  shouldSelectItemAt(_cv: UICollectionView, indexPath: IndexPath): boolean {
    const item = this.dataSource.itemIdentifier(indexPath)
    return item === 'addFile' || (item?.startsWith('file:') ?? false)
  }

  didSelectItemAt(cv: UICollectionView, indexPath: IndexPath): void {
    cv.deselectItem(indexPath, { animated: true })
    const item = this.dataSource.itemIdentifier(indexPath)
    if (item === 'addFile') this.presentSheet('new-file')
    else if (item?.startsWith('file:')) this.root.openFile(item.slice(5), this)
  }
}
define('skills-skill-detail-view-controller', SkillDetailViewController)
