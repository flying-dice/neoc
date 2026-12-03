import {
  NSLayoutConstraint,
  UIAction,
  UIAlertAction,
  UIAlertController,
  UIBarButtonItem,
  UIColor,
  UIFont,
  UIKeyCommand,
  UILabel,
  UINavigationController,
  UIScrollView,
  UISegmentedControl,
  UIStackView,
  UITextView,
  UIView,
  UIViewController,
  define,
  type UITextViewDelegate
} from 'uikit-lit'
import { HostBridge } from '../App/HostBridge'
import { SKILL_MD, frontMatter, isMarkdown } from '../lib/skill'
import type { Skills } from '../lib/skills'
import { Fonts, MarkdownView } from '../Shared/MarkdownView'
import { BannerView } from '../Shared/Pieces'

/**
 * The full-screen editor of one file (`EditorViewController.swift`): Cancel, the path and Save (done, enabled only
 * when it can save) in the bar; Write and Preview for Markdown; the text in SF Mono 15 with no capitalisation,
 * correction or spell checking, at the 16 pt margin; the counts, or why Save is unavailable, in the toolbar (red over
 * the limit). A refused save shows a banner above the text; typing clears it.
 */
export class EditorViewController extends UIViewController implements UITextViewDelegate {
  static current: EditorViewController | null = null

  readonly textView = new UITextView()
  readonly #previewScroll = new UIScrollView()
  readonly #stack = new UIStackView()
  readonly #segmented = new UISegmentedControl()
  readonly #footer = new UILabel()
  #banner: { view: BannerView; wrap: UIView } | null = null
  #previewKey: string | null = null
  readonly #cancelItem: UIBarButtonItem
  readonly #saveItem: UIBarButtonItem
  #unobserve: (() => void) | null = null

  constructor(readonly skills: Skills) {
    super()
    this.#cancelItem = new UIBarButtonItem({ systemItem: 'cancel', primaryAction: new UIAction({ handler: () => this.cancel() }) })
    this.#saveItem = new UIBarButtonItem({ title: 'Save', style: 'done', primaryAction: new UIAction({ title: 'Save', handler: () => void this.skills.saveEditor() }) })
  }

  /** Present the editor of the window's draft, full screen, once whatever is presented has gone. */
  static present(skills: Skills, options: { from: UINavigationController }): void {
    if (!skills.editor || EditorViewController.current) return
    const editor = new EditorViewController(skills)
    EditorViewController.current = editor
    const nav = new UINavigationController(editor)
    nav.modalPresentationStyle = 'fullScreen'
    nav.isModalInPresentation = true
    nav.isToolbarHidden = false
    const attempt = (tries: number): void => {
      if (options.from.presentedViewController && tries > 0) {
        setTimeout(() => attempt(tries - 1), 100)
        return
      }
      options.from.present(nav, true).catch((error: unknown) => {
        EditorViewController.current = null
        HostBridge.warn('could not open the editor', { error: String(error) })
      })
    }
    attempt(20)
  }

  private get markdown(): boolean {
    return isMarkdown(this.skills.editor?.path ?? '')
  }

  override viewDidLoad(): void {
    super.viewDidLoad()
    const draft = this.skills.editor
    this.view.backgroundColor = UIColor.systemBackground
    this.title = draft?.path ?? ''
    this.navigationItem.largeTitleDisplayMode = 'never'
    this.navigationItem.leftBarButtonItem = this.#cancelItem
    this.navigationItem.rightBarButtonItem = this.#saveItem

    this.#stack.axis = 'vertical'
    this.#stack.spacing = 8
    this.#stack.translatesAutoresizingMaskIntoConstraints = false
    this.view.addSubview(this.#stack)
    if (this.markdown) {
      this.#segmented.insertSegment({ action: new UIAction({ title: 'Write', handler: () => this.skills.setPreview(false) }), at: 0, animated: false })
      this.#segmented.insertSegment({ action: new UIAction({ title: 'Preview', handler: () => this.skills.setPreview(true) }), at: 1, animated: false })
      this.#segmented.selectedSegmentIndex = draft?.preview ? 1 : 0
      this.#segmented.accessibilityLabel = 'Write or preview'
      const wrap = new UIView()
      this.#segmented.translatesAutoresizingMaskIntoConstraints = false
      wrap.addSubview(this.#segmented)
      NSLayoutConstraint.activate([
        this.#segmented.topAnchor.constraint({ equalTo: wrap.topAnchor, constant: 8 }),
        this.#segmented.bottomAnchor.constraint({ equalTo: wrap.bottomAnchor }),
        this.#segmented.leadingAnchor.constraint({ equalTo: wrap.leadingAnchor, constant: 16 }),
        this.#segmented.trailingAnchor.constraint({ equalTo: wrap.trailingAnchor, constant: -16 })
      ])
      this.#stack.addArrangedSubview(wrap)
    }
    this.textView.text = draft?.text ?? ''
    this.textView.font = Fonts.mono
    this.textView.textColor = UIColor.label
    this.textView.backgroundColor = UIColor.systemBackground
    this.textView.autocapitalizationType = 'none'
    this.textView.autocorrectionType = 'no'
    this.textView.spellCheckingType = 'no'
    this.textView.contentInsetAdjustmentBehavior = 'never'
    this.textView.textContainerInset = { top: 8, left: 11, bottom: 16, right: 11 } // text at the 16 pt margin
    this.textView.delegate = this
    this.textView.accessibilityLabel = `Text of ${draft?.path ?? ''}`
    this.textView.setContentHuggingPriority(1, 'vertical')
    this.#stack.addArrangedSubview(this.textView)
    this.#previewScroll.setContentHuggingPriority(1, 'vertical')
    this.#stack.addArrangedSubview(this.#previewScroll)
    const safe = this.view.safeAreaLayoutGuide
    NSLayoutConstraint.activate([
      this.#stack.topAnchor.constraint({ equalTo: safe.topAnchor }),
      this.#stack.bottomAnchor.constraint({ equalTo: this.view.keyboardLayoutGuide.topAnchor }),
      this.#stack.leadingAnchor.constraint({ equalTo: safe.leadingAnchor }),
      this.#stack.trailingAnchor.constraint({ equalTo: safe.trailingAnchor })
    ])

    this.#footer.font = UIFont.preferredFont('footnote')
    this.#footer.numberOfLines = 2
    this.toolbarItems = [new UIBarButtonItem({ customView: this.#footer }), UIBarButtonItem.flexibleSpace()]
    this.refresh()
    this.#unobserve = this.skills.observe(() => this.refresh())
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

  private refresh(): void {
    const draft = this.skills.editor
    if (!draft) {
      if (EditorViewController.current === this) EditorViewController.current = null
      void this.navigationController?.dismiss(true)
      return
    }
    this.#saveItem.isEnabled = this.skills.canSave
    this.#footer.text = this.skills.footer
    this.#footer.textColor = this.skills.overLimit ? UIColor.systemRed : UIColor.secondaryLabel
    const preview = this.markdown && draft.preview
    if (this.markdown) this.#segmented.selectedSegmentIndex = preview ? 1 : 0
    this.textView.isHidden = preview
    this.#previewScroll.isHidden = !preview
    if (preview && this.#previewKey !== draft.text) {
      this.#previewKey = draft.text
      for (const v of [...this.#previewScroll.subviews]) v.remove()
      const md = new MarkdownView(draft.path === SKILL_MD ? frontMatter(draft.text).body : draft.text)
      md.isLayoutMarginsRelativeArrangement = true
      md.directionalLayoutMargins = { top: 12, leading: 16, bottom: 24, trailing: 16 }
      this.#previewScroll.addSubview(md)
    }
    const banner = this.skills.banner
    if (banner !== null && !this.#banner) {
      const view = new BannerView(banner)
      const wrap = new UIView()
      view.translatesAutoresizingMaskIntoConstraints = false
      wrap.addSubview(view)
      NSLayoutConstraint.activate([
        view.topAnchor.constraint({ equalTo: wrap.topAnchor, constant: 4 }),
        view.bottomAnchor.constraint({ equalTo: wrap.bottomAnchor }),
        view.leadingAnchor.constraint({ equalTo: wrap.leadingAnchor, constant: 16 }),
        view.trailingAnchor.constraint({ equalTo: wrap.trailingAnchor, constant: -16 })
      ])
      this.#stack.insertArrangedSubview(wrap, this.markdown ? 1 : 0)
      this.#banner = { view, wrap }
    } else if (banner === null && this.#banner) {
      this.#banner.wrap.remove()
      this.#banner = null
    }
  }

  private cancel(): void {
    if (this.skills.discarding) return
    this.skills.cancelEditor()
    if (this.skills.discarding) this.confirmDiscard()
  }

  /** Discard Changes or Keep Editing: an action sheet (a popover from Cancel at regular width, without Keep Editing). */
  confirmDiscard(): void {
    const path = this.skills.editor?.path ?? 'this file'
    const ac = new UIAlertController({ title: null, message: `You have unsaved changes to ${path}.`, preferredStyle: 'actionSheet' })
    ac.addAction(new UIAlertAction({ title: 'Discard Changes', style: 'destructive', handler: () => this.skills.closeEditor() }))
    ac.addAction(new UIAlertAction({ title: 'Keep Editing', style: 'cancel', handler: () => (this.skills.discarding = false) }))
    ac.source = this.#cancelItem
    void this.present(ac, true)
  }

  // MARK: - UITextViewDelegate

  textViewDidChange(textView: UITextView): void {
    this.skills.type(textView.text)
  }
}
define('skills-editor-view-controller', EditorViewController)
