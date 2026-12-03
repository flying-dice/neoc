import UIKit

/// New Skill, Rename Skill, New File and Rename File: a form sheet (UISheetPresentationController; medium and large
/// detents on iPhone) holding an inset-grouped list of text-field rows. Cancel leading, Add or Save (done style)
/// trailing and unavailable until valid; the first problem is one red sentence in the section footer, otherwise a hint.
final class FormSheetViewController: UIViewController, UICollectionViewDelegate {
    enum Field: Hashable { case name, description, path }
    private weak var root: RootSplitViewController?
    private var model: SkillsModel { root!.model }
    private var form: SheetForm
    private(set) var collectionView: UICollectionView!
    private var dataSource: UICollectionViewDiffableDataSource<Int, Field>!
    private weak var footerView: UICollectionViewListCell?
    private var fields: [Field: UITextField] = [:]
    private lazy var confirmItem = UIBarButtonItem(title: form.confirm, style: .done, target: self, action: #selector(confirm))

    init(root: RootSplitViewController, form: SheetForm) {
        self.root = root
        self.form = form
        super.init(nibName: nil, bundle: nil)
    }
    required init?(coder: NSCoder) { fatalError() }

    override func viewDidLoad() {
        super.viewDidLoad()
        title = form.title
        navigationItem.largeTitleDisplayMode = .never
        navigationItem.leftBarButtonItem = UIBarButtonItem(systemItem: .cancel, primaryAction: UIAction { [weak self] _ in
            self?.model.sheet = nil; self?.dismiss(animated: true)
        })
        navigationItem.rightBarButtonItem = confirmItem
        var config = UICollectionLayoutListConfiguration(appearance: .insetGrouped)
        config.footerMode = .supplementary
        collectionView = UICollectionView(frame: view.bounds, collectionViewLayout: UICollectionViewCompositionalLayout.list(using: config))
        collectionView.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        collectionView.delegate = self
        // The rows only host text fields: a row is never selected and never highlights under a finger.
        collectionView.allowsSelection = false
        view.addSubview(collectionView)

        let cell = UICollectionView.CellRegistration<TextFieldCell, Field> { [weak self] cell, _, f in
            guard let self else { return }
            switch f {
            case .name: cell.configure(label: "Name", text: form.name, placeholder: "release-notes", a11y: "Skill name")
            case .description: cell.configure(label: "Description", text: form.description, placeholder: "Optional", a11y: "Skill description")
            case .path: cell.configure(label: "Path", text: form.path, placeholder: "scripts/check.sh", a11y: "File path")
            }
            cell.onChange = { [weak self] t in self?.changed(f, t) }
            cell.field.returnKeyType = .done
            cell.onReturn = { [weak self] in self?.confirm() }
            fields[f] = cell.field
        }
        let footer = UICollectionView.SupplementaryRegistration<UICollectionViewListCell>(elementKind: UICollectionView.elementKindSectionFooter) { [weak self] v, _, _ in
            self?.footerView = v
            self?.updateFooter()
        }
        dataSource = UICollectionViewDiffableDataSource(collectionView: collectionView) { cv, ip, item in
            cv.dequeueConfiguredReusableCell(using: cell, for: ip, item: item)
        }
        dataSource.supplementaryViewProvider = { cv, _, ip in cv.dequeueConfiguredReusableSupplementary(using: footer, for: ip) }
        var snap = NSDiffableDataSourceSnapshot<Int, Field>()
        snap.appendSections([0])
        switch form.kind {
        case .newSkill: snap.appendItems([.name, .description])
        case .renameSkill: snap.appendItems([.name])
        case .newFile, .renameFile: snap.appendItems([.path])
        }
        dataSource.apply(snap, animatingDifferences: false)
        preferredContentSize = CGSize(width: 540, height: 300)
        updateValidity()
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        updateValidity()
        // Focus goes to the first field when the sheet opens. Not in a capture: whether the software keyboard shows
        // depends on the simulator's hardware-keyboard setting, so the images show the sheet without it.
        if LaunchOptions.dumpPath == nil { (fields[.name] ?? fields[.path])?.becomeFirstResponder() }
    }

    func collectionView(_ collectionView: UICollectionView, shouldHighlightItemAt indexPath: IndexPath) -> Bool { false }

    private func changed(_ f: Field, _ t: String) {
        switch f { case .name: form.name = t; case .description: form.description = t; case .path: form.path = t }
        model.sheet = form
        updateValidity()
        updateFooter()
    }

    private var error: String? { model.sheetError(form) }

    private func updateValidity() {
        confirmItem.isEnabled = model.sheetCanSave(form)
        let err = error
        let nameBad = err != nil && !(form.kind == .newSkill && form.description.count > Limits.description)
        (fields[.name] ?? fields[.path])?.textColor = nameBad ? .systemRed : .label
        fields[.description]?.textColor = (err != nil && form.description.count > Limits.description) ? .systemRed : .label
    }

    private func updateFooter() {
        guard let v = footerView else { return }
        var c = UIListContentConfiguration.footer()
        if let e = error {
            c.text = e
            c.textProperties.color = .systemRed
            v.accessibilityLabel = "Error: \(e)"
        } else {
            switch form.kind {
            case .newSkill: c.text = "A skill is a folder with a SKILL.md. You can add files to it next."
            case .renameSkill: c.text = "Agents given this skill earlier keep their copy."
            case .newFile, .renameFile: c.text = "Use a path inside the skill, like scripts/check.sh."
            }
        }
        v.contentConfiguration = c
        collectionView.collectionViewLayout.invalidateLayout()
    }

    @objc private func confirm() {
        guard model.sheetCanSave(form) else { return }
        model.sheet = form
        let wasNewFile = form.kind == .newFile
        model.commitSheet()
        dismiss(animated: true) { [weak self] in
            // Adding a file opens it straight in the editor.
            if wasNewFile, self?.root?.model.editor != nil { self?.root?.presentEditor() }
        }
    }
}

/// A list cell with a leading label and a text field, as Settings' text entry rows. Identifiers: no capitalisation,
/// correction or smart punctuation.
final class TextFieldCell: UICollectionViewListCell, UITextFieldDelegate {
    let label = UILabel()
    let field = UITextField()
    var onChange: ((String) -> Void)?
    var onReturn: (() -> Void)?
    override init(frame: CGRect) {
        super.init(frame: frame)
        label.font = Fonts.style(.body)
        label.adjustsFontForContentSizeCategory = true
        label.setContentHuggingPriority(.required, for: .horizontal)
        field.font = Fonts.style(.body)
        field.adjustsFontForContentSizeCategory = true
        field.autocapitalizationType = .none
        field.autocorrectionType = .no
        field.spellCheckingType = .no
        field.smartQuotesType = .no
        field.smartDashesType = .no
        field.clearButtonMode = .whileEditing
        field.delegate = self
        field.addAction(UIAction { [weak self] _ in self?.onChange?(self?.field.text ?? "") }, for: .editingChanged)
        [label, field].forEach { $0.translatesAutoresizingMaskIntoConstraints = false; contentView.addSubview($0) }
        let g = contentView.layoutMarginsGuide
        NSLayoutConstraint.activate([
            label.leadingAnchor.constraint(equalTo: g.leadingAnchor),
            label.centerYAnchor.constraint(equalTo: contentView.centerYAnchor),
            label.widthAnchor.constraint(equalToConstant: 104),
            field.leadingAnchor.constraint(equalTo: label.trailingAnchor, constant: 8),
            field.trailingAnchor.constraint(equalTo: g.trailingAnchor),
            field.topAnchor.constraint(equalTo: contentView.topAnchor),
            field.bottomAnchor.constraint(equalTo: contentView.bottomAnchor),
            field.heightAnchor.constraint(greaterThanOrEqualToConstant: 44),
        ])
    }
    required init?(coder: NSCoder) { fatalError() }
    func configure(label text: String, text value: String, placeholder: String, a11y: String) {
        label.text = text
        field.text = value
        field.placeholder = placeholder
        field.accessibilityLabel = a11y
    }
    func textFieldShouldReturn(_ textField: UITextField) -> Bool { onReturn?(); return false }
}
