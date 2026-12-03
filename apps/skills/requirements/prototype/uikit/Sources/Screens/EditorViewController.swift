import UIKit

/// The dedicated editor (decision 004): a full-screen modal navigation controller. Cancel leading, the file's path as
/// the title, Save (done style) trailing and unavailable until it can save; Write/Preview for Markdown; a monospaced
/// UITextView on the primary ground; the counts, or the reason Save is unavailable, in the bottom toolbar. A refused
/// save shows a banner above the text and keeps every character; Cancel with changes asks with an action sheet
/// (a popover from Cancel at regular width).
final class EditorViewController: UIViewController, UITextViewDelegate {
    private weak var root: RootSplitViewController?
    private var model: SkillsModel { root!.model }
    private var draft: EditorDraft
    private let textView = UITextView()
    private let previewScroll = UIScrollView()
    private let stack = UIStackView()
    private let segmented = UISegmentedControl(items: ["Write", "Preview"])
    private let footer = UILabel()
    private var bannerView: BannerView?
    private lazy var cancelItem = UIBarButtonItem(systemItem: .cancel, primaryAction: UIAction { [weak self] _ in self?.cancel() })
    private lazy var saveItem = UIBarButtonItem(title: "Save", style: .done, target: self, action: #selector(save))

    init(root: RootSplitViewController, draft: EditorDraft) {
        self.root = root
        self.draft = draft
        super.init(nibName: nil, bundle: nil)
    }
    required init?(coder: NSCoder) { fatalError() }

    private var markdown: Bool { isMarkdown(draft.path) }

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .systemBackground
        title = draft.path
        navigationItem.largeTitleDisplayMode = .never
        navigationItem.leftBarButtonItem = cancelItem
        navigationItem.rightBarButtonItem = saveItem
        isModalInPresentation = true

        stack.axis = .vertical
        stack.spacing = 8
        stack.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(stack)
        if markdown {
            segmented.selectedSegmentIndex = draft.preview ? 1 : 0
            segmented.accessibilityLabel = "Write or preview"
            segmented.addAction(UIAction { [weak self] _ in self?.togglePreview() }, for: .valueChanged)
            let wrap = UIView()
            segmented.translatesAutoresizingMaskIntoConstraints = false
            wrap.addSubview(segmented)
            NSLayoutConstraint.activate([
                segmented.topAnchor.constraint(equalTo: wrap.topAnchor, constant: 8),
                segmented.bottomAnchor.constraint(equalTo: wrap.bottomAnchor),
                segmented.leadingAnchor.constraint(equalTo: wrap.layoutMarginsGuide.leadingAnchor),
                segmented.trailingAnchor.constraint(equalTo: wrap.layoutMarginsGuide.trailingAnchor),
            ])
            wrap.preservesSuperviewLayoutMargins = true
            stack.addArrangedSubview(wrap)
        }
        textView.text = draft.text
        textView.font = Fonts.mono
        textView.adjustsFontForContentSizeCategory = true
        textView.textColor = .label
        textView.backgroundColor = .systemBackground
        textView.autocapitalizationType = .none
        textView.autocorrectionType = .no
        textView.spellCheckingType = .no
        textView.smartQuotesType = .no
        textView.smartDashesType = .no
        textView.smartInsertDeleteType = .no
        textView.alwaysBounceVertical = true
        textView.contentInsetAdjustmentBehavior = .never
        textView.textContainerInset = UIEdgeInsets(top: 8, left: 11, bottom: 16, right: 11)   // text at the 16 pt margin
        textView.delegate = self
        textView.accessibilityLabel = "Text of \(draft.path)"
        stack.addArrangedSubview(textView)
        previewScroll.alwaysBounceVertical = true
        stack.addArrangedSubview(previewScroll)
        stack.preservesSuperviewLayoutMargins = true
        NSLayoutConstraint.activate([
            stack.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor),
            stack.bottomAnchor.constraint(equalTo: view.safeAreaLayoutGuide.bottomAnchor),
            stack.leadingAnchor.constraint(equalTo: view.safeAreaLayoutGuide.leadingAnchor),
            stack.trailingAnchor.constraint(equalTo: view.safeAreaLayoutGuide.trailingAnchor),
        ])

        footer.font = Fonts.style(.footnote)
        footer.adjustsFontForContentSizeCategory = true
        footer.numberOfLines = 2
        let footerItem = UIBarButtonItem(customView: footer)
        toolbarItems = [footerItem, .flexibleSpace()]
        navigationController?.isToolbarHidden = false
        refresh()
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        textView.setContentOffset(.zero, animated: false)
    }

    private func togglePreview() {
        draft.preview = segmented.selectedSegmentIndex == 1
        model.editor = draft
        refresh()
    }

    private func refresh() {
        saveItem.isEnabled = draft.canSave
        footer.text = draft.footer
        footer.textColor = draft.overLimit ? .systemRed : .secondaryLabel
        footer.sizeToFit()
        textView.isHidden = markdown && draft.preview
        previewScroll.isHidden = !(markdown && draft.preview)
        if markdown && draft.preview {
            previewScroll.subviews.forEach { $0.removeFromSuperview() }
            let md = MarkdownView(text: draft.path == skillFile ? frontMatter(of: draft.text).body : draft.text)
            md.translatesAutoresizingMaskIntoConstraints = false
            previewScroll.addSubview(md)
            let c = previewScroll.contentLayoutGuide
            NSLayoutConstraint.activate([
                md.topAnchor.constraint(equalTo: c.topAnchor, constant: 12),
                md.bottomAnchor.constraint(equalTo: c.bottomAnchor, constant: -24),
                md.leadingAnchor.constraint(equalTo: previewScroll.frameLayoutGuide.leadingAnchor, constant: 16),
                md.trailingAnchor.constraint(equalTo: previewScroll.frameLayoutGuide.trailingAnchor, constant: -16),
            ])
        }
        if let b = model.banner, bannerView == nil {
            let v = BannerView(text: b)
            let wrap = UIView()
            v.translatesAutoresizingMaskIntoConstraints = false
            wrap.addSubview(v)
            NSLayoutConstraint.activate([
                v.topAnchor.constraint(equalTo: wrap.topAnchor, constant: 4), v.bottomAnchor.constraint(equalTo: wrap.bottomAnchor),
                v.leadingAnchor.constraint(equalTo: wrap.leadingAnchor, constant: 16), v.trailingAnchor.constraint(equalTo: wrap.trailingAnchor, constant: -16),
            ])
            stack.insertArrangedSubview(wrap, at: markdown ? 1 : 0)
            bannerView = v
            UIAccessibility.post(notification: .announcement, argument: "Error: \(b)")
        } else if model.banner == nil, let b = bannerView {
            b.superview?.removeFromSuperview()
            bannerView = nil
        }
    }

    func textViewDidChange(_ textView: UITextView) {
        draft.text = textView.text
        model.editor = draft
        if model.banner != nil { model.banner = nil }   // the banner clears when typing resumes
        refresh()
    }

    @objc private func save() {
        model.editor = draft
        model.saveEditor()
        if model.editor == nil { dismiss(animated: true) } else { refresh() }
    }

    private func cancel() {
        model.editor = draft
        model.cancelEditor()
        if model.discard { confirmDiscard() } else { dismiss(animated: true) }
    }

    /// Discard Changes or Keep Editing: an action sheet, which UIKit shows as a popover from Cancel at regular width
    /// (without the Cancel action; tapping outside keeps editing).
    func confirmDiscard() {
        let ac = UIAlertController(title: nil, message: "You have unsaved changes to \(draft.path).", preferredStyle: .actionSheet)
        ac.addAction(UIAlertAction(title: "Discard Changes", style: .destructive) { [weak self] _ in
            self?.model.closeEditor(); self?.dismiss(animated: true)
        })
        ac.addAction(UIAlertAction(title: "Keep Editing", style: .cancel) { [weak self] _ in self?.model.discard = false })
        ac.popoverPresentationController?.barButtonItem = cancelItem
        present(ac, animated: true)
    }
}
