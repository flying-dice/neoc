import UIKit

/// The skills column: the chosen library's skills as an inset-grouped list of subtitle cells (tile, name, the version as
/// a label accessory, a line of tags and files, two lines of description), a count header, a search controller and Add.
/// Empty, no results, loading and load failed are UIContentUnavailableConfigurations.
final class SkillListViewController: UIViewController, UICollectionViewDelegate, UISearchResultsUpdating {
    private weak var root: RootSplitViewController?
    private var model: SkillsModel { root!.model }
    private(set) var collectionView: UICollectionView!
    private(set) var dataSource: UICollectionViewDiffableDataSource<Int, String>!
    private let search = UISearchController(searchResultsController: nil)

    init(root: RootSplitViewController) {
        self.root = root
        super.init(nibName: nil, bundle: nil)
        navigationItem.largeTitleDisplayMode = .never
    }
    required init?(coder: NSCoder) { fatalError() }

    private var collapsed: Bool { root?.isCollapsed ?? false }

    override func viewDidLoad() {
        super.viewDidLoad()
        var config = UICollectionLayoutListConfiguration(appearance: .insetGrouped)
        config.headerMode = .supplementary
        collectionView = UICollectionView(frame: view.bounds, collectionViewLayout: UICollectionViewCompositionalLayout.list(using: config))
        collectionView.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        collectionView.delegate = self
        collectionView.keyboardDismissMode = .onDrag
        view.addSubview(collectionView)

        let cell = UICollectionView.CellRegistration<UICollectionViewListCell, String> { [weak self] cell, _, name in
            guard let self, let s = model.skills.first(where: { $0.name == name }) else { return }
            let desc = Skills.description(of: s.text)
            cell.contentConfiguration = SkillRowConfiguration(name: s.name, meta: metaLine(s), description: desc)
            if cell.tag == 0, let row = cell.contentView as? SkillRowContentView {
                cell.tag = 1
                cell.separatorLayoutGuide.leadingAnchor.constraint(equalTo: row.textLeading).isActive = true
            }
            var acc: [UICellAccessory] = []
            let ver = Skills.version(of: s.text)
            if !ver.isEmpty { acc.append(.label(text: "v\(ver)", options: .init(font: Fonts.monoDigitsFootnote))) }
            if collapsed { acc.append(.disclosureIndicator()) }
            cell.accessories = acc
            cell.accessibilityLabel = "\(s.name), \(ver.isEmpty ? "" : "version \(ver), ")\(metaLine(s))\(desc.isEmpty ? "" : ", \(desc)")"
        }
        let header = UICollectionView.SupplementaryRegistration<UICollectionViewListCell>(elementKind: UICollectionView.elementKindSectionHeader) { [weak self] v, _, _ in
            guard let self else { return }
            var c = UIListContentConfiguration.header()
            let n = model.visible.count
            c.text = "\(n) skill\(n == 1 ? "" : "s")"
            v.contentConfiguration = c
        }
        dataSource = UICollectionViewDiffableDataSource(collectionView: collectionView) { cv, ip, item in
            cv.dequeueConfiguredReusableCell(using: cell, for: ip, item: item)
        }
        dataSource.supplementaryViewProvider = { cv, _, ip in cv.dequeueConfiguredReusableSupplementary(using: header, for: ip) }

        search.searchResultsUpdater = self
        search.obscuresBackgroundDuringPresentation = false
        search.searchBar.placeholder = "Search"
        search.searchBar.autocapitalizationType = .none
        navigationItem.searchController = search
        navigationItem.hidesSearchBarWhenScrolling = false
        navigationItem.preferredSearchBarPlacement = .stacked
        definesPresentationContext = true
        NotificationCenter.default.addObserver(self, selector: #selector(reload), name: SkillsModel.didChange, object: model)
        reload()
    }

    override func viewWillAppear(_ animated: Bool) {
        super.viewWillAppear(animated)
        reload()
    }

    @objc private func reload() {
        guard dataSource != nil else { return }
        title = model.library.title
        let unavailable = model.loadFailed || model.loading
        navigationItem.rightBarButtonItem = unavailable ? nil : UIBarButtonItem(systemItem: .add, primaryAction: UIAction { [weak self] _ in
            self?.model.sheet = SheetForm(kind: .newSkill); self?.root?.presentSheet()
        })
        navigationItem.rightBarButtonItem?.accessibilityLabel = "Add Skill"
        navigationItem.searchController = unavailable || model.skills.isEmpty ? nil : search
        if search.searchBar.text != model.query { search.searchBar.text = model.query }
        var snap = NSDiffableDataSourceSnapshot<Int, String>()
        let rows = unavailable ? [] : model.visible.map(\.name)
        if !rows.isEmpty {
            snap.appendSections([0])
            snap.appendItems(rows)
            snap.reconfigureItems(rows)
        }
        dataSource.apply(snap, animatingDifferences: false)
        collectionView.indexPathsForSelectedItems?.forEach { collectionView.deselectItem(at: $0, animated: false) }
        if !collapsed, let n = model.selected, let ip = dataSource.indexPath(for: n) {
            collectionView.selectItem(at: ip, animated: false, scrollPosition: [])
        }
        setNeedsUpdateContentUnavailableConfiguration()
    }

    override func updateContentUnavailableConfiguration(using state: UIContentUnavailableConfigurationState) {
        guard root != nil else { return }
        if model.loading {
            var c = UIContentUnavailableConfiguration.loading()
            c.text = "Loading Skills…"
            contentUnavailableConfiguration = c
        } else if model.loadFailed {
            var c = UIContentUnavailableConfiguration.empty()
            c.image = UIImage(systemName: "exclamationmark.triangle")
            c.text = "Skills Didn’t Load"
            c.secondaryText = loadFailedMessage
            var b = UIButton.Configuration.filled()
            b.title = "Try Again"
            c.button = b
            c.buttonProperties.primaryAction = UIAction { [weak self] _ in self?.model.loadFailed = false }
            contentUnavailableConfiguration = c
        } else if model.skills.isEmpty {
            var c = UIContentUnavailableConfiguration.empty()
            c.image = UIImage(systemName: "bolt")
            c.text = "No Skills"
            c.secondaryText = "Skills you add appear here, each a SKILL.md and the files beside it."
            var b = UIButton.Configuration.filled()
            b.title = "Add Skill…"
            c.button = b
            c.buttonProperties.primaryAction = UIAction { [weak self] _ in
                self?.model.sheet = SheetForm(kind: .newSkill); self?.root?.presentSheet()
            }
            contentUnavailableConfiguration = c
        } else if model.visible.isEmpty {
            var c = UIContentUnavailableConfiguration.search()
            c.text = "No Results for “\(model.query)”"
            contentUnavailableConfiguration = c
        } else {
            contentUnavailableConfiguration = nil
        }
    }

    func updateSearchResults(for searchController: UISearchController) {
        let text = searchController.searchBar.text ?? ""
        if text != model.query { model.query = text }
    }

    /// Every row opens its skill, so every row answers a touch.
    func collectionView(_ collectionView: UICollectionView, shouldHighlightItemAt indexPath: IndexPath) -> Bool {
        dataSource.itemIdentifier(for: indexPath) != nil
    }
    func collectionView(_ collectionView: UICollectionView, didSelectItemAt indexPath: IndexPath) {
        guard let name = dataSource.itemIdentifier(for: indexPath) else { return }
        root?.chooseSkill(name)
        if collapsed { collectionView.deselectItem(at: indexPath, animated: true) }
    }
}

extension Fonts {
    static var monoDigitsFootnote: UIFont {
        UIFontMetrics(forTextStyle: .footnote).scaledFont(for: .monospacedDigitSystemFont(ofSize: 13, weight: .regular))
    }
}
