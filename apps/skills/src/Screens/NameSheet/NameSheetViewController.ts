import {
  NSCollectionLayoutSection,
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
  UIListContentConfiguration,
  UINavigationController,
  UITextField,
  UIViewController,
  define,
  type UITextFieldDelegate
} from 'uikit-lit'
import { LIMITS } from '../../lib/skill'
import type { SheetKind, Skills } from '../../lib/skills'

type Field = 'name' | 'description' | 'path'

/** A list cell hosting one `UITextField` (the Projects app's TextFieldCell). */
export class TextFieldCell extends UICollectionViewListCell {
  readonly textField = new UITextField()

  constructor() {
    super()
    this.textField.font = UIFont.preferredFont('body')
    this.textField.clearButtonMode = 'whileEditing'
    this.textField.translatesAutoresizingMaskIntoConstraints = false
    this.contentView.addSubview(this.textField)
    const margins = this.contentView.layoutMarginsGuide
    NSLayoutConstraint.activate([
      this.textField.leadingAnchor.constraint({ equalTo: margins.leadingAnchor }),
      this.textField.trailingAnchor.constraint({ equalTo: margins.trailingAnchor }),
      this.textField.topAnchor.constraint({ equalTo: margins.topAnchor }),
      this.textField.bottomAnchor.constraint({ equalTo: margins.bottomAnchor }),
      this.textField.heightAnchor.constraint({ greaterThanOrEqualToConstant: 28 })
    ])
  }
}
define('skills-text-field-cell', TextFieldCell)

const TITLES: Record<SheetKind, string> = { 'new-skill': 'New Skill', 'rename-skill': 'Rename Skill', 'new-file': 'New File', 'rename-file': 'Rename File' }

/**
 * A form sheet for a name or a path (story 004, 005): Cancel leading, the title, Add or Save trailing and available only
 * when the field is filled in and nothing is wrong with it. One sentence under the fields says what is wrong (in red),
 * else how to fill them in. Names and paths are identifiers: no capitalisation or correction. Return adds or saves.
 */
export class NameSheetViewController extends UIViewController implements UITextFieldDelegate {
  private collectionView!: UICollectionView
  private dataSource!: UICollectionViewDiffableDataSource<'fields', Field>
  readonly #confirmButton: UIBarButtonItem
  #unobserve: (() => void) | null = null
  readonly kind: SheetKind
  readonly #fields = new Map<Field, UITextField>()

  constructor(readonly skills: Skills) {
    super()
    this.kind = skills.sheet?.kind ?? 'new-skill'
    const confirm = this.kind === 'new-skill' || this.kind === 'new-file' ? 'Add' : 'Save'
    this.#confirmButton = new UIBarButtonItem({ title: confirm, style: 'done', primaryAction: new UIAction({ title: confirm, handler: () => void this.commit() }) })
  }

  /** Present the sheet for the window's open form: a form sheet at regular width, a page sheet in compact. */
  static present(skills: Skills, options: { from: UIViewController }): void {
    if (!skills.sheet) return
    const sheet = new NameSheetViewController(skills)
    const navigation = new UINavigationController(sheet)
    navigation.modalPresentationStyle = options.from.traitCollection.horizontalSizeClass === 'regular' ? 'formSheet' : 'pageSheet'
    navigation.isModalInPresentation = true
    void options.from.present(navigation, true)
  }

  private get fields(): Field[] {
    switch (this.kind) {
      case 'new-skill':
        return ['name', 'description']
      case 'rename-skill':
        return ['name']
      default:
        return ['path']
    }
  }

  override viewDidLoad(): void {
    super.viewDidLoad()
    this.title = TITLES[this.kind]
    this.view.backgroundColor = UIColor.systemGroupedBackground
    this.navigationItem.leftBarButtonItem = new UIBarButtonItem({ systemItem: 'cancel', primaryAction: new UIAction({ handler: () => this.skills.closeSheet() }) })
    this.navigationItem.rightBarButtonItem = this.#confirmButton
    this.collectionView = new UICollectionView({ collectionViewLayout: this.makeLayout() })
    this.collectionView.backgroundColor = UIColor.systemGroupedBackground
    this.view.addSubview(this.collectionView)
    this.configureDataSource()
    const snapshot = new NSDiffableDataSourceSnapshot<'fields', Field>()
    snapshot.appendSections(['fields'])
    snapshot.appendItems(this.fields)
    this.dataSource.apply(snapshot, false)
    this.skillsDidChange()
    this.#unobserve = this.skills.observe(() => this.skillsDidChange())
  }

  override viewDidAppear(animated: boolean): void {
    super.viewDidAppear(animated)
    this.#fields.get(this.fields[0]!)?.becomeFirstResponder()
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback()
    this.#unobserve?.()
    this.#unobserve = null
  }

  private makeLayout(): UICollectionViewCompositionalLayout {
    return new UICollectionViewCompositionalLayout((_index, environment) => {
      const configuration = new UICollectionLayoutListConfiguration('insetGrouped')
      configuration.footerMode = 'supplementary'
      return NSCollectionLayoutSection.list(configuration, environment)
    })
  }

  private configureDataSource(): void {
    const fieldRegistration = new UICollectionView.CellRegistration<TextFieldCell, Field>((cell, _indexPath, field) => {
      const textField = cell.textField
      const form = this.skills.sheet
      textField.placeholder = field === 'name' ? 'Name' : field === 'description' ? 'Description (optional)' : 'Path, like scripts/check.sh'
      textField.accessibilityLabel = field === 'name' ? 'Name' : field === 'description' ? 'Description' : 'Path'
      textField.text = form?.[field] ?? ''
      textField.autocapitalizationType = field === 'description' ? 'sentences' : 'none'
      textField.autocorrectionType = field === 'description' ? 'default' : 'no'
      textField.spellCheckingType = field === 'description' ? 'default' : 'no'
      textField.returnKeyType = 'done'
      textField.delegate = this
      textField.removeTarget(null, { action: null, for: 'allEvents' })
      textField.addAction(new UIAction({ handler: () => this.skills.setSheetField(field, textField.text ?? '') }), { for: 'editingChanged' })
      this.#fields.set(field, textField)
    }, TextFieldCell)
    this.dataSource = new UICollectionViewDiffableDataSource<'fields', Field>(this.collectionView, (collectionView, indexPath, field) =>
      collectionView.dequeueConfiguredReusableCell(fieldRegistration, indexPath, field)
    )
    const footerRegistration = new UICollectionView.SupplementaryRegistration<UICollectionViewListCell>(
      UICollectionView.elementKindSectionFooter,
      (footer) => this.configureFooter(footer)
    )
    this.dataSource.supplementaryViewProvider = (collectionView, _kind, indexPath) =>
      collectionView.dequeueConfiguredReusableSupplementary(footerRegistration, indexPath)
  }

  #footer: UICollectionViewListCell | null = null
  private configureFooter(footer: UICollectionViewListCell): void {
    this.#footer = footer
    const content = UIListContentConfiguration.footer()
    const error = this.skills.sheetError
    content.text = error ?? this.hint
    if (error !== null) content.textProperties.color = UIColor.systemRed
    footer.contentConfiguration = content
    footer.accessibilityLabel = content.text
  }

  private get hint(): string | null {
    switch (this.kind) {
      case 'new-skill':
        return `A skill is a folder with a SKILL.md. You can add files to it next. Names use up to ${LIMITS.name} letters, digits, “.”, “_” or “-”.`
      case 'rename-skill':
        return null
      default:
        return 'Use a path inside the skill, like scripts/check.sh.'
    }
  }

  private skillsDidChange(): void {
    if (!this.skills.sheet) {
      void this.navigationController?.dismiss(true)
      return
    }
    this.#confirmButton.isEnabled = this.skills.sheetCanSave
    const error = this.skills.sheetError
    const invalid: Field | null =
      error === null ? null : this.kind === 'new-skill' && (this.skills.sheet.description.length ?? 0) > LIMITS.description ? 'description' : this.fields[0]!
    for (const [field, textField] of this.#fields) textField.accessibilityValue = field === invalid ? 'invalid' : null
    if (this.#footer) this.configureFooter(this.#footer)
  }

  private async commit(): Promise<void> {
    await this.skills.commitSheet()
  }

  // MARK: - UITextFieldDelegate

  textFieldShouldReturn(_textField: UITextField): boolean {
    void this.commit()
    return false
  }
}
define('skills-name-sheet-view-controller', NameSheetViewController)
