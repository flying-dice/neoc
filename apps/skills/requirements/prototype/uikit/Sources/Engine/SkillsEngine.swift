// The Skills engine: no UIKit, so the unit tests drive it directly. Carried over from the earlier SwiftUI prototype
// (front matter, tags and version, limits, validation, the Markdown block parser, the overflow rules) with its
// behaviour unchanged; only the pasteboard moved out to the UI.

import Foundation
import CoreGraphics

struct SkillFile: Equatable { var path: String; var text: String }
struct Skill: Equatable { var name: String; var files: [SkillFile] }   // files[0] is always SKILL.md
let skillFile = "SKILL.md"

extension Skill {
    var text: String { files.first(where: { $0.path == skillFile })?.text ?? "" }
    var others: [SkillFile] { files.filter { $0.path != skillFile }.sorted { byName($0.path, $1.path) } }
    var ordered: [SkillFile] { [SkillFile(path: skillFile, text: text)] + others }
    func file(_ p: String) -> SkillFile? { files.first { $0.path == p } }
}

/// Front matter lines (key, value) and the body after it. A folded or literal value is joined into one line.
func frontMatter(of text: String) -> (props: [(String, String)], body: String) {
    let lines = text.components(separatedBy: "\n")
    guard lines.first?.trimmingCharacters(in: .whitespaces) == "---",
          let end = lines.dropFirst().firstIndex(where: { $0.trimmingCharacters(in: .whitespaces) == "---" }) else { return ([], text) }
    var props: [(String, String)] = []
    var i = 1
    while i < end {
        let l = lines[i]
        if let c = l.firstIndex(of: ":"), !l.hasPrefix(" "), !l.hasPrefix("#") {
            let key = String(l[..<c]); var v = String(l[l.index(after: c)...]).trimmingCharacters(in: .whitespaces)
            if v.isEmpty, i + 1 < end, lines[i + 1].trimmingCharacters(in: .whitespaces).hasPrefix("- ") {
                // a block list: indented "- item" lines, kept as "a, b"
                var items: [String] = []; var j = i + 1
                while j < end, lines[j].trimmingCharacters(in: .whitespaces).hasPrefix("- ") { items.append(String(lines[j].trimmingCharacters(in: .whitespaces).dropFirst(2))); j += 1 }
                v = items.joined(separator: ", "); i = j - 1
            } else if [">", "|", ">-", "|-"].contains(v) {
                var parts: [String] = []; var j = i + 1
                while j < end, lines[j].hasPrefix(" ") || lines[j].isEmpty { parts.append(lines[j].trimmingCharacters(in: .whitespaces)); j += 1 }
                v = parts.filter { !$0.isEmpty }.joined(separator: " "); i = j - 1
            } else if v.first == "\"" {
                // double-quoted: read to the closing quote, honouring \" and \\
                var out = "", esc = false, closed = false
                for ch in v.dropFirst() {
                    if esc { out.append(ch); esc = false } else if ch == "\\" { esc = true } else if ch == "\"" { closed = true; break } else { out.append(ch) }
                }
                v = closed ? out : v
            } else if v.first == "'", let close = v.dropFirst().firstIndex(of: "'") {
                v = String(v[v.index(after: v.startIndex)..<close])
            } else if let h = v.range(of: " #") { v = String(v[..<h.lowerBound]).trimmingCharacters(in: .whitespaces) }
            props.append((key, v))
        }
        i += 1
    }
    return (props, lines[(end + 1)...].joined(separator: "\n").trimmingCharacters(in: .newlines))
}
func tags(of text: String) -> [String] {
    var v = frontMatter(of: text).props.first { $0.0 == "tags" }?.1 ?? ""
    if v.hasPrefix("[") && v.hasSuffix("]") { v = String(v.dropFirst().dropLast()) }
    return v.split(separator: ",").map { $0.trimmingCharacters(in: CharacterSet.whitespaces.union(CharacterSet(charactersIn: "\"'"))).lowercased() }.filter { !$0.isEmpty }
}
func version(of text: String) -> String { frontMatter(of: text).props.first { $0.0 == "version" }?.1 ?? "" }
/// A stable tile colour for a skill: an index into the palette, from its name.
func tileIndex(_ name: String) -> Int { name.unicodeScalars.reduce(0) { ($0 &* 31 &+ Int($1.value)) % 10_007 } % 9 }
func description(of text: String) -> String { frontMatter(of: text).props.first { $0.0 == "description" }?.1 ?? "" }

enum Limits { static let name = 64, text = 200_000, path = 500, description = 1000 }
func byName(_ a: String, _ b: String) -> Bool { a.localizedStandardCompare(b) == .orderedAscending }

/// One sentence, the first problem; nil when fine. Blank is not an error (it only gates the button).
func checkName(_ raw: String, others: [String]) -> String? {
    let n = raw.trimmingCharacters(in: .whitespaces)
    if n.isEmpty { return nil }
    if n.count > Limits.name { return "Use \(Limits.name) characters or fewer." }
    if n.range(of: "^[A-Za-z0-9][A-Za-z0-9._-]*$", options: .regularExpression) == nil {
        return "Start with a letter or digit, then use letters, digits, “.”, “_” or “-”, like release-notes."
    }
    if others.contains(n) { return "There is a skill named “\(n)” already." }
    return nil
}
func checkPath(_ raw: String, others: [String]) -> String? {
    let p = raw.trimmingCharacters(in: .whitespaces)
    if p.isEmpty { return nil }
    if p.count > Limits.path { return "Use \(Limits.path) characters or fewer." }
    if p.hasPrefix("/") || p.contains("\\") { return "Use a relative path with “/” between folders, like scripts/check.sh." }
    if p.split(separator: "/", omittingEmptySubsequences: false).contains(where: { $0.isEmpty || $0 == "." || $0 == ".." }) {
        return "A path cannot have empty parts, “.” or “..”."
    }
    if p == skillFile { return "SKILL.md is the skill itself. Choose another path." }
    if others.contains(p) { return "Another file already has this path. Try another, like scripts/check-2.sh." }
    return nil
}

func subtitle(_ f: SkillFile) -> String {
    let n = f.text.isEmpty ? 0 : f.text.split(separator: "\n", omittingEmptySubsequences: false).count
    return n == 0 ? "Empty" : "\(n) line\(n == 1 ? "" : "s")"
}
/// SF Symbol for a file row.
func glyph(_ path: String) -> String {
    if path == skillFile { return "doc.text.fill" }
    if path.hasSuffix(".sh") { return "terminal" }
    if path.hasSuffix(".md") { return "doc.richtext" }
    return "doc.plaintext"
}
func isMarkdown(_ path: String) -> Bool { path.lowercased().hasSuffix(".md") }
/// The row's metadata line: tags, then the number of other files.
func metaLine(_ s: Skill) -> String {
    let n = s.others.count
    return (tags(of: s.text) + [n == 0 ? "No files" : "\(n) file\(n == 1 ? "" : "s")"]).joined(separator: " · ")
}

enum Block: Equatable { case heading(Int, String), paragraph(String), bullets([String]), code(String), table(String) }
/// What a block does when its content is wider than the page (decision 009): prose wraps anywhere; code and tables
/// scroll sideways inside their own box. Nothing ever widens the page.
enum Overflow: Equatable { case wrap, scrollInside }
extension Block { var overflow: Overflow { switch self { case .code, .table: .scrollInside; default: .wrap } } }
/// Where chips land in a wrapping row: a chip wider than the row is cut to the row (the chip truncates its text), so a
/// row never exceeds `container`. The Properties tag row places its buttons with it.
func flowPlacement(widths: [CGFloat], container: CGFloat, spacing: CGFloat = 8) -> (cells: [(x: CGFloat, row: Int, w: CGFloat)], rows: Int, width: CGFloat) {
    var x: CGFloat = 0, row = 0, widest: CGFloat = 0, cells: [(x: CGFloat, row: Int, w: CGFloat)] = []
    for raw in widths {
        let w = min(raw, container)
        if x > 0, x + w > container { x = 0; row += 1 }
        cells.append((x, row, w)); widest = max(widest, x + w); x += w + spacing
    }
    return (cells, widths.isEmpty ? 0 : row + 1, widest)
}
/// A small Markdown block parser for the preview: headings, bullet lists, fenced code, tables, paragraphs.
func blocks(of md: String) -> [Block] {
    var out: [Block] = [], para: [String] = [], items: [String] = [], code: [String] = [], table: [String] = [], inCode = false
    func flush() {
        if !para.isEmpty { out.append(.paragraph(para.joined(separator: " "))); para = [] }
        if !items.isEmpty { out.append(.bullets(items)); items = [] }
        if !table.isEmpty { out.append(.table(table.joined(separator: "\n"))); table = [] }
    }
    for line in md.components(separatedBy: "\n") {
        if line.hasPrefix("```") { if inCode { out.append(.code(code.joined(separator: "\n"))); code = [] } else { flush() }; inCode.toggle(); continue }
        if inCode { code.append(line); continue }
        let t = line.trimmingCharacters(in: .whitespaces)
        if t.isEmpty { flush(); continue }
        if t.hasPrefix("|") { if !para.isEmpty || !items.isEmpty { flush() }; table.append(t); continue }
        if !table.isEmpty { flush() }
        if let h = t.firstIndex(where: { $0 != "#" }), t.hasPrefix("#"), t[h] == " " {
            flush(); out.append(.heading(min(t.distance(from: t.startIndex, to: h), 3), String(t[t.index(after: h)...]))); continue
        }
        if t.hasPrefix("- ") || t.hasPrefix("* ") { if !para.isEmpty { out.append(.paragraph(para.joined(separator: " "))); para = [] }; items.append(String(t.dropFirst(2))); continue }
        if !items.isEmpty { out.append(.bullets(items)); items = [] }
        para.append(t)
    }
    if inCode { out.append(.code(code.joined(separator: "\n"))) }
    flush()
    return out
}

enum SheetKind: Equatable { case newSkill, renameSkill(String), newFile, renameFile(String) }
struct SheetForm: Equatable {
    var kind: SheetKind; var name = ""; var description = ""; var path = ""
    var title: String {
        switch kind { case .newSkill: "New Skill"; case .renameSkill: "Rename Skill"; case .newFile: "New File"; case .renameFile: "Rename File" }
    }
    var confirm: String {
        switch kind { case .newSkill, .newFile: "Add"; default: "Save" }
    }
    var isSkill: Bool { switch kind { case .newSkill, .renameSkill: true; default: false } }
}

struct EditorDraft: Equatable {
    var skill: String; var path: String; var original: String; var text: String; var preview = false
    var dirty: Bool { text != original }
    var overLimit: Bool { text.count > Limits.text }
    var canSave: Bool { dirty && !overLimit && (path != skillFile || !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty) }
    var lineCount: Int { text.isEmpty ? 1 : text.split(separator: "\n", omittingEmptySubsequences: false).count }
    /// The editor's footer: counts, or the reason Save is unavailable.
    var footer: String {
        if overLimit { return "\(text.count.formatted()) of \(Limits.text.formatted()) characters. Shorten this file to save it." }
        if path == skillFile && dirty && !canSave { return "SKILL.md can’t be blank." }
        return "\(lineCount) line\(lineCount == 1 ? "" : "s") · \(text.count.formatted()) of \(Limits.text.formatted()) characters"
    }
}

/// Which column is on top when the split view is collapsed into one stack.
enum Col { case sidebar, content, detail }
enum Library: Equatable, Hashable {
    case all, tag(String)
    var title: String { switch self { case .all: "All Skills"; case .tag(let t): t } }
}
enum Alert: Equatable { case deleteSkill(String), deleteFile(String) }
enum Menu: Equatable { case skill, file }

let refusedMessage = "The host didn’t answer, so nothing was saved. Your changes are still here."
let loadFailedMessage = "The host didn’t answer. Check that it is running, then try again."

let sample: [Skill] = [
    Skill(name: "code-review", files: [
        SkillFile(path: skillFile, text: "---\nname: code-review\ndescription: Review a change for correctness bugs and unclear names\nversion: 1.4.0\ntags: [engineering, review]\n---\n# Code review\nRead the **diff** first, then the tests.\n\n## Check\n- Does it handle the empty case?\n- Are errors explicit?\n- Is each name honest?\n\nReport findings with `file:line`."),
        SkillFile(path: "checklist.md", text: "# Checklist\n- Empty input\n- Large input\n- Concurrent callers")]),
    Skill(name: "release-notes", files: [
        SkillFile(path: skillFile, text: "---\nname: release-notes\ndescription: >\n  Draft release notes from the\n  merged changes since the last tag\nversion: 0.9.2\ntags: [writing, engineering]\n---\n# Release notes\nGroup changes by area, newest first.\n\n## Steps\n- Run `scripts/changes.sh`\n- Group by area\n- Fill in `template.md`\n\n```\nscripts/changes.sh > changes.txt\n```\n\nKeep each entry to one line."),
        SkillFile(path: "scripts/changes.sh", text: "#!/bin/sh\n# List merged changes since the last tag\ngit log --oneline \"$(git describe --tags --abbrev=0)\"..HEAD"),
        SkillFile(path: "template.md", text: "# {{version}}\n\n## Added\n\n## Fixed\n")]),
    Skill(name: "triage", files: [SkillFile(path: skillFile, text: "# Triage\nSort incoming reports by severity, then by age.")]),
]

/// A skill with content that does not fit: a 64-character name (the limit), a long unbroken description and tag, a long
/// path, a very long unbroken line, a long URL, a wide code block and a wide table.
let longName = "an-unusually-long-skill-name-that-reaches-the-sixty-four-limit-x"
let longTag = "a-tag-that-is-far-too-long-to-fit-beside-anything-on-a-phone-screen"
let longPath = "references/deeply/nested/folder/with-an-unreasonably-long-file-name-that-cannot-fit-in-a-row.md"
let longSkill = Skill(name: longName, files: [
    SkillFile(path: skillFile, text: "---\nname: \(longName)\ndescription: https://example.com/an/extremely/long/address/that/has/no/spaces/at/all/and/keeps/going/until/the/end/of/the/line/index.html?utm=1234567890\nversion: 12.34.56\ntags: [\(longTag), review]\n---\n# A long unbroken line\nUnbrokenUnbrokenUnbrokenUnbrokenUnbrokenUnbrokenUnbrokenUnbrokenUnbrokenUnbrokenUnbrokenUnbrokenUnbrokenUnbroken ends here.\n\nRead https://example.com/docs/a/very/long/path/without/any/break/in/it/at/all/and/more/and/more/and/more/please.\n\n```\nlet result = try await client.send(request, retries: 3, timeout: .seconds(30), headers: [\"X-Trace\": traceID, \"X-Tenant\": tenantID])\n```\n\n| Name | Owner | Last run | Duration | Result | Notes |\n| --- | --- | --- | --- | --- | --- |\n| nightly-integration | platform | 2026-11-30 02:00 | 41m12s | passed | none |\n"),
    SkillFile(path: longPath, text: "# A file with a long name\nThe row truncates its name in the middle."),
    SkillFile(path: "wide.md", text: "# Wide content\nA code block and a table, each wider than the screen, scroll inside their own box.\n\n```\nlet result = try await client.send(request, retries: 3, timeout: .seconds(30), headers: [\"X-Trace\": traceID, \"X-Tenant\": tenantID])\n```\n\n| Name | Owner | Last run | Duration | Result | Notes |\n| --- | --- | --- | --- | --- | --- |\n| nightly-integration | platform | 2026-11-30 02:00 | 41m12s | passed | none |\n\nProse around them still wraps."),
])
func quick(_ name: String, _ desc: String, _ version: String, _ tags: String) -> Skill {
    Skill(name: name, files: [SkillFile(path: skillFile, text: "---\nname: \(name)\ndescription: \(desc)\nversion: \(version)\ntags: [\(tags)]\n---\n# \(name)\nFollow the steps in order.\n\n- Read the input\n- Do the work\n- Report back")])
}
let many: [Skill] = (sample + [
    quick("brand-voice", "Rewrite copy in the company voice: plain, warm, specific", "0.3.0", "writing, brand"),
    quick("sql-reviewer", "Check SQL for correctness, performance and injection risks", "2.0.1", "data, review"),
    quick("meeting-summary", "Turn a transcript or notes into decisions, actions and open questions", "1.1.0", "writing, productivity"),
    quick("incident-postmortem", "Structure a blameless postmortem with timeline, impact and root cause", "0.1.0", "operations"),
    quick("api-docs", "Generate reference documentation from an OpenAPI file or source code", "1.0.0", "engineering, docs"),
]).filter { $0.name != "triage" }

/// The window's state and every rule that changes it. The UI observes `SkillsModel.didChange` and redraws; it never
/// changes state except through these methods, so the unit tests cover what a tap does.
final class SkillsModel {
    static let didChange = Notification.Name("SkillsModel.didChange")

    var skills: [Skill] = sample { didSet { changed() } }
    var query = "" { didSet { changed() } }
    var selected: String? { didSet { changed() } }
    var file: String? { didSet { changed() } }
    var column: Col = .sidebar
    var editor: EditorDraft?
    var sheet: SheetForm?
    var alert: Alert?
    var menu: Menu?
    var discard = false
    var sidebarOverlay = false
    var library: Library = .all { didSet { changed() } }
    var tab = 0 { didSet { changed() } }          // 0 Preview, 1 Source
    var copied = false
    /// A file row shown pressed (finger down, not yet lifted): the capture of the touch highlight. Not a selection.
    var pressed: String?
    var loadFailed = false { didSet { changed() } }
    var loading = false { didSet { changed() } }
    var banner: String?
    /// Where copied text goes; the UI sets the pasteboard, the tests leave it out.
    var pasteboard: ((String) -> Void)?

    private var batching = 0
    private func changed() { if batching == 0 { NotificationCenter.default.post(name: Self.didChange, object: self) } }
    /// Several changes, one notification.
    func batch(_ body: () -> Void) { batching += 1; body(); batching -= 1; changed() }

    var names: [String] { skills.map(\.name) }
    var sorted: [Skill] { skills.sorted { byName($0.name, $1.name) } }
    func matches(_ s: Skill) -> Bool {
        let q = query.trimmingCharacters(in: .whitespaces).lowercased()
        return q.isEmpty || s.name.lowercased().contains(q) || description(of: s.text).lowercased().contains(q)
    }
    func inLibrary(_ s: Skill) -> Bool { if case .tag(let t) = library { return tags(of: s.text).contains(t) }; return true }
    var visible: [Skill] { sorted.filter { inLibrary($0) && matches($0) } }
    /// Tags from every skill's front matter, with how many skills carry each.
    var allTags: [(name: String, count: Int)] {
        var c: [String: Int] = [:]
        for s in skills { for t in Set(tags(of: s.text)) { c[t, default: 0] += 1 } }
        return c.map { (name: $0.key, count: $0.value) }.sorted { byName($0.name, $1.name) }
    }
    func count(_ l: Library) -> Int { if case .tag(let t) = l { return skills.filter { tags(of: $0.text).contains(t) }.count }; return skills.count }
    /// A tag nobody carries any more is not a place to be: fall back to All Skills.
    func normalizeLibrary() { if case .tag(let t) = library, !skills.contains(where: { tags(of: $0.text).contains(t) }) { library = .all } }
    func chooseLibrary(_ l: Library) {
        batch {
            library = l; column = .content; sidebarOverlay = false; normalizeLibrary()
            if let n = selected, let sk = skills.first(where: { $0.name == n }), !inLibrary(sk) { selected = nil; file = nil }   // no open item outside the list
        }
    }
    func copy(_ text: String) { pasteboard?(text); copied = true }
    var skill: Skill? { skills.first { $0.name == selected } }
    var openFile: SkillFile? { skill.flatMap { s in file.flatMap { s.file($0) } } }

    func choose(_ name: String) { batch { selected = name; file = skillFile; column = .detail; tab = 0; sidebarOverlay = false } }
    func open(_ path: String) { batch { file = path; column = .detail; tab = 0 } }

    func startEdit() {
        guard let s = skill, let f = openFile else { return }
        editor = EditorDraft(skill: s.name, path: f.path, original: f.text, text: f.text)
    }

    /// Saving a file writes it to the skill at once (decision 006). A skill removed elsewhere is reported, not recreated.
    func saveEditor() {
        guard let e = editor, e.canSave else { return }
        guard let i = skills.firstIndex(where: { $0.name == e.skill }) else { banner = "There is no such skill."; return }
        guard let j = skills[i].files.firstIndex(where: { $0.path == e.path }) else {
            banner = "This file was renamed or removed elsewhere, so it can’t be saved. Copy your text, then discard."; return
        }
        batch { skills[i].files[j].text = e.text; editor = nil; banner = nil; normalizeLibrary() }
    }
    func closeEditor() { editor = nil; banner = nil; discard = false }
    func cancelEditor() { if editor?.dirty == true { discard = true } else { closeEditor() } }

    func sheetError(_ f: SheetForm) -> String? {
        switch f.kind {
        case .newSkill:
            if f.description.count > Limits.description { return "Use \(Limits.description) characters or fewer for the description." }
            return checkName(f.name, others: names)
        case .renameSkill(let old): return checkName(f.name, others: names.filter { $0 != old })
        case .newFile: return checkPath(f.path, others: skill?.files.map(\.path) ?? [])
        case .renameFile(let old): return checkPath(f.path, others: (skill?.files.map(\.path) ?? []).filter { $0 != old })
        }
    }
    func sheetCanSave(_ f: SheetForm) -> Bool {
        let filled = f.isSkill ? !f.name.trimmingCharacters(in: .whitespaces).isEmpty : !f.path.trimmingCharacters(in: .whitespaces).isEmpty
        return filled && sheetError(f) == nil
    }
    func commitSheet() {
        guard let f = sheet, sheetCanSave(f) else { return }
        let name = f.name.trimmingCharacters(in: .whitespaces), path = f.path.trimmingCharacters(in: .whitespaces)
        batch {
            switch f.kind {
            case .newSkill:
                let d = f.description.trimmingCharacters(in: .whitespaces)
                let quoted = d.replacingOccurrences(of: "\\", with: "\\\\").replacingOccurrences(of: "\"", with: "\\\"")
                let text = (d.isEmpty ? "" : "---\ndescription: \"\(quoted)\"\n---\n") + "# \(name)\n"
                skills.append(Skill(name: name, files: [SkillFile(path: skillFile, text: text)])); query = ""; library = .all; choose(name)
            case .renameSkill(let old):
                if let i = skills.firstIndex(where: { $0.name == old }) {
                    skills[i].name = name; selected = name
                    if let j = skills[i].files.firstIndex(where: { $0.path == skillFile }) {
                        skills[i].files[j].text = skills[i].files[j].text.replacingOccurrences(of: "\nname: \(old)\n", with: "\nname: \(name)\n")
                    }
                }
            case .newFile:
                if let i = skills.firstIndex(where: { $0.name == selected }) {
                    skills[i].files.append(SkillFile(path: path, text: "")); file = path; column = .detail; sheet = nil; startEdit(); return
                }
            case .renameFile(let old):
                if let i = skills.firstIndex(where: { $0.name == selected }), let j = skills[i].files.firstIndex(where: { $0.path == old }) { skills[i].files[j].path = path; file = path }
            }
            sheet = nil
        }
    }
    func deleteFile(_ p: String) {
        batch {
            if let i = skills.firstIndex(where: { $0.name == selected }) { skills[i].files.removeAll { $0.path == p && p != skillFile } }
            file = skillFile; alert = nil; column = .detail
        }
    }
    func deleteSkill(_ n: String) {
        batch { skills.removeAll { $0.name == n }; selected = nil; file = nil; alert = nil; column = .content; normalizeLibrary() }
    }

    /// A design state, reached without driving the UI: a comma-separated script of tokens applied in order.
    ///   many | longcontent | longcontent-code | library:<tag> | source | copied | select:<skill> | file:<path>
    ///   | col:sidebar|content|detail | search:<text> | empty | loadfail | loading | sidebar | edit | edit-dirty
    ///   | preview | refused | over-limit | discard | newskill | newskill-error | newfile | newfile-error
    ///   | renameskill | renamefile | delete-skill | delete-file | menu:skill|file | press:<path>
    func apply(script: String) {
        batch {
            for t in script.split(separator: ",").map(String.init) {
                let k = t.split(separator: ":", maxSplits: 1).first.map(String.init) ?? t
                let v = t.contains(":") ? String(t[t.index(after: t.firstIndex(of: ":")!)...]) : ""
                switch k {
                case "many": skills = many
                case "longcontent": skills = many + [longSkill]; selected = longName; file = skillFile; column = .detail
                case "longcontent-code": skills = many + [longSkill]; selected = longName; file = "wide.md"; column = .detail
                case "library": library = .tag(v); column = .content
                case "source": tab = 1
                case "copied": copied = true
                case "select": selected = v; if file == nil { file = skillFile }; column = .detail
                case "file": file = v; column = .detail
                case "col": column = v == "sidebar" ? .sidebar : v == "content" ? .content : .detail
                case "search": query = v
                case "empty": skills = []; selected = nil; file = nil
                case "loadfail": loadFailed = true
                case "loading": loading = true
                case "edit": startEdit()
                case "edit-dirty": startEdit(); editor?.text += "\n- Keep each entry to one line."
                case "preview": editor?.preview = true
                case "over-limit":
                    let line = "- Keep each entry to one line.\n"
                    editor?.text = String(repeating: line, count: Limits.text / line.count + 1)
                case "refused": banner = refusedMessage
                case "discard": discard = true
                case "sidebar": sidebarOverlay = true
                case "newskill": sheet = SheetForm(kind: .newSkill)
                case "newskill-error": sheet = SheetForm(kind: .newSkill, name: "release notes", description: "Draft notes")
                case "newfile": sheet = SheetForm(kind: .newFile)
                case "newfile-error": sheet = SheetForm(kind: .newFile, path: "../outside.sh")
                case "renameskill": sheet = SheetForm(kind: .renameSkill(selected ?? ""), name: selected ?? "")
                case "renamefile": sheet = SheetForm(kind: .renameFile(file ?? ""), path: file ?? "")
                case "delete-skill": alert = .deleteSkill(selected ?? "")
                case "delete-file": alert = .deleteFile(file ?? "")
                case "menu": menu = v == "file" ? .file : .skill
                case "press": pressed = v
                default: break
                }
            }
        }
    }
}

/// The named design states the capture script walks: `-state <name>` picks one. Each is a script for `apply`.
let designStates: [String: String] = [
    "main": "many,select:code-review",
    "source": "many,select:code-review,source",
    "file": "many,select:release-notes,file:template.md",
    "file-source": "many,select:release-notes,file:template.md,source",
    "nofm": "select:triage",
    "library": "many,select:code-review,col:sidebar",
    "list": "many,select:code-review,col:content",
    "sidebar": "many,select:code-review,sidebar",
    "list-tag": "many,library:review,select:code-review,col:content",
    "search-none": "many,search:zzz,col:content",
    "empty": "empty,col:content",
    "loading": "many,loading,col:content",
    "loadfail": "many,loadfail,col:content",
    "menu": "many,select:code-review,menu:skill",
    "menu-file": "many,select:release-notes,file:template.md,menu:file",
    "copied": "many,select:code-review,copied",
    "editor": "many,select:release-notes,edit",
    "editor-dirty": "many,select:release-notes,edit-dirty",
    "editor-preview": "many,select:release-notes,edit,preview",
    "editor-refused": "many,select:release-notes,edit-dirty,refused",
    "editor-overlimit": "many,select:release-notes,file:template.md,edit,over-limit",
    "editor-discard": "many,select:release-notes,edit-dirty,discard",
    "newskill": "many,select:code-review,newskill",
    "newskill-error": "many,select:code-review,newskill-error",
    "newfile-error": "many,select:release-notes,newfile-error",
    "rename": "many,select:release-notes,renameskill",
    "delete-skill": "many,select:release-notes,delete-skill",
    "delete-file": "many,select:release-notes,file:template.md,delete-file",
    "longcontent": "longcontent",
    "longcontent-source": "longcontent,source",
    "longcontent-code": "longcontent-code",
    "longcontent-list": "longcontent,col:content",
    "landscape": "many,select:code-review",
    // A file row pressed under a finger (the touch highlight), not selected: only rows that act highlight.
    "touch-highlight-file": "many,select:release-notes,press:template.md",
    // The main state with UIKit's automatic display mode, for comparison with decision 005 (the split view reads the name).
    "automatic": "many,select:code-review",
]
