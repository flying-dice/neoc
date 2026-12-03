import UIKit

/// The Library column: a sidebar-appearance list with a Library group (All Skills) and a Tags group (each tag in use),
/// every row with its count. Large title "Skills".
final class LibraryViewController: UIViewController, UICollectionViewDelegate {
    enum Section: Int { case library, tags }
    private weak var root: RootSplitViewController?
    private var model: SkillsModel { root!.model }
    private(set) var collectionView: UICollectionView!
    private(set) var dataSource: UICollectionViewDiffableDataSource<Section, Library>!

    init(root: RootSplitViewController) {
        self.root = root
        super.init(nibName: nil, bundle: nil)
        title = "Skills"
        navigationItem.largeTitleDisplayMode = .always
    }
    required init?(coder: NSCoder) { fatalError() }

    private var collapsed: Bool { root?.isCollapsed ?? false }

    override func viewDidLoad() {
        super.viewDidLoad()
        var config = UICollectionLayoutListConfiguration(appearance: .sidebar)
        config.headerMode = .supplementary
        collectionView = UICollectionView(frame: view.bounds, collectionViewLayout: UICollectionViewCompositionalLayout.list(using: config))
        collectionView.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        collectionView.delegate = self
        view.addSubview(collectionView)

        let cell = UICollectionView.CellRegistration<UICollectionViewListCell, Library> { [weak self] cell, _, l in
            guard let self else { return }
            var c = UIListContentConfiguration.cell()
            c.text = l.title
            c.image = UIImage(systemName: l == .all ? "square.stack.3d.up" : "tag")
            c.secondaryText = "\(model.count(l))"
            c.prefersSideBySideTextAndSecondaryText = true
            c.textProperties.numberOfLines = 1
            cell.contentConfiguration = c
            cell.accessories = collapsed ? [.disclosureIndicator()] : []
            cell.accessibilityLabel = "\(l.title), \(model.count(l)) skill\(model.count(l) == 1 ? "" : "s")"
        }
        let header = UICollectionView.SupplementaryRegistration<UICollectionViewListCell>(elementKind: UICollectionView.elementKindSectionHeader) { v, _, ip in
            var c = UIListContentConfiguration.header()
            c.text = ip.section == 0 ? "Library" : "Tags"
            v.contentConfiguration = c
        }
        dataSource = UICollectionViewDiffableDataSource(collectionView: collectionView) { cv, ip, item in
            cv.dequeueConfiguredReusableCell(using: cell, for: ip, item: item)
        }
        dataSource.supplementaryViewProvider = { cv, kind, ip in cv.dequeueConfiguredReusableSupplementary(using: header, for: ip) }
        NotificationCenter.default.addObserver(self, selector: #selector(reload), name: SkillsModel.didChange, object: model)
        reload()
    }

    override func viewWillAppear(_ animated: Bool) {
        super.viewWillAppear(animated)
        reload()
    }

    @objc private func reload() {
        guard dataSource != nil else { return }
        var snap = NSDiffableDataSourceSnapshot<Section, Library>()
        if !model.loadFailed && !model.loading {
            snap.appendSections([.library])
            snap.appendItems([.all], toSection: .library)
            let tags = model.allTags
            if !tags.isEmpty {
                snap.appendSections([.tags])
                snap.appendItems(tags.map { Library.tag($0.name) }, toSection: .tags)
            }
            snap.reconfigureItems(snap.itemIdentifiers)
        }
        dataSource.apply(snap, animatingDifferences: false)
        if !collapsed, let ip = dataSource.indexPath(for: model.library) {
            collectionView.selectItem(at: ip, animated: false, scrollPosition: [])
        }
    }

    /// Every row opens its library, so every row answers a touch.
    func collectionView(_ collectionView: UICollectionView, shouldHighlightItemAt indexPath: IndexPath) -> Bool {
        dataSource.itemIdentifier(for: indexPath) != nil
    }
    func collectionView(_ collectionView: UICollectionView, didSelectItemAt indexPath: IndexPath) {
        guard let l = dataSource.itemIdentifier(for: indexPath) else { return }
        root?.chooseLibrary(l)
        if collapsed { collectionView.deselectItem(at: indexPath, animated: true) }
    }
}
