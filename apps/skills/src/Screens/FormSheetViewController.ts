import {
  NSDiffableDataSourceSnapshot,
  NSLayoutConstraint,
  UIAction,
  UIBarButtonItem,
  UICollectionLayoutListConfiguration,
  UICollectionView,
  UICollectionViewCompositionalLayout,
  UICollectionViewDiffableDataSource,
  UICollectionViewListCell,
  UIColor,
  UIFont,
  UILabel,
  UIListContentConfiguration,
  UINavigationController,
  UITextField,
  UIViewController,
  define,
  type UITextFieldDelegate
} from 'uikit-lit'
import type { RootSplitViewController } from '../App/RootSplitViewController'
import { LIMITS } from '../lib/skill'
import type { SheetKind } from '../lib/skills'

type Field = 'name' | 'description' | 'path'

/** A row with a 104 pt label and a `UITextField` (no capitalisation, correction or spell checking) (`TextFieldCell`). */
export class TextFieldCell extends UICollectionViewListCell implements UITextFieldDelegate {
  readonly label = new UILabel()
  readonly field = new UITextField()
  onChange: ((text: string) => void) | null = null
  onReturn: (() => void) | null = null

  constructor() {
    super()
    this.label.font = UIFont.preferredFont('body')
    this.label.setContentHuggingPriority(1000, 'horizontal')
    this.field.font = UIFont.preferredFont('body')
    this.field.autocapitalizationType = 'none'
    this.field.autocorrectionType = 'no'
    this.field.spellCheckingType = 'no'
    this.field.clearButtonMode = 'whileEditing'
    this.field.delegate = this
    this.field.addAction(new UIAction({ handler: () => this.onChange?.(this.field.text ?? '') }), { for: 'editingChanged' })
    for (const v of [this.label, this.field]) {
      v.translatesAutoresizingMaskIntoConstraints = false
      this.contentView.addSubview(v)
    }
    const g = this.contentView.layoutMarginsGuide
    NSLayoutConstraint.activate([
      this.label.leadingAnchor.constraint({ equalTo: g.leadingAnchor }),
      this.label.centerYAnchor.constraint({ equalTo: this.contentView.centerYAnchor }),
      this.label.widthAnchor.constraint({ equalToConstant: 104 }),
      this.field.leadingAnchor.constraint({ equalTo: this.label.trailingAnchor, constant: 8 }),
      this.field.trailingAnchor.constraint({ equalTo: g.trailingAnchor }),
      this.field.topAnchor.constraint({ equalTo: this.contentView.topAnchor }),
      this.field.bottomAnchor.constraint({ equalTo: this.contentView.bottomAnchor }),
      this.field.heightAnchor.constraint({ greaterThanOrEqualToConstant: 44 })
    ])
  }

  configure(label: string, options: { text: string; placeholder: string; accessibilityLabel: string }): void {
    this.label.text = label
    this.field.text = options.text
    this.field.placeholder = options.placeholder
    this.field.accessibilityLabel = options.accessibilityLabel
  }

  textFieldShouldReturn(_textField: UITextField): boolean {
    this.onReturn?.()
    return false
  }
}
define('skills-text-field-cell', TextFieldCell)

const TITLES: Record<SheetKind, string> = { 'new-skill': 'New Skill', 'rename-skill': 'Rename Skill', 'new-file': 'New File', 'rename-file': 'Rename File' }

/**
 * New Skill, Rename Skill, New File, Rename File (`FormSheetViewController.swift`): a form sheet (540 × 340; the medium
 * and large detents on a phone) with an inset-grouped list of fields; Cancel, and Add or Save (done, enabled only when
 * valid). The hint, or the first error in red with the field's text red, is the section footer. Return confirms.
 */
export class FormSheetViewController extends UIViewController {
  readonly kind: SheetKind
  private collectionView!: UICollectionView
  private dataSource!: UICollectionViewDiffableDataSource<number, Field>
  #footer: UICollectionViewListCell | null = null
  readonly #fields = new Map<Field, UITextField>()
  readonly #confirmItem: UIBarButtonItem
  #unobserve: (() => void) | null = null

  constructor(readonly root: RootSplitViewController) {
    super()
    this.kind = root.skills.sheet?.kind ?? 'new-skill'
    const title = this.kind === 'new-skill' || this.kind === 'new-file' ? 'Add' : 'Save'
    this.#confirmItem = new UIBarButtonItem({ title, style: 'done', primaryAction: new UIAction({ title, handler: () => void this.confirm() }) })
  }

  private get skills() {
    return this.root.skills
  }

  static present(root: RootSplitViewController, options: { from: UINavigationController }): void {
    if (!root.skills.sheet) return
    const nav = new UINavigationController(new FormSheetViewController(root))
    nav.modalPresentationStyle = 'formSheet'
    nav.preferredContentSize = { width: 540, height: 340 }
    nav.sheetPresentationController.detents = ['medium', 'large']
    nav.sheetPresentationController.prefersGrabberVisible = false
    nav.isModalInPresentation = true
    void options.from.present(nav, true)
  }

  private get fields(): Field[] {
    return this.kind === 'new-skill' ? ['name', 'description'] : this.kind === 'rename-skill' ? ['name'] : ['path']
  }

  override viewDidLoad(): void {
    super.viewDidLoad()
    this.title = TITLES[this.kind]
    this.navigationItem.largeTitleDisplayMode = 'never'
    this.navigationItem.leftBarButtonItem = new UIBarButtonItem({ systemItem: 'cancel', primaryAction: new UIAction({ handler: () => this.skills.closeSheet() }) })
    this.navigationItem.rightBarButtonItem = this.#confirmItem
    const config = new UICollectionLayoutListConfiguration('insetGrouped')
    config.footerMode = 'supplementary'
    this.collectionView = new UICollectionView({ collectionViewLayout: UICollectionViewCompositionalLayout.list(config) })
    // A form's rows hold fields; the rows themselves do nothing on tap, so a finger on them gives no highlight.
    this.collectionView.allowsSelection = false
    this.view.addSubview(this.collectionView)

    const cell = new UICollectionView.CellRegistration<TextFieldCell, Field>((cell, _ip, f) => {
      const form = this.skills.sheet
      if (f === 'name') cell.configure('Name', { text: form?.name ?? '', placeholder: 'release-notes', accessibilityLabel: 'Name' })
      if (f === 'description') cell.configure('Description', { text: form?.description ?? '', placeholder: 'Optional', accessibilityLabel: 'Description' })
      if (f === 'path') cell.configure('Path', { text: form?.path ?? '', placeholder: 'scripts/check.sh', accessibilityLabel: 'Path' })
      cell.onChange = (t) => this.skills.setSheetField(f, t)
      cell.field.returnKeyType = 'done'
      cell.onReturn = () => void this.confirm()
      this.#fields.set(f, cell.field)
    }, TextFieldCell)
    const footer = new UICollectionView.SupplementaryRegistration<UICollectionViewListCell>(UICollectionView.elementKindSectionFooter, (v) => {
      this.#footer = v
      this.updateFooter()
    })
    this.dataSource = new UICollectionViewDiffableDataSource<number, Field>(this.collectionView, (cv, ip, item) => cv.dequeueConfiguredReusableCell(cell, ip, item))
    this.dataSource.supplementaryViewProvider = (cv, _k, ip) => cv.dequeueConfiguredReusableSupplementary(footer, ip)
    const snap = new NSDiffableDataSourceSnapshot<number, Field>()
    snap.appendSections([0])
    snap.appendItems(this.fields)
    this.dataSource.apply(snap, false)
    this.updateValidity()
    this.#unobserve = this.skills.observe(() => this.skillsChanged())
  }

  override viewDidAppear(animated: boolean): void {
    super.viewDidAppear(animated)
    // Focus goes to the first field when the sheet opens.
    this.#fields.get(this.fields[0]!)?.becomeFirstResponder()
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback()
    this.#unobserve?.()
    this.#unobserve = null
  }

  private skillsChanged(): void {
    if (!this.skills.sheet) {
      void this.navigationController?.dismiss(true)
      return
    }
    this.updateValidity()
    this.updateFooter()
  }

  private updateValidity(): void {
    const form = this.skills.sheet
    this.#confirmItem.isEnabled = this.skills.sheetCanSave
    const error = this.skills.sheetError
    const descriptionBad = error !== null && this.kind === 'new-skill' && (form?.description.length ?? 0) > LIMITS.description
    const first = this.#fields.get('name') ?? this.#fields.get('path')
    if (first) first.textColor = error !== null && !descriptionBad ? UIColor.systemRed : UIColor.label
    const description = this.#fields.get('description')
    if (description) description.textColor = descriptionBad ? UIColor.systemRed : UIColor.label
  }

  private updateFooter(): void {
    const v = this.#footer
    if (!v) return
    const c = UIListContentConfiguration.footer()
    const error = this.skills.sheetError
    if (error !== null) {
      c.text = error
      c.textProperties.color = UIColor.systemRed
      v.accessibilityLabel = `Error: ${error}`
    } else {
      c.text =
        this.kind === 'new-skill'
          ? 'A skill is a folder with a SKILL.md. You can add files to it next.'
          : this.kind === 'rename-skill'
            ? 'Agents given this skill earlier keep their copy.'
            : 'Use a path inside the skill, like scripts/check.sh.'
      v.accessibilityLabel = c.text
    }
    v.contentConfiguration = c
  }

  private async confirm(): Promise<void> {
    if (!this.skills.sheetCanSave) return
    await this.skills.commitSheet()
  }
}
define('skills-form-sheet-view-controller', FormSheetViewController)
