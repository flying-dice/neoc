import {
  NSLayoutConstraint,
  UIAction,
  UIBarButtonItem,
  UIColor,
  UIFont,
  UIImageView,
  UIKeyCommand,
  UILabel,
  UINavigationController,
  UIScrollView,
  UISegmentedControl,
  UIStackView,
  UITextView,
  UIViewController,
  define,
  type UITextViewDelegate
} from 'uikit-lit'
import { SKILL_MD, frontMatter, isMarkdown } from '../../lib/skill'
import type { Skills } from '../../lib/skills'
import { Alerts } from '../../Shared/Alerts'
import { MarkdownView } from '../../Shared/MarkdownView'

/**
 * The full-window editor of one file (story 011, decisions 003 and 006): Cancel, the path and Save in the bar; Write and
 * Preview for Markdown; the text in SF Mono with no smart punctuation; a footer with the counts that says instead why
 * Save is unavailable. A refused save shows a banner above the text and keeps it; typing clears the banner.
 */
export class EditorViewController extends UIViewController implements UITextViewDelegate {
  static current: EditorViewController | null = null

  readonly textView = new UITextView()
  readonly #segments = new UISegmentedControl()
  readonly #banner = new UIStackView()
  readonly #bannerLabel = new UILabel()
  readonly #footer = new UILabel()
  readonly #preview = new UIScrollView()
  readonly #stack = new UIStackView()
  readonly #cancelButton: UIBarButtonItem
  readonly #saveButton: UIBarButtonItem
  #previewKey: string | null = null
  #unobserve: (() => void) | null = null

  constructor(readonly skills: Skills) {
    super()
    this.#cancelButton = new UIBarButtonItem({ systemItem: 'cancel', primaryAction: new UIAction({ handler: () => this.cancel() }) })
    this.#saveButton = new UIBarButtonItem({ title: 'Save', style: 'done', primaryAction: new UIAction({ title: 'Save', handler: () => void this.skills.saveEditor() }) })
  }

  /** Present the editor of the window's draft, full screen, once whatever is presented has gone. */
  static present(skills: Skills, options: { from: UIViewController | UINavigationController }): void {
    if (!skills.editor || EditorViewController.current) return
    const editor = new EditorViewController(skills)
    EditorViewController.current = editor
    const navigation = new UINavigationController(editor)
    navigation.modalPresentationStyle = 'fullScreen'
    const attempt = (tries: number): void => {
      if (options.from.presentedViewController && tries > 0) {
        setTimeout(() => attempt(tries - 1), 100)
        return
      }
      void options.from.present(navigation, true)
    }
    attempt(20)
  }

  override viewDidLoad(): void {
    super.viewDidLoad()
    const draft = this.skills.editor
    this.title = draft?.path ?? ''
    this.view.backgroundColor = UIColor.systemBackground
    this.navigationItem.leftBarButtonItem = this.#cancelButton
    this.navigationItem.rightBarButtonItem = this.#saveButton

    this.#segments.insertSegment({ action: new UIAction({ title: 'Write', handler: () => this.skills.setPreview(false) }), at: 0, animated: false })
    this.#segments.insertSegment({ action: new UIAction({ title: 'Preview', handler: () => this.skills.setPreview(true) }), at: 1, animated: false })
    this.#segments.selectedSegmentIndex = 0
    this.#segments.accessibilityLabel = `Write or preview ${draft?.path ?? ''}`
    this.#segments.isHidden = !draft || !isMarkdown(draft.path)

    const icon = new UIImageView('exclamationmark.triangle.fill')
    icon.tintColor = UIColor.systemRed
    this.#bannerLabel.numberOfLines = 0
    this.#bannerLabel.font = UIFont.preferredFont('subheadline')
    this.#banner.addArrangedSubview(icon)
    this.#banner.addArrangedSubview(this.#bannerLabel)
    this.#banner.axis = 'horizontal'
    this.#banner.spacing = 8
    this.#banner.alignment = 'firstBaseline'
    this.#banner.isLayoutMarginsRelativeArrangement = true
    this.#banner.directionalLayoutMargins = { top: 10, leading: 12, bottom: 10, trailing: 12 }
    this.#banner.backgroundColor = UIColor.secondarySystemBackground
    this.#banner.layer.cornerRadius = 10
    this.#banner.accessibilityTraits = ['staticText']
    this.#banner.isHidden = true

    this.textView.font = UIFont.monospacedSystemFont(15)
    this.textView.text = draft?.text ?? ''
    this.textView.autocapitalizationType = 'none'
    this.textView.autocorrectionType = 'no'
    this.textView.spellCheckingType = 'no'
    this.textView.accessibilityLabel = `Text of ${draft?.path ?? ''}`
    this.textView.backgroundColor = UIColor.clear
    this.textView.delegate = this
    // The text (or its preview) takes the height the bar, switch, banner and footer leave.
    this.textView.setContentHuggingPriority(1, 'vertical')
    this.#preview.setContentHuggingPriority(1, 'vertical')
    this.#preview.isHidden = true

    this.#footer.font = UIFont.preferredFont('footnote')
    this.#footer.textColor = UIColor.secondaryLabel
    this.#footer.numberOfLines = 0
    this.#footer.textAlignment = 'center'

    this.#stack.axis = 'vertical'
    this.#stack.spacing = 12
    this.#stack.isLayoutMarginsRelativeArrangement = true
    this.#stack.directionalLayoutMargins = { top: 8, leading: 16, bottom: 12, trailing: 16 }
    for (const view of [this.#segments, this.#banner, this.textView, this.#preview, this.#footer]) this.#stack.addArrangedSubview(view)
    this.#stack.translatesAutoresizingMaskIntoConstraints = false
    this.view.addSubview(this.#stack)
    const safe = this.view.safeAreaLayoutGuide
    NSLayoutConstraint.activate([
      this.#stack.topAnchor.constraint({ equalTo: safe.topAnchor }),
      this.#stack.leadingAnchor.constraint({ equalTo: safe.leadingAnchor }),
      this.#stack.trailingAnchor.constraint({ equalTo: safe.trailingAnchor }),
      this.#stack.bottomAnchor.constraint({ equalTo: this.view.keyboardLayoutGuide.topAnchor })
    ])
    this.skillsDidChange()
    this.#unobserve = this.skills.observe(() => this.skillsDidChange())
  }

  override viewDidAppear(animated: boolean): void {
    super.viewDidAppear(animated)
    this.textView.becomeFirstResponder()
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback()
    this.#unobserve?.()
    this.#unobserve = null
  }

  /** ⌘S saves; Escape is Cancel. */
  override get keyCommands(): UIKeyCommand[] {
    return [
      new UIKeyCommand({ title: 'Save', input: 's', modifierFlags: ['command'], action: () => void this.skills.saveEditor(), wantsPriorityOverSystemBehavior: true }),
      new UIKeyCommand({ title: 'Cancel', input: 'Escape', modifierFlags: [], action: () => this.cancel(), wantsPriorityOverSystemBehavior: true })
    ]
  }

  private cancel(): void {
    if (this.skills.discarding) return
    this.skills.cancelEditor()
    if (this.skills.discarding) Alerts.presentDiscard(this.skills, { from: this, barButtonItem: this.#cancelButton })
  }

  private skillsDidChange(): void {
    const draft = this.skills.editor
    if (!draft) {
      if (EditorViewController.current === this) EditorViewController.current = null
      void this.navigationController?.dismiss(true)
      return
    }
    this.#saveButton.isEnabled = this.skills.canSave
    const banner = this.skills.banner
    this.#banner.isHidden = banner === null
    this.#bannerLabel.text = banner
    this.#footer.text = this.skills.footer
    this.#footer.textColor = this.skills.overLimit ? UIColor.systemRed : UIColor.secondaryLabel
    const preview = draft.preview && isMarkdown(draft.path)
    this.#segments.selectedSegmentIndex = preview ? 1 : 0
    this.textView.isHidden = preview
    this.#preview.isHidden = !preview
    if (preview) {
      const key = draft.text
      if (this.#previewKey !== key) {
        this.#previewKey = key
        for (const view of [...this.#preview.subviews]) view.remove()
        this.#preview.addSubview(new MarkdownView(draft.path === SKILL_MD ? frontMatter(draft.text).body : draft.text))
      }
    }
  }

  // MARK: - UITextViewDelegate

  textViewDidChange(textView: UITextView): void {
    this.skills.type(textView.text)
  }
}
define('skills-editor-view-controller', EditorViewController)
