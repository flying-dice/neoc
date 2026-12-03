import UIKit

/// The skill (SKILL.md) or one of its files, read-only. One collection view whose sections are inset-grouped lists on the
/// primary (white) ground (decision 010): a Preview/Source segmented control, Properties (value cells, tag chips), Files
/// (subtitle cells with a disclosure indicator, Add File…), then the body (rendered Markdown, or numbered source) in a
/// cell with no background. On Source the Files card comes first and Properties is not shown, so the cards never move.
/// Bar: Copy (regular width only), Edit, and a More pull-down menu (UIMenu); compact width moves Copy into the menu.
final class SkillDetailViewController: UIViewController, UICollectionViewDelegate {
    enum Section: Hashable { case control, properties, files, body }
    enum Item: Hashable { case segmented, prop(Int), tags, file(String), addFile, body }

    private weak var root: RootSplitViewController?
    private var model: SkillsModel { root!.model }
    /// nil: the skill's SKILL.md (the column's root); a path: a file pushed inside the skill.
    let filePath: String?
    private(set) var collectionView: UICollectionView!
    private(set) var dataSource: UICollectionViewDiffableDataSource<Section, Item>!
    private var toast: ToastView?

    init(root: RootSplitViewController, filePath: String?) {
        self.root = root
        self.filePath = filePath
        super.init(nibName: nil, bundle: nil)
        navigationItem.largeTitleDisplayMode = .never
    }
    required init?(coder: NSCoder) { fatalError() }

    private var skill: Skill? { model.skill }
    private var file: SkillFile? { skill?.file(filePath ?? skillFile) }
    private var isSkillFile: Bool { filePath == nil }
    private var compact: Bool { traitCollection.horizontalSizeClass == .compact }

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .systemBackground
        let layout = UICollectionViewCompositionalLayout { [weak self] index, env in
            guard let self, let section = dataSource.sectionIdentifier(for: index) else { return nil }
            var c = UICollectionLayoutListConfiguration(appearance: .insetGrouped)
            c.backgroundColor = .systemBackground
            switch section {
            case .control:
                c.showsSeparators = false
            case .properties:
                c.headerMode = .supplementary
                c.footerMode = frontMatter(of: file?.text ?? "").props.isEmpty ? .supplementary : .none
            case .files:
                c.headerMode = .supplementary
                c.footerMode = .supplementary
            case .body:
                c.showsSeparators = false
            }
            let s = NSCollectionLayoutSection.list(using: c, layoutEnvironment: env)
            if section == .control { s.contentInsets.bottom = 0 }
            return s
        }
        collectionView = UICollectionView(frame: view.bounds, collectionViewLayout: layout)
        collectionView.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        collectionView.backgroundColor = .systemBackground
        collectionView.delegate = self
        view.addSubview(collectionView)

        let card = UIBackgroundConfiguration.listCell()
        // A card row that acts (a file, Add File…): the card's grey at rest, and the list cell's own highlighted or
        // selected background under a finger. A fixed background colour would hide UIKit's highlight (Measured: the
        // cell is highlighted but stays grey), so the colour is set only for the resting state.
        let actingCard: UICollectionViewListCell.ConfigurationUpdateHandler = { cell, state in
            var bg = UIBackgroundConfiguration.listCell().updated(for: state)
            if !state.isHighlighted && !state.isSelected { bg.backgroundColor = .secondarySystemBackground }
            cell.backgroundConfiguration = bg
        }
        let segmentCell = UICollectionView.CellRegistration<SegmentCell, Item> { [weak self] cell, _, _ in
            guard let self else { return }
            cell.configure(items: ["Preview", "Source"], selected: model.tab, label: "Preview or source") { [weak self] i in self?.model.tab = i }
        }
        let propCell = UICollectionView.CellRegistration<UICollectionViewListCell, Item> { [weak self] cell, _, item in
            guard let self, case .prop(let i) = item, let f = file else { return }
            let props = frontMatter(of: f.text).props
            guard i < props.count else { return }
            let (k, v) = props[i]
            var c = UIListContentConfiguration.valueCell()
            c.text = k.replacingOccurrences(of: "-", with: " ").capitalized
            c.secondaryText = k == "version" ? "v\(v)" : v
            c.secondaryTextProperties.numberOfLines = 0
            c.secondaryTextProperties.lineBreakMode = .byWordWrapping
            cell.contentConfiguration = c
            var bg = card; bg.backgroundColor = .secondarySystemBackground
            cell.backgroundConfiguration = bg
        }
        let tagsCell = UICollectionView.CellRegistration<TagsCell, Item> { [weak self] cell, _, _ in
            guard let self, let f = file else { return }
            cell.configure(tags: tags(of: f.text)) { [weak self] t in self?.root?.chooseLibrary(.tag(t)) }
            var bg = card; bg.backgroundColor = .secondarySystemBackground
            cell.backgroundConfiguration = bg
        }
        let fileCell = UICollectionView.CellRegistration<UICollectionViewListCell, Item> { [weak self] cell, _, item in
            guard let self, case .file(let p) = item, let f = skill?.file(p) else { return }
            var c = UIListContentConfiguration.subtitleCell()
            c.image = UIImage(systemName: glyph(p))
            c.text = p
            c.textProperties.numberOfLines = 1
            c.textProperties.lineBreakMode = .byTruncatingMiddle   // keeps the ending (.md) of a long name (decision 009)
            c.secondaryText = subtitle(f)
            cell.contentConfiguration = c
            cell.accessories = [.disclosureIndicator()]
            cell.configurationUpdateHandler = actingCard
        }
        let addCell = UICollectionView.CellRegistration<UICollectionViewListCell, Item> { cell, _, _ in
            var c = UIListContentConfiguration.cell()
            c.image = UIImage(systemName: "plus.circle.fill")
            c.text = "Add File…"
            c.textProperties.color = .tintColor
            cell.contentConfiguration = c
            cell.configurationUpdateHandler = actingCard
        }
        let bodyCell = UICollectionView.CellRegistration<BodyCell, Item> { [weak self] cell, _, _ in
            guard let self, let f = file else { return }
            let showSource = model.tab == 1 || (!isSkillFile && !isMarkdown(f.path))
            if showSource {
                cell.set(f.text.isEmpty ? emptyNote() : SourceLinesView(text: f.text))
            } else {
                cell.set(MarkdownView(text: isSkillFile ? frontMatter(of: f.text).body : f.text))
            }
        }
        let header = UICollectionView.SupplementaryRegistration<UICollectionViewListCell>(elementKind: UICollectionView.elementKindSectionHeader) { [weak self] v, _, ip in
            guard let self else { return }
            var c = UIListContentConfiguration.header()
            c.text = dataSource.sectionIdentifier(for: ip.section) == .properties ? "Properties" : "Files"
            v.contentConfiguration = c
        }
        let footer = UICollectionView.SupplementaryRegistration<UICollectionViewListCell>(elementKind: UICollectionView.elementKindSectionFooter) { [weak self] v, _, ip in
            guard let self else { return }
            var c = UIListContentConfiguration.footer()
            c.text = dataSource.sectionIdentifier(for: ip.section) == .properties
                ? "SKILL.md has no front matter. Add a description there to show it in the list."
                : "Agents given this skill earlier keep their copy."
            v.contentConfiguration = c
        }
        dataSource = UICollectionViewDiffableDataSource(collectionView: collectionView) { cv, ip, item in
            switch item {
            case .segmented: cv.dequeueConfiguredReusableCell(using: segmentCell, for: ip, item: item)
            case .prop: cv.dequeueConfiguredReusableCell(using: propCell, for: ip, item: item)
            case .tags: cv.dequeueConfiguredReusableCell(using: tagsCell, for: ip, item: item)
            case .file: cv.dequeueConfiguredReusableCell(using: fileCell, for: ip, item: item)
            case .addFile: cv.dequeueConfiguredReusableCell(using: addCell, for: ip, item: item)
            case .body: cv.dequeueConfiguredReusableCell(using: bodyCell, for: ip, item: item)
            }
        }
        dataSource.supplementaryViewProvider = { cv, kind, ip in
            kind == UICollectionView.elementKindSectionHeader
                ? cv.dequeueConfiguredReusableSupplementary(using: header, for: ip)
                : cv.dequeueConfiguredReusableSupplementary(using: footer, for: ip)
        }
        NotificationCenter.default.addObserver(self, selector: #selector(reload), name: SkillsModel.didChange, object: model)
        registerForTraitChanges([UITraitHorizontalSizeClass.self]) { (self: Self, _) in self.reload() }
        reload()
    }

    private func emptyNote() -> UIView {
        let l = wrappingLabel(NSAttributedString(string: "This file is empty.", attributes: [.font: Fonts.mono, .foregroundColor: UIColor.secondaryLabel]))
        return l
    }

    override func viewWillAppear(_ animated: Bool) {
        super.viewWillAppear(animated)
        reload()
    }

    override func viewDidDisappear(_ animated: Bool) {
        super.viewDidDisappear(animated)
        // Back from a file returns to SKILL.md.
        if isMovingFromParent, let p = filePath, model.file == p { model.file = skillFile }
    }

    @objc func reload() {
        guard dataSource != nil else { return }
        guard let s = skill, let f = file else {
            title = nil
            navigationItem.rightBarButtonItems = []
            dataSource.apply(NSDiffableDataSourceSnapshot(), animatingDifferences: false)
            setNeedsUpdateContentUnavailableConfiguration()
            if filePath != nil, navigationController?.topViewController === self { navigationController?.popViewController(animated: true) }
            return
        }
        title = isSkillFile ? s.name : f.path
        updateBarItems(f)
        var snap = NSDiffableDataSourceSnapshot<Section, Item>()
        let showsSwitch = isSkillFile || isMarkdown(f.path)
        if showsSwitch { snap.appendSections([.control]); snap.appendItems([.segmented], toSection: .control) }
        if isSkillFile {
            let props = frontMatter(of: f.text).props
            if model.tab == 0 {
                snap.appendSections([.properties])
                snap.appendItems(props.indices.map { props[$0].0 == "tags" ? Item.tags : Item.prop($0) }, toSection: .properties)
            }
            snap.appendSections([.files])
            snap.appendItems(s.others.map { Item.file($0.path) } + [.addFile], toSection: .files)
        }
        snap.appendSections([.body])
        snap.appendItems([.body], toSection: .body)
        snap.reconfigureItems(snap.itemIdentifiers)
        dataSource.apply(snap, animatingDifferences: false)
        // A changed tab can change a section's footer mode: rebuild the layout.
        collectionView.collectionViewLayout.invalidateLayout()
        setNeedsUpdateContentUnavailableConfiguration()
    }

    override func updateContentUnavailableConfiguration(using state: UIContentUnavailableConfigurationState) {
        guard root != nil else { return }
        if skill == nil, filePath == nil, !model.skills.isEmpty, !model.loadFailed, !model.loading {
            var c = UIContentUnavailableConfiguration.empty()
            c.image = UIImage(systemName: "bolt")
            c.text = "No Skill Selected"
            c.secondaryText = "Choose a skill to read it."
            contentUnavailableConfiguration = c
        } else {
            contentUnavailableConfiguration = nil
        }
    }

    private func updateBarItems(_ f: SkillFile) {
        let copy = UIAction(title: "Copy", image: UIImage(systemName: "doc.on.doc")) { [weak self] _ in self?.copyText() }
        var children: [UIMenuElement] = compact ? [copy] : []
        if isSkillFile {
            children += [
                UIAction(title: "Add File…", image: UIImage(systemName: "plus")) { [weak self] _ in
                    self?.model.sheet = SheetForm(kind: .newFile); self?.root?.presentSheet()
                },
                UIAction(title: "Rename Skill…", image: UIImage(systemName: "pencil")) { [weak self] _ in
                    guard let self, let n = model.selected else { return }
                    model.sheet = SheetForm(kind: .renameSkill(n), name: n); root?.presentSheet()
                },
                UIAction(title: "Delete Skill", image: UIImage(systemName: "trash"), attributes: .destructive) { [weak self] _ in
                    guard let self, let n = model.selected else { return }
                    model.alert = .deleteSkill(n); root?.presentAlert()
                },
            ]
        } else {
            children += [
                UIAction(title: "Rename File…", image: UIImage(systemName: "pencil")) { [weak self] _ in
                    guard let self else { return }
                    model.sheet = SheetForm(kind: .renameFile(f.path), path: f.path); root?.presentSheet()
                },
                UIAction(title: "Delete File", image: UIImage(systemName: "trash"), attributes: .destructive) { [weak self] _ in
                    guard let self else { return }
                    model.alert = .deleteFile(f.path); root?.presentAlert()
                },
            ]
        }
        let more = UIBarButtonItem(image: UIImage(systemName: "ellipsis.circle"), menu: UIMenu(children: children))
        more.accessibilityLabel = isSkillFile ? "More for skill" : "More for file"
        let edit = UIBarButtonItem(title: "Edit", primaryAction: UIAction(title: "Edit") { [weak self] _ in self?.edit() })
        var items = [more, edit]
        if !compact {
            let copyItem = UIBarButtonItem(image: UIImage(systemName: "doc.on.doc"), primaryAction: UIAction { [weak self] _ in self?.copyText() })
            copyItem.accessibilityLabel = "Copy"
            items.append(copyItem)
        }
        navigationItem.rightBarButtonItems = items
    }

    private func edit() {
        if model.file != (filePath ?? skillFile) { model.file = filePath ?? skillFile }
        model.startEdit()
        root?.presentEditor()
    }

    private func copyText() {
        guard let f = file else { return }
        model.copy(f.text)
        showCopied()
    }

    /// Shows the Copied confirmation at the foot of the reading view and announces it.
    func showCopied() {
        toast?.removeFromSuperview()
        let t = ToastView(text: "Copied")
        t.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(t)
        NSLayoutConstraint.activate([
            t.centerXAnchor.constraint(equalTo: view.safeAreaLayoutGuide.centerXAnchor),
            t.bottomAnchor.constraint(equalTo: view.safeAreaLayoutGuide.bottomAnchor, constant: -24),
        ])
        toast = t
        UIAccessibility.post(notification: .announcement, argument: "Copied")
        if LaunchOptions.dumpPath == nil {
            DispatchQueue.main.asyncAfter(deadline: .now() + 1.6) { [weak self, weak t] in
                UIView.animate(withDuration: 0.25, animations: { t?.alpha = 0 }) { _ in t?.removeFromSuperview(); self?.model.copied = false }
            }
        }
    }

    /// Opens the More menu as a tap would (capture only).
    func openMoreMenu() {
        // Collapsed, the visible bar belongs to the primary navigation controller, so search the window's bars.
        guard let window = view.window else { return }
        // The More button is the trailing-most bar control with a menu (the back button has one too, for its history).
        var found: [UIContextMenuInteraction] = []
        func hunt(_ v: UIView, inBar: Bool) {
            if v.isHidden { return }
            let bar = inBar || v is UINavigationBar
            if bar { for i in v.interactions { if let c = i as? UIContextMenuInteraction { found.append(c) } } }
            v.subviews.forEach { hunt($0, inBar: bar) }
        }
        hunt(window, inBar: false)
        // Only button-sized hosts: the bar itself can carry an interaction across its whole width.
        let more = found.compactMap { i -> (UIContextMenuInteraction, CGFloat)? in
            guard let v = i.view, v.bounds.width < 120, v.window != nil else { return nil }
            return (i, v.convert(v.bounds, to: nil).maxX)
        }.max { $0.1 < $1.1 }?.0
        if let i = more, let host = i.view { presentMenu(of: i, at: CGPoint(x: host.bounds.midX, y: host.bounds.midY)) }
    }

    /// Only rows that act respond to a touch: a file row opens the file, Add File… opens the sheet. Properties, the
    /// Tags row (its chips are buttons of their own), the Preview/Source row and the body do nothing as rows, so they
    /// neither highlight under a finger nor select.
    static func acts(_ item: Item?) -> Bool {
        switch item { case .file, .addFile: true; default: false }
    }
    func collectionView(_ collectionView: UICollectionView, shouldHighlightItemAt indexPath: IndexPath) -> Bool {
        Self.acts(dataSource.itemIdentifier(for: indexPath))
    }
    func collectionView(_ collectionView: UICollectionView, shouldSelectItemAt indexPath: IndexPath) -> Bool {
        Self.acts(dataSource.itemIdentifier(for: indexPath))
    }

    /// Shows a file row as it looks under a resting finger (capture only): the cell's public `isHighlighted`, the
    /// state UIKit sets on touch-down once `shouldHighlightItemAt` allows it. Nothing is selected.
    func pressFile(_ path: String) {
        guard let ip = dataSource.indexPath(for: .file(path)),
              collectionView(collectionView, shouldHighlightItemAt: ip),
              let cell = collectionView.cellForItem(at: ip) else { return }
        cell.isHighlighted = true
    }
    func collectionView(_ collectionView: UICollectionView, didSelectItemAt indexPath: IndexPath) {
        collectionView.deselectItem(at: indexPath, animated: true)
        switch dataSource.itemIdentifier(for: indexPath) {
        case .file(let p): root?.openFile(p)
        case .addFile: model.sheet = SheetForm(kind: .newFile); root?.presentSheet()
        default: break
        }
    }
}

/// A list cell holding a full-width UISegmentedControl, with no background.
final class SegmentCell: UICollectionViewListCell {
    private let control = UISegmentedControl()
    private var onChange: ((Int) -> Void)?
    override init(frame: CGRect) {
        super.init(frame: frame)
        backgroundConfiguration = .clear()
        control.translatesAutoresizingMaskIntoConstraints = false
        contentView.addSubview(control)
        NSLayoutConstraint.activate([
            control.topAnchor.constraint(equalTo: contentView.topAnchor, constant: 4),
            control.bottomAnchor.constraint(equalTo: contentView.bottomAnchor, constant: -4),
            control.leadingAnchor.constraint(equalTo: contentView.leadingAnchor),
            control.trailingAnchor.constraint(equalTo: contentView.trailingAnchor),
        ])
        control.addAction(UIAction { [weak self] _ in guard let self else { return }; onChange?(control.selectedSegmentIndex) }, for: .valueChanged)
    }
    required init?(coder: NSCoder) { fatalError() }
    func configure(items: [String], selected: Int, label: String, onChange: @escaping (Int) -> Void) {
        control.removeAllSegments()
        for (i, t) in items.enumerated() { control.insertSegment(withTitle: t, at: i, animated: false) }
        control.selectedSegmentIndex = selected
        control.accessibilityLabel = label
        self.onChange = onChange
    }
}

/// The Tags row of Properties: the key as a value cell shows it, and the tag chips trailing.
final class TagsCell: UICollectionViewListCell {
    private let key = UILabel()
    private let chips = TagChipsView()
    override init(frame: CGRect) {
        super.init(frame: frame)
        let reference = UIListContentConfiguration.valueCell()
        key.font = reference.textProperties.font
        key.textColor = reference.textProperties.resolvedColor()
        key.adjustsFontForContentSizeCategory = true
        key.text = "Tags"
        key.setContentHuggingPriority(.required, for: .horizontal)
        key.setContentCompressionResistancePriority(.required, for: .horizontal)
        [key, chips].forEach { $0.translatesAutoresizingMaskIntoConstraints = false; contentView.addSubview($0) }
        let g = contentView.layoutMarginsGuide
        NSLayoutConstraint.activate([
            key.leadingAnchor.constraint(equalTo: g.leadingAnchor),
            key.topAnchor.constraint(greaterThanOrEqualTo: g.topAnchor),
            key.centerYAnchor.constraint(equalTo: chips.topAnchor, constant: 14).withPriority(.defaultHigh),
            chips.leadingAnchor.constraint(equalTo: key.trailingAnchor, constant: 16),
            chips.trailingAnchor.constraint(equalTo: g.trailingAnchor),
            chips.topAnchor.constraint(equalTo: contentView.topAnchor, constant: 8),
            chips.bottomAnchor.constraint(equalTo: contentView.bottomAnchor, constant: -8),
            contentView.heightAnchor.constraint(greaterThanOrEqualToConstant: 44),
        ])
    }
    required init?(coder: NSCoder) { fatalError() }
    func configure(tags: [String], onChoose: @escaping (String) -> Void) {
        chips.set(tags: tags)
        chips.onChoose = onChoose
        accessibilityLabel = "Tags: " + tags.joined(separator: ", ")
    }
    override func systemLayoutSizeFitting(_ targetSize: CGSize, withHorizontalFittingPriority h: UILayoutPriority, verticalFittingPriority v: UILayoutPriority) -> CGSize {
        let margins = contentView.directionalLayoutMargins
        chips.preferredWidth = max(1, targetSize.width - margins.leading - margins.trailing - key.intrinsicContentSize.width - 16)
        return super.systemLayoutSizeFitting(targetSize, withHorizontalFittingPriority: h, verticalFittingPriority: v)
    }
}

/// The body: rendered Markdown or numbered source, edge to edge with the cards (16 pt in from the screen on a phone),
/// directly on the primary ground.
final class BodyCell: UICollectionViewListCell {
    private var content: UIView?
    override init(frame: CGRect) {
        super.init(frame: frame)
        backgroundConfiguration = .clear()
    }
    required init?(coder: NSCoder) { fatalError() }
    func set(_ v: UIView) {
        content?.removeFromSuperview()
        v.translatesAutoresizingMaskIntoConstraints = false
        contentView.addSubview(v)
        NSLayoutConstraint.activate([
            v.topAnchor.constraint(equalTo: contentView.topAnchor, constant: 4),
            v.bottomAnchor.constraint(equalTo: contentView.bottomAnchor, constant: -24),
            v.leadingAnchor.constraint(equalTo: contentView.leadingAnchor),
            v.trailingAnchor.constraint(equalTo: contentView.trailingAnchor),
        ])
        content = v
    }
}

extension NSLayoutConstraint {
    func withPriority(_ p: UILayoutPriority) -> NSLayoutConstraint { priority = p; return self }
}
