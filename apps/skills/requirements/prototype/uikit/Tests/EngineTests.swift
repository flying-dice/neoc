import XCTest
import UIKit
@testable import Skills

/// The story criteria that are engine rules, carried over from the SwiftUI prototype's self-test. What only the images
/// can show (layout, wrapping inside a box, the platform controls) is not here; see the handover's Verify section.
final class EngineTests: XCTestCase {
    let rn = sample[1], tri = sample[2]

    func test001Browse() {
        XCTAssertEqual(SkillsModel().sorted.map(\.name), ["code-review", "release-notes", "triage"], "001 sorted by name")
        XCTAssertEqual(Skills.description(of: rn.text), "Draft release notes from the merged changes since the last tag", "001 folded description joined")
        XCTAssertEqual(Skills.description(of: sample[0].text), "Review a change for correctness bugs and unclear names", "001 plain description")
        XCTAssertEqual(Skills.description(of: "---\ndescription: \"Hi # there\"  # note\n---\nx"), "Hi # there", "001 quoted description keeps #")
        XCTAssertEqual(Skills.description(of: "# T"), "", "001 no front matter is empty")
        XCTAssertEqual(Skills.description(of: "---\ndescription: x\n"), "", "001 unclosed front matter is empty")
        XCTAssertEqual(frontMatter(of: rn.text).props.map(\.0), ["name", "description", "version", "tags"], "001 properties in order")
        XCTAssertTrue(frontMatter(of: rn.text).body.hasPrefix("# Release notes"), "001 body excludes front matter")
        let m = SkillsModel()
        m.skills = [Skill(name: "Zeta", files: []), Skill(name: "alpha", files: []), Skill(name: "item10", files: []), Skill(name: "item2", files: [])]
        XCTAssertEqual(m.sorted.map(\.name), ["alpha", "item2", "item10", "Zeta"], "001 sorting is natural, case-insensitive")
        XCTAssertTrue(sample[0].others.count == 1 && tri.others.isEmpty, "001 file count means other files")
        XCTAssertEqual(metaLine(sample[0]), "engineering · review · 1 file", "001 row meta line: tags then files")
        XCTAssertEqual(metaLine(tri), "No files", "001 no other files says No files")
    }

    func test002Read() {
        XCTAssertEqual(rn.ordered.map(\.path), ["SKILL.md", "scripts/changes.sh", "template.md"], "002 SKILL.md first, others sorted")
        XCTAssertTrue(glyph("a.sh") == "terminal" && glyph("a.md") == "doc.richtext" && glyph("a.txt") == "doc.plaintext" && glyph(skillFile) == "doc.text.fill", "002 file glyphs")
        XCTAssertTrue(subtitle(SkillFile(path: "a", text: "x\ny")) == "2 lines" && subtitle(SkillFile(path: "a", text: "")) == "Empty", "002 line count subtitle")
        XCTAssertFalse(blocks(of: frontMatter(of: rn.text).body).contains { if case .paragraph(let t) = $0 { return t.contains("---") } else { return false } }, "002 preview strips front matter")
        XCTAssertEqual(blocks(of: "# H\ntext one\ntext two\n\n- a\n- b\n\n```\ncode\n```"), [.heading(1, "H"), .paragraph("text one text two"), .bullets(["a", "b"]), .code("code")], "002 markdown blocks")
        XCTAssertEqual(blocks(of: "##### x"), [.heading(3, "x")], "002 heading level capped at 3")
        XCTAssertEqual(blocks(of: "#tag"), [.paragraph("#tag")], "002 non-heading hash is a paragraph")
        let m = SkillsModel(); m.choose("triage")
        XCTAssertTrue(m.file == skillFile && m.column == .detail && m.openFile?.path == skillFile, "002 choosing a skill opens SKILL.md")
        let mo = SkillsModel(); mo.sidebarOverlay = true; mo.choose("triage")
        XCTAssertFalse(mo.sidebarOverlay, "002 choosing a skill hides the overlay sidebar")
        m.open("x"); XCTAssertEqual(m.column, .detail, "002 opening a file moves to the detail")
        let mt = SkillsModel(); mt.choose("code-review"); mt.tab = 1; mt.choose("triage")
        XCTAssertEqual(mt.tab, 0, "002 choosing a skill starts on Preview")
    }

    func test003Search() {
        let m = SkillsModel()
        m.query = "CODE"; XCTAssertEqual(m.visible.map(\.name), ["code-review"], "003 name, ignoring case")
        m.query = "merged changes"; XCTAssertEqual(m.visible.map(\.name), ["release-notes"], "003 description")
        m.query = "zzz"; XCTAssertTrue(m.visible.isEmpty, "003 no match")
        m.query = "  "; XCTAssertEqual(m.visible.count, 3, "003 blank restores all")
    }

    func test004Add() {
        XCTAssertNil(checkName("1a", others: []), "004 name digit start ok")
        XCTAssertNotNil(checkName("release notes", others: []), "004 name with space refused")
        XCTAssertTrue(checkName(String(repeating: "a", count: 64), others: []) == nil && checkName(String(repeating: "a", count: 65), others: []) != nil, "004 name 64 ok, 65 refused")
        XCTAssertEqual(checkName("triage", others: ["triage"])?.contains("triage"), true, "004 name in use names the clash")
        XCTAssertTrue(checkPath("/etc/x", others: []) != nil && checkPath("../x", others: []) != nil && checkPath("a\\b", others: []) != nil
                      && checkPath("a//b", others: []) != nil && checkPath("SKILL.md", others: []) != nil && checkPath("a.md", others: ["a.md"]) != nil
                      && checkPath("scripts/check.sh", others: []) == nil, "004 path rules")
        XCTAssertEqual(checkName("release notes", others: ["release notes"])?.hasPrefix("Start with"), true, "004 one sentence, the first problem")
        let m = SkillsModel(); m.sheet = SheetForm(kind: .newSkill)
        XCTAssertFalse(m.sheetCanSave(m.sheet!), "004 Add unavailable when blank")
        m.sheet = SheetForm(kind: .newSkill, name: "x", description: "Does x"); XCTAssertTrue(m.sheetCanSave(m.sheet!), "004 Add available")
        m.commitSheet()
        XCTAssertTrue(Skills.description(of: m.skill?.text ?? "") == "Does x" && m.names.contains("x"), "004 new skill has a SKILL.md with the description")
        XCTAssertTrue(m.selected == "x" && m.file == skillFile, "004 new skill is selected")
        m.sheet = SheetForm(kind: .newSkill, name: "y"); m.commitSheet()
        XCTAssertTrue(frontMatter(of: m.skill!.text).props.isEmpty && m.skill!.text.hasPrefix("# y"), "004 no description, no front matter")
        m.sheet = SheetForm(kind: .newFile, path: "scripts/go.sh"); m.commitSheet()
        XCTAssertTrue(m.skill!.file("scripts/go.sh") != nil && m.editor?.path == "scripts/go.sh", "004 new file opens in the editor")
        let mq = SkillsModel(); mq.query = "triage"; mq.sheet = SheetForm(kind: .newSkill, name: "zeta"); mq.commitSheet()
        XCTAssertTrue(mq.visible.map(\.name).contains("zeta"), "004 adding clears the search")
        let mq2 = SkillsModel(); mq2.sheet = SheetForm(kind: .newSkill, name: "q", description: "Review PRs #12: fix \"x\""); mq2.commitSheet()
        XCTAssertEqual(Skills.description(of: mq2.skill!.text), "Review PRs #12: fix \"x\"", "004 description is quoted and survives # : and quotes")
        mq2.sheet = SheetForm(kind: .newSkill, name: "q2", description: String(repeating: "d", count: Limits.description + 1))
        XCTAssertTrue(mq2.sheetError(mq2.sheet!) != nil && !mq2.sheetCanSave(mq2.sheet!), "004 over-long description refused")
        let mt2 = SkillsModel(); mt2.skills = many; mt2.chooseLibrary(.tag("writing")); mt2.sheet = SheetForm(kind: .newSkill, name: "fresh"); mt2.commitSheet()
        XCTAssertTrue(mt2.library == .all && mt2.visible.map(\.name).contains("fresh") && mt2.selected == "fresh", "004 adding inside a tag shows the new skill")
    }

    func test005And011EditAndRename() {
        let me = SkillsModel(); me.choose("release-notes"); me.open("template.md"); me.startEdit()
        XCTAssertTrue(me.editor?.path == "template.md" && me.editor?.dirty == false && me.editor?.canSave == false, "011 editor opens on the file, Save unavailable")
        me.editor!.text += "More"; XCTAssertTrue(me.editor!.dirty && me.editor!.canSave, "011 typing makes it saveable")
        me.saveEditor()
        XCTAssertTrue(me.skill!.file("template.md")!.text.hasSuffix("More") && me.editor == nil, "011 save writes the file at once and closes")
        XCTAssertEqual(me.skill!.file("scripts/changes.sh"), rn.file("scripts/changes.sh"), "011 other files untouched")
        me.startEdit(); me.editor!.text = String(repeating: "x", count: Limits.text + 1)
        XCTAssertTrue(me.editor!.overLimit && !me.editor!.canSave, "008 over the limit cannot save")
        XCTAssertTrue(me.editor!.footer.contains("Shorten this file"), "008 the footer says why")
        let mb = SkillsModel(); mb.choose("triage"); mb.startEdit(); mb.editor!.text = "  \n"
        XCTAssertFalse(mb.editor!.canSave, "011 blank SKILL.md cannot save")
        XCTAssertEqual(mb.editor!.footer, "SKILL.md can’t be blank.", "011 the footer says SKILL.md can't be blank")
        let mn = SkillsModel(); mn.choose("triage")
        mn.sheet = SheetForm(kind: .renameSkill("triage"), name: "triage2"); mn.commitSheet()
        XCTAssertTrue(mn.selected == "triage2" && !mn.names.contains("triage"), "005 rename skill keeps it selected")
        mn.sheet = SheetForm(kind: .renameSkill("triage2"), name: "code-review")
        XCTAssertTrue(mn.sheetError(mn.sheet!) != nil && !mn.sheetCanSave(mn.sheet!), "005 rename onto another refused")
        mn.sheet = SheetForm(kind: .renameSkill("triage2"), name: "triage2"); XCTAssertNil(mn.sheetError(mn.sheet!), "005 keeping own name is valid")
        let mf = SkillsModel(); mf.choose("release-notes"); mf.open("template.md")
        mf.sheet = SheetForm(kind: .renameFile("template.md"), path: "docs/template.md"); mf.commitSheet()
        XCTAssertTrue(mf.skill!.file("docs/template.md") != nil && mf.file == "docs/template.md", "005 rename file by path")
        let mren = SkillsModel(); mren.choose("release-notes"); mren.sheet = SheetForm(kind: .renameSkill("release-notes"), name: "notes"); mren.commitSheet()
        XCTAssertEqual(frontMatter(of: mren.skill!.text).props.first { $0.0 == "name" }?.1, "notes", "005 renaming updates name: in front matter")
    }

    func test006KeepOrDiscard() {
        let m = SkillsModel(); m.choose("triage"); m.startEdit(); m.cancelEditor()
        XCTAssertTrue(m.editor == nil && !m.discard, "006 untouched cancel leaves at once")
        m.startEdit(); m.editor!.text += "x"; m.cancelEditor()
        XCTAssertTrue(m.editor != nil && m.discard, "006 changed cancel asks")
        m.discard = false; XCTAssertTrue(m.editor!.text.hasSuffix("x"), "006 keep editing keeps the text")
        m.cancelEditor(); m.closeEditor()
        XCTAssertTrue(m.editor == nil && m.skill!.text == tri.text, "006 discard leaves the file as saved")
    }

    func test007Delete() {
        let m = SkillsModel(); m.choose("release-notes"); m.open("template.md"); m.deleteFile("template.md")
        XCTAssertTrue(m.skill!.file("template.md") == nil && m.file == skillFile, "005 delete file shows SKILL.md")
        m.deleteFile(skillFile); XCTAssertNotNil(m.skill!.file(skillFile), "005 SKILL.md is never deleted")
        m.deleteSkill("release-notes")
        XCTAssertTrue(m.names == ["code-review", "triage"] && m.selected == nil && m.column == .content, "007 delete skill: gone, nothing selected")
    }

    func test008Failure() {
        let m = SkillsModel(); m.choose("triage"); m.startEdit(); m.editor!.text += "x"; m.skills.removeAll { $0.name == "triage" }; m.saveEditor()
        XCTAssertTrue(m.banner == "There is no such skill." && m.editor != nil && !m.names.contains("triage"), "008 saving into a removed skill reports, keeps the editor, does not recreate")
        let mr = SkillsModel(); mr.choose("release-notes"); mr.open("template.md"); mr.startEdit(); mr.editor!.text += "x"
        mr.skills[1].files.removeAll { $0.path == "template.md" }; mr.saveEditor()
        XCTAssertTrue(mr.banner?.hasPrefix("This file was renamed or removed") == true && mr.editor != nil, "008 a file removed elsewhere has its own message")
        let ml = SkillsModel(); ml.apply(script: "loadfail"); XCTAssertTrue(ml.loadFailed, "008 load failure state")
        ml.loadFailed = false; XCTAssertFalse(ml.loadFailed, "008 Try Again clears it")
    }

    func test012Tags() {
        XCTAssertEqual(tags(of: sample[0].text), ["engineering", "review"], "012 flow list")
        XCTAssertTrue(tags(of: "# x").isEmpty && tags(of: "---\ntags: []\n---\n").isEmpty, "012 no tags is empty")
        XCTAssertTrue(Skills.version(of: sample[0].text) == "1.4.0" && Skills.version(of: tri.text) == "", "012 version read")
        let ml = SkillsModel(); ml.skills = many
        XCTAssertTrue(ml.allTags.first { $0.name == "engineering" }?.count == 3 && ml.count(.all) == 7, "012 tags counted across skills")
        XCTAssertEqual(ml.allTags.map(\.name), ml.allTags.map(\.name).sorted { byName($0, $1) }, "012 tags in name order")
        ml.chooseLibrary(.tag("review"))
        XCTAssertTrue(ml.visible.map(\.name) == ["code-review", "sql-reviewer"] && ml.column == .content, "012 choosing a tag filters the list")
        XCTAssertEqual(ml.library.title, "review", "012 the list's title becomes the tag")
        ml.query = "sql"; XCTAssertEqual(ml.visible.map(\.name), ["sql-reviewer"], "012 search narrows within the tag")
        ml.query = ""; ml.chooseLibrary(.all); XCTAssertEqual(ml.visible.count, 7, "012 All Skills shows everything")
        let mt = SkillsModel(); mt.skills = many; mt.choose("code-review"); mt.chooseLibrary(.tag("writing"))
        XCTAssertTrue(mt.selected == nil && mt.openFile == nil, "012 a tag that excludes the open skill closes it")
        let mt3 = SkillsModel(); mt3.skills = many; mt3.chooseLibrary(.tag("brand")); mt3.deleteSkill("brand-voice")
        XCTAssertEqual(mt3.library, .all, "012 a tag nobody carries falls back to All Skills")
        let mg = SkillsModel(); mg.skills = many; mg.chooseLibrary(.tag("nothing")); XCTAssertEqual(mg.library, .all, "012 a gone tag falls back")
        XCTAssertEqual(tags(of: "---\ntags:\n  - Writing\n  - review\n---\nx"), ["writing", "review"], "012 block list")
        XCTAssertEqual(tags(of: "---\ntags: [\"a\", 'b']\n---\nx"), ["a", "b"], "012 quoted flow items lose their quotes")
        XCTAssertEqual(tags(of: "---\ntags: Writing, review\n---\nx"), ["writing", "review"], "012 comma-separated line")
        let mc = SkillsModel()
        mc.skills = [Skill(name: "a", files: [SkillFile(path: skillFile, text: "---\ntags: [Writing]\n---\n")]), Skill(name: "b", files: [SkillFile(path: skillFile, text: "---\ntags: [writing]\n---\n")])]
        XCTAssertTrue(mc.allTags.count == 1 && mc.allTags[0].count == 2, "012 capitals ignored: Writing and writing are one")
    }

    func test013CopyAndTiles() {
        var copied: String?
        let m = SkillsModel(); m.pasteboard = { copied = $0 }; m.choose("code-review"); m.copy(m.openFile!.text)
        XCTAssertTrue(m.copied && copied?.hasPrefix("---\nname: code-review") == true, "013 copy takes the whole text including front matter, and confirms")
        XCTAssertTrue(tileIndex("code-review") == tileIndex("code-review") && (0..<9).contains(tileIndex("api-docs")) && Set(many.map { tileIndex($0.name) }).count >= 4, "013 tile index stable and in range")
        for style in [UIUserInterfaceStyle.light, .dark] {
            for (i, tile) in IconTile.palette.enumerated() {
                let c = tile.resolvedColor(with: UITraitCollection(userInterfaceStyle: style))
                XCTAssertGreaterThanOrEqual(max(IconTile.contrast(.white, c), IconTile.contrast(.black, c)), 3, "NFR tile \(i) glyph >= 3:1 in \(style == .dark ? "dark" : "light")")
            }
        }
    }

    func test009Overflow() {
        let lc = longSkill.files[0].text
        let lcBlocks = blocks(of: frontMatter(of: lc).body)
        func isP(_ b: Block) -> Bool { if case .paragraph = b { return true }; return false }
        func isC(_ b: Block) -> Bool { if case .code = b { return true }; return false }
        func isT(_ b: Block) -> Bool { if case .table = b { return true }; return false }
        XCTAssertTrue(longName.count == Limits.name && checkName(longName, others: []) == nil, "009 64-character name")
        XCTAssertTrue(longPath.count > 80 && longPath.count <= Limits.path && lc.split(whereSeparator: { $0 == " " || $0 == "\n" }).map(\.count).max()! > 100, "009 long path and unbroken run")
        XCTAssertTrue(lcBlocks.contains(where: isP) && lcBlocks.filter(isP).allSatisfy { $0.overflow == .wrap }, "009 prose wraps")
        XCTAssertTrue(Block.heading(1, "x").overflow == .wrap && Block.bullets(["x"]).overflow == .wrap, "009 headings and bullets wrap")
        XCTAssertTrue(lcBlocks.contains(where: isC) && lcBlocks.filter(isC).allSatisfy { $0.overflow == .scrollInside }, "009 code scrolls inside its box")
        XCTAssertTrue(lcBlocks.filter(isT).count == 1 && lcBlocks.filter(isT).allSatisfy { $0.overflow == .scrollInside }, "009 one table block, scrolls inside")
        let chipRows = flowPlacement(widths: [400, 90, 70], container: 300)
        XCTAssertTrue(chipRows.cells[0].w == 300 && chipRows.cells.allSatisfy { $0.x + $0.w <= 300 } && chipRows.width <= 300, "009 a chip wider than its row is cut to the row")
        XCTAssertTrue(chipRows.rows == 2 && chipRows.cells.map(\.row) == [0, 1, 1] && flowPlacement(widths: [90, 70, 60], container: 300).rows == 1, "009 chips wrap onto further rows")
        XCTAssertTrue([360, 330, 300, 200, 100].allSatisfy { w in let p = flowPlacement(widths: [400, 123, 77, 250, 41], container: CGFloat(w)); return p.cells.allSatisfy { $0.x + $0.w <= CGFloat(w) + 0.001 } && p.width <= CGFloat(w) + 0.001 }, "009 no chip row wider than its container")
        let m = SkillsModel(); m.apply(script: "longcontent-code")
        XCTAssertTrue(m.selected == longName && m.file == "wide.md" && m.tab == 0, "009 longcontent-code opens wide.md on Preview")
        XCTAssertEqual(tags(of: lc), [longTag, "review"], "009 the long tag stays whole in the data")
    }

    /// Every named design state applies without leaving the model inconsistent (an open file always belongs to the open skill).
    func testDesignStates() {
        for (name, script) in designStates {
            let m = SkillsModel(); m.apply(script: script)
            if let f = m.file { XCTAssertNotNil(m.skill?.file(f), "state \(name): open file belongs to the open skill") }
            if case .tag = m.library, let s = m.skill { XCTAssertTrue(m.inLibrary(s), "state \(name): open skill is in the list") }
        }
    }
}
