import XCTest
import UIKit
@testable import Skills

/// Decision 011, only rows that act respond to a touch: the controllers' own `collectionView(_:shouldHighlightItemAt:)`
/// answers, asked of every row they show. No UI automation: the views are loaded off screen and the delegate is called
/// as UIKit calls it on touch-down.
final class TouchFeedbackTests: XCTestCase {
    private func everyIndexPath(_ cv: UICollectionView) -> [IndexPath] {
        (0..<cv.numberOfSections).flatMap { s in (0..<cv.numberOfItems(inSection: s)).map { IndexPath(item: $0, section: s) } }
    }

    func testSkillDetailHighlightsOnlyFilesAndAddFile() {
        let m = SkillsModel(); m.apply(script: "many,select:release-notes")
        let root = RootSplitViewController(model: m)
        let vc = root.detailVC!
        vc.loadViewIfNeeded()
        vc.reload()
        var seen: [SkillDetailViewController.Item: Bool] = [:]
        for ip in everyIndexPath(vc.collectionView) {
            let item = vc.dataSource.itemIdentifier(for: ip)!
            seen[item] = vc.collectionView(vc.collectionView, shouldHighlightItemAt: ip)
            XCTAssertEqual(vc.collectionView(vc.collectionView, shouldSelectItemAt: ip), seen[item], "\(item): highlight and select agree")
        }
        XCTAssertEqual(seen[.file("scripts/changes.sh")], true, "a file row highlights")
        XCTAssertEqual(seen[.file("template.md")], true, "a file row highlights")
        XCTAssertEqual(seen[.addFile], true, "Add File highlights")
        XCTAssertEqual(seen[.segmented], false, "the Preview/Source row does not")
        XCTAssertEqual(seen[.tags], false, "the Tags row does not (its chips are buttons)")
        XCTAssertEqual(seen[.body], false, "the body does not")
        let props = seen.filter { if case .prop = $0.key { return true }; return false }
        XCTAssertFalse(props.isEmpty, "Properties rows are shown")
        XCTAssertTrue(props.values.allSatisfy { !$0 }, "no Properties row highlights")
        XCTAssertEqual(seen.filter(\.value).count, 3, "only the two files and Add File")
    }

    func testLibraryAndListRowsAllHighlight() {
        let m = SkillsModel(); m.apply(script: "many,select:code-review")
        let root = RootSplitViewController(model: m)
        let lib = root.libraryVC!, list = root.listVC!
        lib.loadViewIfNeeded(); list.loadViewIfNeeded()
        let libRows = everyIndexPath(lib.collectionView), listRows = everyIndexPath(list.collectionView)
        XCTAssertGreaterThan(libRows.count, 1, "the Library shows All Skills and tags")
        XCTAssertEqual(listRows.count, m.visible.count, "the list shows every skill")
        XCTAssertTrue(libRows.allSatisfy { lib.collectionView(lib.collectionView, shouldHighlightItemAt: $0) }, "every Library row opens its library")
        XCTAssertTrue(listRows.allSatisfy { list.collectionView(list.collectionView, shouldHighlightItemAt: $0) }, "every skill row opens its skill")
    }

    func testFormSheetRowsNeverSelectOrHighlight() {
        let m = SkillsModel(); m.apply(script: "many,select:code-review")
        let root = RootSplitViewController(model: m)
        for form in [SheetForm(kind: .newSkill), SheetForm(kind: .newFile)] {
            let vc = FormSheetViewController(root: root, form: form)
            vc.loadViewIfNeeded()
            XCTAssertFalse(vc.collectionView.allowsSelection, "\(form.kind): rows host fields, no selection")
            let rows = everyIndexPath(vc.collectionView)
            XCTAssertFalse(rows.isEmpty)
            XCTAssertTrue(rows.allSatisfy { !vc.collectionView(vc.collectionView, shouldHighlightItemAt: $0) }, "\(form.kind): no row highlights")
        }
    }

    func testTouchHighlightStateIsAPressNotASelection() {
        let m = SkillsModel(); m.apply(script: designStates["touch-highlight-file"]!)
        XCTAssertEqual(m.pressed, "template.md")
        XCTAssertEqual(m.file, skillFile, "the pressed file is not opened")
        XCTAssertTrue(SkillDetailViewController.acts(.file("template.md")))
    }
}
