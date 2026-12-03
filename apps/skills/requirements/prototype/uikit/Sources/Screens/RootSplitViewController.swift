import UIKit
import ObjectiveC

/// Library, skills and skill (decision 005): a triple-column UISplitViewController. Wide, the three columns sit side by
/// side; where UIKit's automatic display mode hides the primary column (iPad portrait), the Library is behind the
/// sidebar button and slides over; compact, the split view collapses into one navigation stack with back buttons.
final class RootSplitViewController: UISplitViewController, UISplitViewControllerDelegate {
    let model: SkillsModel
    private(set) var libraryVC: LibraryViewController!
    private(set) var listVC: SkillListViewController!
    private(set) var detailVC: SkillDetailViewController!
    private var settled = false

    init(model: SkillsModel) {
        self.model = model
        super.init(style: .tripleColumn)
        libraryVC = LibraryViewController(root: self)
        listVC = SkillListViewController(root: self)
        detailVC = SkillDetailViewController(root: self, filePath: nil)
        let libraryNav = UINavigationController(rootViewController: libraryVC)
        libraryNav.navigationBar.prefersLargeTitles = true
        setViewController(libraryNav, for: .primary)
        setViewController(UINavigationController(rootViewController: listVC), for: .supplementary)
        setViewController(UINavigationController(rootViewController: detailVC), for: .secondary)
        // Decision 005: three columns wherever the split view is expanded. The `automatic` state shows UIKit's own choice.
        if LaunchOptions.stateName == "automatic" {
            preferredDisplayMode = .automatic
            preferredSplitBehavior = .automatic
        } else {
            preferredDisplayMode = .twoBesideSecondary
            preferredSplitBehavior = .tile
        }
        primaryBackgroundStyle = .sidebar
        delegate = self
        NotificationCenter.default.addObserver(self, selector: #selector(modelChanged), name: SkillsModel.didChange, object: model)
    }
    required init?(coder: NSCoder) { fatalError() }

    @objc private func modelChanged() { syncDetailStack(animated: settled) }

    func splitViewController(_ svc: UISplitViewController, topColumnForCollapsingToProposedTopColumn proposedTopColumn: UISplitViewController.Column) -> UISplitViewController.Column {
        switch model.column { case .sidebar: .primary; case .content: .supplementary; case .detail: model.selected == nil ? .supplementary : .secondary }
    }

    // MARK: Navigation (what a tap does)

    func chooseLibrary(_ l: Library) {
        model.chooseLibrary(l)
        if isCollapsed { show(.supplementary) } else if displayMode == .twoOverSecondary || displayMode == .oneOverSecondary { hide(.primary) }
    }
    func chooseSkill(_ name: String) {
        model.choose(name)
        if isCollapsed { show(.secondary) } else if displayMode == .twoOverSecondary { hide(.primary) }
    }
    func openFile(_ path: String) { model.open(path) }

    /// The detail stack follows the model: a file other than SKILL.md is pushed inside the skill, back pops it.
    func syncDetailStack(animated: Bool) {
        guard let nav = detailVC.navigationController else { return }
        if let path = model.file, path != skillFile, model.openFile != nil {
            if let top = nav.topViewController as? SkillDetailViewController, top.filePath == path { return }
            if nav.viewControllers.contains(detailVC) || !isCollapsed {
                nav.pushViewController(SkillDetailViewController(root: self, filePath: path), animated: animated)
            }
        } else if nav.viewControllers.contains(detailVC), nav.topViewController !== detailVC,
                  nav.topViewController is SkillDetailViewController {
            nav.popToViewController(detailVC, animated: animated)
        }
    }

    var topDetail: SkillDetailViewController {
        (detailVC.navigationController?.topViewController as? SkillDetailViewController) ?? detailVC
    }

    // MARK: Presentations

    func presentEditor() {
        guard let draft = model.editor else { return }
        let editor = EditorViewController(root: self, draft: draft)
        let nav = UINavigationController(rootViewController: editor)
        nav.modalPresentationStyle = .fullScreen
        present(nav, animated: settled)
    }

    func presentSheet() {
        guard let form = model.sheet else { return }
        let vc = FormSheetViewController(root: self, form: form)
        let nav = UINavigationController(rootViewController: vc)
        nav.modalPresentationStyle = .formSheet
        nav.preferredContentSize = CGSize(width: 540, height: 340)
        if let sheet = nav.sheetPresentationController {
            sheet.detents = [.medium(), .large()]
            sheet.prefersGrabberVisible = false
        }
        topPresenter.present(nav, animated: settled)
    }

    func presentAlert() {
        guard let a = model.alert else { return }
        let title: String, message: String, perform: () -> Void
        switch a {
        case .deleteSkill(let n):
            title = "Delete “\(n)”?"
            message = "Agents that ask for it are told there is no such skill. An agent given it before keeps its copy."
            perform = { [weak self] in self?.model.deleteSkill(n) }
        case .deleteFile(let p):
            title = "Delete “\(p)”?"
            message = "Agents given this skill earlier keep their copy."
            perform = { [weak self] in self?.model.deleteFile(p) }
        }
        let ac = UIAlertController(title: title, message: message, preferredStyle: .alert)
        ac.addAction(UIAlertAction(title: "Cancel", style: .cancel) { [weak self] _ in self?.model.alert = nil })
        ac.addAction(UIAlertAction(title: "Delete", style: .destructive) { _ in perform() })
        topPresenter.present(ac, animated: true)
    }

    var topPresenter: UIViewController {
        var p: UIViewController = self
        while let next = p.presentedViewController { p = next }
        return p
    }

    /// Opens what a launch state asks for (columns, a pushed file, the menu, the editor, a sheet, an alert, the toast),
    /// then calls back once it is on screen.
    func presentPendingState(_ done: @escaping () -> Void) {
        if isCollapsed {
            switch model.column {
            case .sidebar: break
            case .content: show(.supplementary)
            case .detail: show(model.selected == nil ? .supplementary : .secondary)
            }
        } else if model.sidebarOverlay {
            show(.primary)
        }
        syncDetailStack(animated: false)
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.6) { [self] in
            settled = true
            if model.editor != nil {
                presentEditor()
            } else if model.sheet != nil {
                presentSheet()
            } else if model.alert != nil {
                presentAlert()
            } else if model.menu != nil {
                topDetail.openMoreMenu()
            } else if model.copied {
                topDetail.showCopied()
            } else if let p = model.pressed {
                topDetail.pressFile(p)
            }
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.6) { [self] in
                if let editor = (presentedViewController as? UINavigationController)?.topViewController as? EditorViewController, model.discard {
                    editor.confirmDiscard()
                }
                done()
            }
        }
    }
}

/// Opens a UIMenu attached to a control (a bar button's menu) as a tap would, for the capture only. UIKit has no public
/// call for this; the kit's probe uses the same private selector.
func presentMenu(of interaction: UIContextMenuInteraction, at point: CGPoint) {
    let sel = NSSelectorFromString("_presentMenuAtLocation:")
    guard interaction.responds(to: sel), let m = class_getInstanceMethod(type(of: interaction), sel) else {
        print("SKILLS menu: _presentMenuAtLocation: unavailable"); return
    }
    typealias Fn = @convention(c) (AnyObject, Selector, CGPoint) -> Void
    unsafeBitCast(method_getImplementation(m), to: Fn.self)(interaction, sel, point)
}
