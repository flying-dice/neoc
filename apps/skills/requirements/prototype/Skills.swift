// Skills: a single-file SwiftUI prototype of the Skills window (designs/002-skills-window.md).
//
// Build and run (macOS 14 or later):
//   swiftc -parse-as-library -swift-version 5 -O Skills.swift -o /tmp/Skills && /tmp/Skills
// Check the story criteria without a window:
//   /tmp/Skills --selftest
// Render a screen grab at an exact size, with no window (used by the swift-prototypes capture script):
//   /tmp/Skills --render out.png --size 960x640 --appearance dark --keys 'select:release-notes,file:template.md'
//
// `--keys` is a comma-separated script of states, applied in order. Tokens:
//   many (seven sample skills) | select:<skill> | file:<path> | library:<tag> | source | copied
//   | col:sidebar|content|detail (narrow windows) | search:<text> | empty | loadfail
//   | sidebar (intermediate widths) | edit | edit-dirty | preview | refused | over-limit | discard
//   | newskill | newskill-error | newfile | newfile-error | renamefile
//   | delete-skill | delete-file | menu:skill | menu:file
//
// Built from the vault's stories, decisions and index, and the vos ui-styleguide (tokens, type ramp, rule ids in
// comments). Colours are the tokens in packages/ui/src/styles/tokens.css, written out here because SwiftUI cannot read
// CSS. Sizes are the type ramp in points. The vos font (Inter) is replaced by the system font. In --render, text
// fields, text editors and scroll views are static stand-ins (ImageRenderer cannot draw AppKit controls); the live
// window uses real TextField, TextEditor and ScrollView.

import SwiftUI
import AppKit

// MARK: - Engine (no UI, so --selftest can drive it)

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

/// One sentence, the first problem; nil when fine. Blank is not an error (it only gates the button, FORM-16).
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
func glyph(_ path: String) -> String {
    if path == skillFile { return "doc.text.fill" }
    if path.hasSuffix(".sh") { return "terminal" }
    if path.hasSuffix(".md") { return "doc.richtext" }
    return "doc.plaintext"
}
func isMarkdown(_ path: String) -> Bool { path.lowercased().hasSuffix(".md") }

enum Block: Equatable { case heading(Int, String), paragraph(String), bullets([String]), code(String), table(String) }
/// What a block does when its content is wider than the page (NFR, decision 009): prose wraps anywhere; code and tables
/// scroll sideways inside their own box. Nothing ever widens the page.
enum Overflow: Equatable { case wrap, scrollInside }
extension Block { var overflow: Overflow { switch self { case .code, .table: .scrollInside; default: .wrap } } }
/// Where chips land in a wrapping row: a chip wider than the row is cut to the row (the chip truncates its text), so a
/// row never exceeds `container`. Pure so the self-test can assert it; FlowLayout places the real chips with it.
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
}

enum Col { case sidebar, content, detail }
enum Library: Equatable {
    case all, tag(String)
    var title: String { switch self { case .all: "All Skills"; case .tag(let t): t } }
}
nonisolated(unsafe) var pasteboardEnabled = true
enum Alert: Equatable { case deleteSkill(String), deleteFile(String) }
enum Menu: Equatable { case skill, file }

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
/// path, a very long unbroken line, a long URL, a wide code block and a wide table. Shown by `--keys longcontent`.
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
@MainActor final class Model: ObservableObject {
    @Published var skills: [Skill] = sample
    @Published var query = ""
    @Published var selected: String?
    @Published var file: String?
    @Published var column: Col = .sidebar
    @Published var editor: EditorDraft?
    @Published var sheet: SheetForm?
    @Published var alert: Alert?
    @Published var menu: Menu?
    @Published var discard = false
    @Published var sidebarOverlay = false
    @Published var library: Library = .all
    @Published var tab = 0          // 0 Preview, 1 Source
    @Published var copied = false
    @Published var loadFailed = false
    @Published var banner: String?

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
        library = l; column = .content; sidebarOverlay = false; normalizeLibrary()
        if let n = selected, let sk = skills.first(where: { $0.name == n }), !inLibrary(sk) { selected = nil; file = nil }   // NAV-02: no open item outside the list
    }
    func copy(_ text: String) {
        if pasteboardEnabled { NSPasteboard.general.clearContents(); NSPasteboard.general.setString(text, forType: .string) }
        copied = true
    }
    var skill: Skill? { skills.first { $0.name == selected } }
    var openFile: SkillFile? { skill.flatMap { s in file.flatMap { s.file($0) } } }

    func menuItems(_ k: Menu) -> [MenuItem] {
        switch k {
        case .skill: [MenuItem(title: "Copy", symbol: "doc.on.doc") { self.copy(self.openFile?.text ?? "") },
                      MenuItem(title: "Add File…", symbol: "plus") { self.sheet = SheetForm(kind: .newFile) },
                      MenuItem(title: "Rename Skill…", symbol: "pencil") { self.sheet = SheetForm(kind: .renameSkill(self.selected ?? ""), name: self.selected ?? "") },
                      MenuItem(title: "Delete Skill", symbol: "trash", danger: true) { self.alert = .deleteSkill(self.selected ?? "") }]
        case .file: [MenuItem(title: "Copy", symbol: "doc.on.doc") { self.copy(self.openFile?.text ?? "") },
                     MenuItem(title: "Rename File…", symbol: "pencil") { self.sheet = SheetForm(kind: .renameFile(self.file ?? ""), path: self.file ?? "") },
                     MenuItem(title: "Delete File", symbol: "trash", danger: true) { self.alert = .deleteFile(self.file ?? "") }]
        }
    }
    func choose(_ name: String) { selected = name; file = skillFile; column = .detail; tab = 0; sidebarOverlay = false }
    func open(_ path: String) { file = path; column = .detail; tab = 0 }

    func apply(script: String) {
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
            case "edit": startEdit()
            case "edit-dirty": startEdit(); editor?.text += "\n- Keep each entry to one line."
            case "preview": editor?.preview = true
            case "over-limit": editor?.text = String(repeating: "x", count: Limits.text + 1)
            case "refused": banner = "The host didn’t answer, so nothing was saved. Your changes are still here."
            case "discard": discard = true
            case "sidebar": sidebarOverlay = true
            case "newskill": sheet = SheetForm(kind: .newSkill)
            case "newskill-error": sheet = SheetForm(kind: .newSkill, name: "release notes", description: "Draft notes")
            case "newfile": sheet = SheetForm(kind: .newFile)
            case "newfile-error": sheet = SheetForm(kind: .newFile, path: "../outside.sh")
            case "renamefile": sheet = SheetForm(kind: .renameFile(file ?? ""), path: file ?? "")
            case "delete-skill": alert = .deleteSkill(selected ?? "")
            case "delete-file": alert = .deleteFile(file ?? "")
            case "menu": menu = v == "file" ? .file : .skill
            default: break
            }
        }
    }

    func startEdit() {
        guard let s = skill, let f = openFile else { return }
        editor = EditorDraft(skill: s.name, path: f.path, original: f.text, text: f.text)
    }

    /// Saving a file writes it to the skill at once (decision 005). A skill removed elsewhere is reported, not recreated.
    func saveEditor() {
        guard let e = editor, e.canSave else { return }
        guard let i = skills.firstIndex(where: { $0.name == e.skill }) else { banner = "There is no such skill."; return }
        guard let j = skills[i].files.firstIndex(where: { $0.path == e.path }) else {
            banner = "This file was renamed or removed elsewhere, so it can’t be saved. Copy your text, then discard."; return
        }
        skills[i].files[j].text = e.text; editor = nil; banner = nil; normalizeLibrary()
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
    func deleteFile(_ p: String) {
        if let i = skills.firstIndex(where: { $0.name == selected }) { skills[i].files.removeAll { $0.path == p && p != skillFile } }
        file = skillFile; alert = nil; column = .detail
    }
    func deleteSkill(_ n: String) {
        skills.removeAll { $0.name == n }; selected = nil; file = nil; alert = nil; column = .content; normalizeLibrary()
    }
}

// MARK: - Tokens (packages/ui/src/styles/tokens.css) and the type ramp

func dyn(_ light: NSColor, _ dark: NSColor) -> NSColor { NSColor(name: nil) { $0.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua ? dark : light } }
func rgb(_ hex: UInt32, _ a: Double = 1) -> NSColor {
    NSColor(srgbRed: Double((hex >> 16) & 255) / 255, green: Double((hex >> 8) & 255) / 255, blue: Double(hex & 255) / 255, alpha: a)
}
enum Tok {
    static let tint = dyn(rgb(0x0066cc), rgb(0x409cff))
    static let tintFill = dyn(rgb(0x0066cc), NSColor(srgbRed: 64 * 0.7 / 255, green: 156 * 0.7 / 255, blue: 255 * 0.7 / 255, alpha: 1))
    static let red = dyn(rgb(0xd70015), rgb(0xff6961))
    static let label = dyn(.black, .white)
    static let label2 = dyn(NSColor(srgbRed: 60 / 255, green: 60 / 255, blue: 67 / 255, alpha: 0.75), NSColor(srgbRed: 235 / 255, green: 235 / 255, blue: 245 / 255, alpha: 0.6))
    static let label3 = dyn(NSColor(srgbRed: 60 / 255, green: 60 / 255, blue: 67 / 255, alpha: 0.3), NSColor(srgbRed: 235 / 255, green: 235 / 255, blue: 245 / 255, alpha: 0.3))
    static let separator = dyn(NSColor(srgbRed: 60 / 255, green: 60 / 255, blue: 67 / 255, alpha: 0.29), NSColor(srgbRed: 84 / 255, green: 84 / 255, blue: 88 / 255, alpha: 0.6))
    static let fill = dyn(NSColor(srgbRed: 120 / 255, green: 120 / 255, blue: 128 / 255, alpha: 0.2), NSColor(srgbRed: 120 / 255, green: 120 / 255, blue: 128 / 255, alpha: 0.36))
    static let fill2 = dyn(NSColor(srgbRed: 120 / 255, green: 120 / 255, blue: 128 / 255, alpha: 0.16), NSColor(srgbRed: 120 / 255, green: 120 / 255, blue: 128 / 255, alpha: 0.32))
    static let fill3 = dyn(NSColor(srgbRed: 118 / 255, green: 118 / 255, blue: 128 / 255, alpha: 0.12), NSColor(srgbRed: 118 / 255, green: 118 / 255, blue: 128 / 255, alpha: 0.24))
    static let fill4 = dyn(NSColor(srgbRed: 116 / 255, green: 116 / 255, blue: 128 / 255, alpha: 0.08), NSColor(srgbRed: 118 / 255, green: 118 / 255, blue: 128 / 255, alpha: 0.18))
    static let bgElevated = dyn(rgb(0xffffff), rgb(0x1c1c1e))
    static let bgGroupedElevated = dyn(rgb(0xf2f2f7), rgb(0x1c1c1e))
    static let bgGroupedElevated2 = dyn(rgb(0xffffff), rgb(0x2c2c2e))
    static let thumb = dyn(rgb(0xffffff), rgb(0x636366))
    static let bgTertiary = dyn(rgb(0xffffff), rgb(0x2c2c2e))
    /// secondarySystemBackground: the card fill on the primary (white) ground, where the grouped-row white would vanish.
    static let bgSecondary = dyn(rgb(0xf2f2f7), rgb(0x2c2c2e))
    /// The --ios-* tile colours, indexed by tileIndex.
    static let palette: [NSColor] = [
        dyn(rgb(0x5856d6), rgb(0x5e5ce6)), dyn(rgb(0xaf52de), rgb(0xbf5af2)), dyn(rgb(0xff2d55), rgb(0xff375f)),
        dyn(rgb(0xff9500), rgb(0xff9f0a)), dyn(rgb(0x34c759), rgb(0x30d158)), dyn(rgb(0x30b0c7), rgb(0x40c8e0)), dyn(rgb(0xa2845e), rgb(0xac8e68)),
        dyn(rgb(0x00c7be), rgb(0x63e6e2)), dyn(rgb(0x32ade6), rgb(0x64d2ff))]
    /// Glyph on a tile: white or black, whichever holds the higher contrast (a glyph needs 3:1, COLOR-16).
    static func glyph(on tile: NSColor, _ a: NSAppearance.Name) -> NSColor { contrast(.white, tile, a) >= contrast(.black, tile, a) ? .white : .black }
}
extension Color {
    static let tint = Color(nsColor: Tok.tint), tintFill = Color(nsColor: Tok.tintFill), red = Color(nsColor: Tok.red)
    static let label = Color(nsColor: Tok.label), label2 = Color(nsColor: Tok.label2), label3 = Color(nsColor: Tok.label3)
    static let sep = Color(nsColor: Tok.separator), fill = Color(nsColor: Tok.fill), fill2 = Color(nsColor: Tok.fill2), fill3 = Color(nsColor: Tok.fill3), fill4 = Color(nsColor: Tok.fill4)
    static let elevated = Color(nsColor: Tok.bgElevated), grouped = Color(nsColor: Tok.bgGroupedElevated), groupedRow = Color(nsColor: Tok.bgGroupedElevated2), secondaryBg = Color(nsColor: Tok.bgSecondary)
}
/// True inside the skill pane, which sits on the primary ground (white) instead of the grouped grey: cards there use the secondary fill.
private struct OnPrimaryKey: EnvironmentKey { static let defaultValue = false }
extension EnvironmentValues { var onPrimary: Bool { get { self[OnPrimaryKey.self] } set { self[OnPrimaryKey.self] = newValue } } }
enum T {   // the ramp: size / leading
    static let largeTitle = Font.system(size: 34, weight: .bold)
    static let title3 = Font.system(size: 20, weight: .semibold)
    static let headline = Font.system(size: 17, weight: .semibold)
    static let body = Font.system(size: 17)
    static let bodyBold = Font.system(size: 17, weight: .semibold)
    static let sub = Font.system(size: 15)
    static let foot = Font.system(size: 13)
    static let mono = Font.system(size: 15, design: .monospaced)
    static let monoSmall = Font.system(size: 13, design: .monospaced)
}
let renderMode = CommandLine.arguments.contains("--render")
let railWidth: CGFloat = 700   // one column below this (LAYOUT-10)

// MARK: - Building blocks

/// ImageRenderer draws a ScrollView empty, so --render shows its content top-aligned and clipped; the live window scrolls.
struct Scroller<Content: View>: View {
    @ViewBuilder var content: Content
    var body: some View {
        if renderMode { Color.clear.frame(maxWidth: .infinity, maxHeight: .infinity).overlay(alignment: .top) { content.fixedSize(horizontal: false, vertical: true) }.clipped() }
        else { ScrollView { content } }
    }
}

struct BarItem {
    var title: String? = nil; var symbol: String? = nil; var label: String
    var confirm = false; var enabled = true; var danger = false
    var shortcut: (KeyEquivalent, EventModifiers)? = nil
    var action: () -> Void = {}
}
/// A navigation bar: 50 pt, leading and trailing plain items, an inline Headline title (NAV-07/10/11, TYPE-08).
struct NavBar: View {
    var title: String; var leading: [BarItem] = []; var trailing: [BarItem] = []; var titleMiddleTruncated = false
    @ViewBuilder func item(_ b: BarItem) -> some View {
        let button = Button(action: b.action) {
            Group {
                if let t = b.title { Text(t).font(b.confirm ? T.bodyBold : T.body) }
                else { Image(systemName: b.symbol ?? "circle").font(.system(size: 19, weight: .regular)) }
            }
            .foregroundStyle(b.enabled ? Color.tint : Color.label3).frame(minWidth: 44, minHeight: 44).contentShape(Rectangle())
        }.buttonStyle(.plain).disabled(!b.enabled).accessibilityLabel(b.label).help(b.label)
        return Group { if let sc = b.shortcut { button.keyboardShortcut(sc.0, modifiers: sc.1) } else { button } }
    }
    /// Space the title may use: the wider side's items plus a gap, so it never runs into them (TYPE-28).
    func width(_ items: [BarItem]) -> CGFloat { items.reduce(0) { $0 + ($1.title.map { CGFloat($0.count) * 9.5 + 8 } ?? 44) } }
    /// The back button names where it goes, falling back to "Back" when the title would not fit (NAV-09).
    func resolved(_ items: [BarItem], available: CGFloat) -> [BarItem] {
        let space = available - (32 + width(items) + width(trailing) + 8)
        guard space < CGFloat(min(title.count, 22)) * 9.5 else { return items }
        return items.map { var b = $0; if let t = b.title, t.hasPrefix("‹ "), t != "‹ Back" { b.title = "‹ Back" }; return b }
    }
    var body: some View {
        GeometryReader { g in
            let lead = resolved(leading, available: g.size.width)
            bar(lead).frame(width: g.size.width, height: 50)
        }.frame(height: 50)
    }
    func bar(_ leading: [BarItem]) -> some View {
        ZStack {
            Text(title).font(T.headline).foregroundStyle(Color.label).lineLimit(1).truncationMode(titleMiddleTruncated ? .middle : .tail)
                .padding(.leading, 16 + width(leading) + 4).padding(.trailing, 16 + width(trailing) + 4).opacity(title.isEmpty ? 0 : 1).accessibilityAddTraits(title.isEmpty ? [] : .isHeader)
            HStack(spacing: 0) {
                ForEach(Array(leading.enumerated()), id: \.offset) { item($0.element) }
                Spacer(minLength: 0)
                ForEach(Array(trailing.enumerated()), id: \.offset) { item($0.element) }
            }.padding(.horizontal, 16)
        }
    }
}

/// An inset-grouped section: Footnote caps header, rows on the grouped-row fill, Footnote footer (TYPE-12/14, LIST-10).
struct Section_<Content: View>: View {
    @Environment(\.onPrimary) var onPrimary
    var header: String?; var footer: String?; var footerError = false
    @ViewBuilder var content: Content
    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            if let h = header { Text(h.uppercased()).font(T.foot).foregroundStyle(Color.label2).padding(.horizontal, 16).accessibilityAddTraits(.isHeader) }
            VStack(spacing: 0) { content }.background(onPrimary ? Color.secondaryBg : Color.groupedRow).clipShape(RoundedRectangle(cornerRadius: 10))
            if let f = footer {
                Text(f).font(T.foot).foregroundStyle(footerError ? Color.red : Color.label2).padding(.horizontal, 16)
                    .fixedSize(horizontal: false, vertical: true).accessibilityLabel(footerError ? "Error: \(f)" : f)
            }
        }
    }
}
struct Hairline: View { var inset: CGFloat = 16; var body: some View { Rectangle().fill(Color.sep).frame(height: 0.5).padding(.leading, inset) } }

/// A row: leading glyph, Body title, Subheadline subtitle, a trailing value, a chevron when it navigates (LIST-03/04).
struct Row: View {
    var symbol: String?; var title: String; var subtitle: String? = nil; var value: String? = nil
    var chevron = false; var selected = false; var tintTitle = false; var danger = false; var last = false; var subtitleLines: Int? = 2
    var action: (() -> Void)? = nil
    var body: some View {
        let content = HStack(spacing: 12) {
            if let s = symbol { Image(systemName: s).font(.system(size: 17)).frame(width: 24).foregroundStyle(selected ? Color.white : Color.tint) }
            VStack(alignment: .leading, spacing: 2) {
                Text(title).font(T.body).lineLimit(1).truncationMode(.middle)
                    .foregroundStyle(selected ? Color.white : danger ? Color.red : tintTitle ? Color.tint : Color.label)
                if let s = subtitle { Text(s).font(T.sub).lineLimit(3).foregroundStyle(selected ? Color.white : Color.label2).lineLimit(subtitleLines) }
            }
            Spacer(minLength: 8)
            if let v = value { Text(v).font(T.body).foregroundStyle(selected ? Color.white : Color.label2).lineLimit(1) }
            if chevron { Image(systemName: "chevron.right").font(.system(size: 13, weight: .semibold)).foregroundStyle(selected ? Color.white : Color.label3) }
        }
        .padding(.horizontal, 16).padding(.vertical, 10).frame(minHeight: 44).contentShape(Rectangle())
        .background(selected ? Color.tintFill : Color.clear)
        VStack(spacing: 0) {
            if let a = action { Button(action: a) { content }.buttonStyle(.plain) } else { content }
            if !last { Hairline(inset: symbol == nil ? 16 : 52) }
        }
        .accessibilityElement(children: .combine).accessibilityAddTraits(selected ? [.isButton, .isSelected] : action != nil ? .isButton : [])
    }
}

struct SearchField: View {
    @Binding var text: String
    var body: some View {
        HStack(spacing: 6) {
            Image(systemName: "magnifyingglass").foregroundStyle(Color.label2)
            if renderMode { Text(text.isEmpty ? "Search" : text).font(T.body).foregroundStyle(text.isEmpty ? Color.label2 : Color.label); Spacer() }
            else { TextField("Search", text: $text).textFieldStyle(.plain).font(T.body).accessibilityLabel("Search skills") }
            if !text.isEmpty {
                Button { text = "" } label: { Image(systemName: "xmark.circle.fill").frame(width: 44, height: 44).contentShape(Rectangle()) }
                    .buttonStyle(.plain).foregroundStyle(Color.label2).accessibilityLabel("Clear search")
            }
        }
        .padding(.horizontal, 8).frame(height: 36).background(Color.fill4, in: RoundedRectangle(cornerRadius: 10)).contentShape(Rectangle().inset(by: -4))
    }
}

/// An empty state: glyph, title, message, the action (LIST-16).
struct EmptyState: View {
    var symbol: String; var title: String; var message: String; var action: (String, () -> Void)? = nil
    var body: some View {
        VStack(spacing: 8) {
            Image(systemName: symbol).font(.system(size: 44)).foregroundStyle(Color.label2).accessibilityHidden(true)
            Text(title).font(T.headline).foregroundStyle(Color.label)
            Text(message).font(T.sub).foregroundStyle(Color.label2).multilineTextAlignment(.center).fixedSize(horizontal: false, vertical: true)
            if let a = action { Button(a.0, action: a.1).buttonStyle(FilledStyle()).padding(.top, 8) }
        }.padding(32).frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}
/// The kit's filled button (large, radius 12): white on the tint fill.
struct FilledStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.font(T.bodyBold).foregroundStyle(Color.white).padding(.horizontal, 20).frame(minHeight: 50)
            .background(Color.tintFill.opacity(configuration.isPressed ? 0.8 : 1), in: RoundedRectangle(cornerRadius: 12))
    }
}
struct Banner: View {
    @Environment(\.onPrimary) var onPrimary
    var text: String; var retry: (() -> Void)? = nil
    var body: some View {
        HStack(alignment: .top, spacing: 10) {
            Image(systemName: "exclamationmark.triangle.fill").foregroundStyle(Color.red).accessibilityHidden(true)
            Text(text).font(T.sub).foregroundStyle(Color.label).fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 0)
        }.padding(14).background(onPrimary ? Color.secondaryBg : Color.groupedRow, in: RoundedRectangle(cornerRadius: 14))
        .accessibilityLabel("Error: \(text)")
    }
}

// MARK: - Rendered markdown (the detail's reading view and the editor's Preview)

struct MarkdownView: View {
    var text: String
    func inline(_ s: String) -> Text {
        if let a = try? AttributedString(markdown: s, options: .init(interpretedSyntax: .inlineOnlyPreservingWhitespace)) { return Text(a) }
        return Text(s)
    }
    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            ForEach(Array(blocks(of: text).enumerated()), id: \.offset) { _, b in
                switch b {
                case .heading(let l, let s):
                    inline(s).font(l == 1 ? Font.system(size: 22, weight: .bold) : l == 2 ? T.title3 : T.headline).foregroundStyle(Color.label).padding(.top, l == 1 ? 0 : 6)
                        .accessibilityAddTraits(.isHeader)
                case .paragraph(let s): inline(s).font(T.body).foregroundStyle(Color.label).fixedSize(horizontal: false, vertical: true)
                case .bullets(let items):
                    VStack(alignment: .leading, spacing: 6) {
                        ForEach(Array(items.enumerated()), id: \.offset) { _, i in
                            HStack(alignment: .firstTextBaseline, spacing: 8) { Text("•").font(T.body).foregroundStyle(Color.label2); inline(i).font(T.body).foregroundStyle(Color.label).fixedSize(horizontal: false, vertical: true) }
                        }
                    }
                case .code(let s): ScrollBox(text: s)
                case .table(let s): ScrollBox(text: s)
                }
            }
        }.frame(maxWidth: 640, alignment: .leading)   // a readable measure (TYPE-36)
    }
}
/// A code block or table: it keeps its lines and scrolls sideways inside its own box, so a wide line never widens the page
/// (decision 009). ImageRenderer cannot draw a ScrollView, so the render shows the box clipped at its edge with a scroll
/// indicator whose length is the share of the line that is visible.
struct ScrollBox: View {
    var text: String
    static let font = NSFont.monospacedSystemFont(ofSize: 15, weight: .regular)
    var lines: Int { max(1, text.components(separatedBy: "\n").count) }
    var lineWidth: CGFloat { text.components(separatedBy: "\n").map { ($0 as NSString).size(withAttributes: [.font: Self.font]).width }.max() ?? 0 }
    var body: some View {
        let t = Text(text).font(T.mono).foregroundStyle(Color.label).fixedSize(horizontal: true, vertical: true)
        Group {
            if renderMode {
                GeometryReader { g in
                    VStack(alignment: .leading, spacing: 4) {
                        t.frame(width: g.size.width, alignment: .leading).clipped()
                        if lineWidth > g.size.width { Capsule().fill(Color.label3).frame(width: max(24, g.size.width * g.size.width / lineWidth), height: 3) }
                    }
                }.frame(height: ceil(Self.font.ascender - Self.font.descender + Self.font.leading) * CGFloat(lines) + 7)
            } else {
                ScrollView(.horizontal) { t.padding(.bottom, 4) }
            }
        }
        .padding(12).frame(maxWidth: .infinity, alignment: .leading).background(Color.fill4, in: RoundedRectangle(cornerRadius: 8))
        .accessibilityElement(children: .combine).accessibilityLabel("Scrolls sideways: \(text.components(separatedBy: "\n").first ?? "")")
    }
}
/// Source of a non-Markdown file: monospace, selectable (TYPE-24, TYPE-48).
struct SourceView: View {
    var text: String
    var body: some View {
        Text(text.isEmpty ? "This file is empty." : text).font(T.mono).foregroundStyle(text.isEmpty ? Color.label2 : Color.label).textSelection(.enabled)
            .frame(maxWidth: .infinity, alignment: .leading)
    }
}

// MARK: - Columns

/// A stable coloured tile with a document glyph: a 29 pt icon tile on an --ios-* colour (LIST row anatomy, COLOR-16).
func tileGlyphNS(_ i: Int) -> NSColor { dyn(Tok.glyph(on: Tok.palette[i], .aqua), Tok.glyph(on: Tok.palette[i], .darkAqua)) }
struct IconTile: View {
    var name: String; var symbol = "doc.text.fill"
    var body: some View {
        let i = tileIndex(name)
        RoundedRectangle(cornerRadius: 6).fill(Color(nsColor: Tok.palette[i])).frame(width: 29, height: 29)
            .overlay(Image(systemName: symbol).font(.system(size: 14, weight: .semibold)).foregroundStyle(Color(nsColor: tileGlyphNS(i))))
            .accessibilityHidden(true)
    }
}

/// Chips that wrap onto further lines.
struct FlowLayout: Layout {
    var spacing: CGFloat = 8
    private func widths(_ subviews: Subviews, _ container: CGFloat) -> [CGFloat] {
        subviews.map { min($0.sizeThatFits(ProposedViewSize(width: container, height: nil)).width, container) }
    }
    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let w = proposal.width ?? .infinity
        let p = flowPlacement(widths: widths(subviews, w), container: w, spacing: spacing)
        let h = subviews.map { $0.sizeThatFits(ProposedViewSize(width: w, height: nil)).height }.max() ?? 0
        return CGSize(width: p.width, height: p.rows == 0 ? 0 : CGFloat(p.rows) * h + CGFloat(p.rows - 1) * spacing)
    }
    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let p = flowPlacement(widths: widths(subviews, bounds.width), container: bounds.width, spacing: spacing)
        let h = subviews.map { $0.sizeThatFits(ProposedViewSize(width: bounds.width, height: nil)).height }.max() ?? 0
        for (v, c) in zip(subviews, p.cells) {
            v.place(at: CGPoint(x: bounds.minX + c.x, y: bounds.minY + CGFloat(c.row) * (h + spacing)), proposal: ProposedViewSize(width: c.w, height: h))
        }
    }
}
struct Chip: View {
    var text: String
    var body: some View { Text(text).font(T.foot).foregroundStyle(Color.label).lineLimit(1).truncationMode(.tail).padding(.horizontal, 10).padding(.vertical, 4).background(Color.fill3, in: Capsule()) }
}

/// Source with line numbers; every line is its own row so a wrapped line keeps its number aligned. The gutter is sized to
/// the last line's digits, and is hidden from VoiceOver. Selecting runs across lines and numbers (not yet separated).
struct SourceLines: View {
    @Environment(\.onPrimary) var onPrimary
    var text: String
    var body: some View {
        let lines = text.components(separatedBy: "\n"); let gutter = CGFloat(String(lines.count).count) * 9.5 + 4
        VStack(alignment: .leading, spacing: 2) {
            ForEach(Array(lines.enumerated()), id: \.offset) { i, l in
                HStack(alignment: .top, spacing: 12) {
                    Text("\(i + 1)").font(T.mono).monospacedDigit().foregroundStyle(Color.label2).frame(width: gutter, alignment: .trailing).accessibilityHidden(true)
                    Text(l.isEmpty ? " " : l).font(T.mono).foregroundStyle(Color.label).frame(maxWidth: .infinity, alignment: .leading)
                }
            }
        }.textSelection(.enabled).padding(onPrimary ? EdgeInsets(top: 4, leading: 0, bottom: 4, trailing: 0) : EdgeInsets(top: 12, leading: 12, bottom: 12, trailing: 12))
            .background(onPrimary ? Color.clear : Color.groupedRow, in: RoundedRectangle(cornerRadius: 10)).frame(maxWidth: .infinity, alignment: .leading)
    }
}

struct PropertyRow: View {
    var key: String; var value: String; var mono = false; var chips: [String] = []; var last = false
    var body: some View {
        VStack(spacing: 0) {
            HStack(alignment: .firstTextBaseline, spacing: 12) {
                Text(key.replacingOccurrences(of: "-", with: " ").capitalized).font(T.body).foregroundStyle(Color.label2).frame(width: 112, alignment: .leading)
                if chips.isEmpty { Text(value).font(T.body).foregroundStyle(Color.label).fixedSize(horizontal: false, vertical: true).frame(maxWidth: .infinity, alignment: .leading) }
                else { FlowLayout { ForEach(chips, id: \.self) { Chip(text: $0) } }.frame(maxWidth: .infinity, alignment: .leading) }
            }.padding(.horizontal, 16).padding(.vertical, 10).frame(minHeight: 44)
            if !last { Hairline() }
        }.accessibilityElement(children: .combine)
    }
}

struct Toast: View {
    var text: String
    var body: some View {
        Label(text, systemImage: "checkmark.circle.fill").font(T.sub).foregroundStyle(Color.label).padding(.horizontal, 16).frame(height: 44)
            .background(Color.elevated, in: RoundedRectangle(cornerRadius: 14)).overlay(RoundedRectangle(cornerRadius: 14).stroke(Color.sep, lineWidth: 0.5)).compositingGroup()
            .shadow(color: .black.opacity(0.2), radius: 12, y: 4)
    }
}

/// The sidebar: the Library and the tags found in front matter, each with a count (NAV-05, TYPE-13).
struct SidebarColumn: View {
    @ObservedObject var m: Model
    var collapsed: Bool
    func row(_ symbol: String, _ title: String, _ l: Library) -> some View {
        let on = !collapsed && m.library == l
        return Button { m.chooseLibrary(l) } label: {
            HStack(spacing: 10) {
                Image(systemName: symbol).font(.system(size: 17)).frame(width: 24).foregroundStyle(on ? Color.white : Color.tint)
                Text(title).font(T.body).foregroundStyle(on ? Color.white : Color.label).lineLimit(1).truncationMode(.tail)
                Spacer(minLength: 4)
                Text("\(m.count(l))").font(T.body).monospacedDigit().foregroundStyle(on ? Color.white : Color.label2)
                if collapsed { Image(systemName: "chevron.right").font(.system(size: 13, weight: .semibold)).foregroundStyle(Color.label3) }
            }
            .padding(.horizontal, 12).frame(minHeight: 44).contentShape(Rectangle())
            .background(on ? Color.tintFill : Color.clear, in: RoundedRectangle(cornerRadius: 10))
        }.buttonStyle(.plain).accessibilityElement(children: .ignore).accessibilityLabel("\(title), \(m.count(l)) skill\(m.count(l) == 1 ? "" : "s")")
        .accessibilityAddTraits(on ? [.isButton, .isSelected] : .isButton)
    }
    func header(_ t: String) -> some View { Text(t).font(T.headline).foregroundStyle(Color.label).padding(.horizontal, 24).padding(.top, 22).padding(.bottom, 4).accessibilityAddTraits(.isHeader) }
    var body: some View {
        VStack(spacing: 0) {
            NavBar(title: "")
            Text("Skills").font(T.largeTitle).foregroundStyle(Color.label).frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, 24).padding(.bottom, 4).accessibilityAddTraits(.isHeader)
            if m.loadFailed {
                EmptyState(symbol: "exclamationmark.triangle", title: "Skills Didn’t Load", message: "The host didn’t answer. Check that it is running, then try again.", action: ("Try Again", { m.loadFailed = false }))
            } else {
                Scroller {
                    VStack(alignment: .leading, spacing: 0) {
                        header("Library")
                        VStack(spacing: 2) { row("square.stack.3d.up.fill", "All Skills", .all) }.padding(.horizontal, 12)
                        if !m.allTags.isEmpty {
                            header("Tags")
                            VStack(spacing: 2) { ForEach(m.allTags, id: \.name) { row("tag.fill", $0.name, .tag($0.name)) } }.padding(.horizontal, 12)
                        }
                    }.padding(.bottom, 12)
                }
            }
        }.background(Color.grouped)
    }
}

/// The skills list: rich rows (tile, name, version, tags and files, description), the open skill highlighted.
struct ContentColumn: View {
    @ObservedObject var m: Model
    var collapsed: Bool
    var sidebarButton = false
    func skillRow(_ s: Skill, last: Bool) -> some View {
        let on = !collapsed && m.selected == s.name
        let ver = version(of: s.text), tg = tags(of: s.text), desc = description(of: s.text)
        let n = s.others.count; let meta = (tg + [n == 0 ? "No files" : "\(n) file\(n == 1 ? "" : "s")"]).joined(separator: " · ")
        return VStack(spacing: 0) {
            Button { m.choose(s.name) } label: {
                HStack(alignment: .top, spacing: 12) {
                    IconTile(name: s.name).padding(.top, 2)
                    VStack(alignment: .leading, spacing: 2) {
                        HStack(alignment: .firstTextBaseline) {
                            Text(s.name).font(T.body).foregroundStyle(on ? Color.white : Color.label).lineLimit(1).truncationMode(.tail)
                            Spacer(minLength: 4)
                            if !ver.isEmpty { Text("v\(ver)").font(T.foot).monospacedDigit().foregroundStyle(on ? Color.white : Color.label2) }
                        }
                        Text(meta).font(T.foot).foregroundStyle(on ? Color.white : Color.label2).lineLimit(1)
                        if !desc.isEmpty { Text(desc).font(T.sub).foregroundStyle(on ? Color.white : Color.label2).lineLimit(2).fixedSize(horizontal: false, vertical: true) }
                    }
                    if collapsed { Image(systemName: "chevron.right").font(.system(size: 13, weight: .semibold)).foregroundStyle(Color.label3).padding(.top, 4) }
                }
                .padding(.horizontal, 16).padding(.vertical, 10).frame(minHeight: 44, alignment: .top).contentShape(Rectangle())
                .background(on ? Color.tintFill : Color.clear)
            }.buttonStyle(.plain)
            if !last { Hairline(inset: 57) }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("\(s.name), \(ver.isEmpty ? "" : "version \(ver), ")\(meta)\(desc.isEmpty ? "" : ", \(desc)")")
        .accessibilityAddTraits(on ? [.isButton, .isSelected] : .isButton)
    }
    var body: some View {
        VStack(spacing: 0) {
            NavBar(title: m.library.title,
                   leading: collapsed ? [BarItem(title: "‹ Skills", label: "Skills", action: { m.column = .sidebar })] : sidebarButton ? [BarItem(symbol: "sidebar.leading", label: "Show Library", action: { m.sidebarOverlay = true })] : [],
                   trailing: m.loadFailed ? [] : [BarItem(symbol: "plus", label: "Add Skill", shortcut: ("n", .command), action: { m.sidebarOverlay = false; m.sheet = SheetForm(kind: .newSkill) })])
            if m.loadFailed {
                EmptyState(symbol: "exclamationmark.triangle", title: "Skills Didn’t Load", message: "The host didn’t answer. Check that it is running, then try again.", action: ("Try Again", { m.loadFailed = false }))
            } else if m.skills.isEmpty {
                EmptyState(symbol: "bolt", title: "No Skills", message: "Skills you add appear here, each a SKILL.md and the files beside it.", action: ("Add Skill…", { m.sheet = SheetForm(kind: .newSkill) }))
            } else {
                SearchField(text: $m.query).padding(.horizontal, 16).padding(.bottom, 8)
                if m.visible.isEmpty {
                    EmptyState(symbol: "magnifyingglass", title: "No Results", message: "No skill matches “\(m.query)”.")
                } else {
                    Scroller {
                        VStack(alignment: .leading, spacing: 8) {
                            Text("\(m.visible.count) skill\(m.visible.count == 1 ? "" : "s")").font(T.foot).foregroundStyle(Color.label2).padding(.horizontal, 16)
                            VStack(spacing: 0) { ForEach(Array(m.visible.enumerated()), id: \.element.name) { i, s in skillRow(s, last: i == m.visible.count - 1) } }
                                .background(Color.groupedRow).clipShape(RoundedRectangle(cornerRadius: 10))
                        }.padding(.horizontal, 16).padding(.bottom, 24)
                    }
                }
            }
        }.background(Color.grouped)
    }
}

/// The skill, or one of its files: Preview and Source, Properties with tag chips, the rendered text, the files.
struct DetailColumn: View {
    @ObservedObject var m: Model
    var collapsed: Bool
    var body: some View {
        VStack(spacing: 0) {
            if let s = m.skill, let f = m.openFile { content(s, f) }
            else {
                NavBar(title: "", leading: collapsed ? [BarItem(title: "‹ \(m.library.title)", label: "Back", action: { m.column = .content })] : [])
                if m.skills.isEmpty { Color.clear.frame(maxHeight: .infinity) }
                else { EmptyState(symbol: "bolt", title: "No Skill Selected", message: "Choose a skill to read it.") }
            }
        }
        .environment(\.onPrimary, true)
        .background(Color.elevated)
        .overlay(alignment: .bottom) {
            if m.copied {
                Toast(text: "Copied").padding(.bottom, 24)
                    .onAppear {
                        if !renderMode { AccessibilityNotification.Announcement("Copied").post(); DispatchQueue.main.asyncAfter(deadline: .now() + 1.6) { m.copied = false } }
                    }
            }
        }
        .overlay(alignment: .topTrailing) {
            if let k = m.menu { PullDown(items: m.menuItems(k), dismiss: { m.menu = nil }).padding(.top, 50).padding(.trailing, 12) }
        }
    }
    func filesSection(_ s: Skill) -> some View {
        Section_(header: "Files", footer: "Agents given this skill earlier keep their copy.") {
            ForEach(s.others, id: \.path) { o in Row(symbol: glyph(o.path), title: o.path, subtitle: subtitle(o), chevron: true, last: false, action: { m.open(o.path) }) }
            Row(symbol: "plus.circle.fill", title: "Add File…", tintTitle: true, last: true, action: { m.sheet = SheetForm(kind: .newFile) })
        }
    }
    func content(_ s: Skill, _ f: SkillFile) -> some View {
        let isSkill = f.path == skillFile
        let back: [BarItem] = isSkill ? (collapsed ? [BarItem(title: "‹ \(m.library.title)", label: "Back", action: { m.column = .content })] : [])
                                      : [BarItem(title: "‹ \(s.name)", label: "Back to \(s.name)", action: { m.open(skillFile) })]
        let fm = frontMatter(of: f.text)
        return VStack(spacing: 0) {
            NavBar(title: isSkill ? s.name : f.path, leading: back,
                   trailing: (collapsed ? [] : [BarItem(symbol: "doc.on.doc", label: "Copy", action: { m.copy(f.text) })]) + [
                              BarItem(title: "Edit", label: "Edit", shortcut: ("e", .command), action: { m.startEdit() }),
                              BarItem(symbol: "ellipsis.circle", label: isSkill ? "More for skill" : "More for file", action: { m.menu = isSkill ? .skill : .file })],
                   titleMiddleTruncated: !isSkill)
            Scroller {
                VStack(alignment: .leading, spacing: 24) {
                    if isSkill || isMarkdown(f.path) {
                        Segmented(options: ["Preview", "Source"], selection: Binding(get: { m.tab }, set: { m.tab = $0 }), label: "Preview or source")
                    }
                    // The cards come first in both tabs, so the long-form body (rendered or source) is always the last thing and
                    // sits on the primary ground below them (decision 010).
                    if isSkill && m.tab == 1 { filesSection(s) }
                    if m.tab == 1 || (!isSkill && !isMarkdown(f.path)) {
                        SourceLines(text: f.text.isEmpty ? " " : f.text)
                    } else if isSkill {
                        Section_(header: "Properties", footer: fm.props.isEmpty ? "SKILL.md has no front matter. Add a description there to show it in the list." : nil) {
                            ForEach(Array(fm.props.enumerated()), id: \.offset) { i, p in
                                if p.0 == "tags" { PropertyRow(key: p.0, value: p.1, chips: tags(of: f.text), last: i == fm.props.count - 1) }
                                else { PropertyRow(key: p.0, value: p.0 == "version" ? "v\(p.1)" : p.1, last: i == fm.props.count - 1) }
                            }
                        }
                        filesSection(s)
                        MarkdownView(text: fm.body)
                    } else {
                        MarkdownView(text: f.text)
                    }
                }.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 24).frame(maxWidth: .infinity, alignment: .leading)
            }
        }
    }
}

// MARK: - The dedicated editor (a full-window cover, MODAL-23)

/// A segmented control (height 32, well on fill-secondary, selected segment raised), drawn here so it renders.
struct Segmented: View {
    var options: [String]; @Binding var selection: Int; var label = "View"
    var body: some View {
        HStack(spacing: 2) {
            ForEach(Array(options.enumerated()), id: \.offset) { i, o in
                Button { selection = i } label: {
                    Text(o).font(.system(size: 13, weight: i == selection ? .semibold : .medium)).foregroundStyle(Color.label).frame(maxWidth: .infinity, minHeight: 28)
                        .background(i == selection ? Color(nsColor: Tok.thumb) : Color.clear, in: RoundedRectangle(cornerRadius: 6))
                        .shadow(color: .black.opacity(i == selection ? 0.12 : 0), radius: 2, y: 1)
                        .padding(.vertical, 8).contentShape(Rectangle()).padding(.vertical, -8)
                }.buttonStyle(.plain).accessibilityAddTraits(i == selection ? [.isButton, .isSelected] : .isButton)
            }
        }.padding(2).background(Color.fill2, in: RoundedRectangle(cornerRadius: 8)).accessibilityElement(children: .contain).accessibilityLabel(label)
    }
}

struct EditorView: View {
    @ObservedObject var m: Model
    @State var draft: EditorDraft
    init(m: Model, draft: EditorDraft) { self.m = m; _draft = State(initialValue: draft) }
    var md: Bool { isMarkdown(draft.path) }
    var lines: Int { draft.text.isEmpty ? 1 : draft.text.split(separator: "\n", omittingEmptySubsequences: false).count }
    func sync() { m.editor = draft }
    var body: some View {
        VStack(spacing: 0) {
            NavBar(title: draft.path,
                   leading: [BarItem(title: "Cancel", label: "Cancel", shortcut: (.escape, []), action: { m.editor = draft; m.cancelEditor() })],
                   trailing: [BarItem(title: "Save", label: "Save", confirm: true, enabled: draft.canSave, shortcut: ("s", .command), action: { m.editor = draft; m.saveEditor() })],
                   titleMiddleTruncated: true)
            if md {
                Segmented(options: ["Write", "Preview"], selection: Binding(get: { draft.preview ? 1 : 0 }, set: { draft.preview = $0 == 1 }), label: "Write or preview")
                    .padding(.horizontal, 16).padding(.bottom, 8)
            }
            if let b = m.banner { Banner(text: b).padding(.horizontal, 16).padding(.bottom, 8) }
            Divider()
            if draft.preview && md {
                Scroller { MarkdownView(text: draft.path == skillFile ? frontMatter(of: draft.text).body : draft.text).padding(20).frame(maxWidth: .infinity, alignment: .leading) }
            } else {
                HStack(alignment: .top, spacing: 0) {
                    if renderMode {
                        Text(draft.text.isEmpty ? " " : draft.text).font(T.mono).foregroundStyle(Color.label).frame(maxWidth: .infinity, alignment: .topLeading).padding(16)
                    } else {
                        TextEditor(text: Binding(get: { draft.text }, set: { draft.text = $0; if m.banner != nil { m.banner = nil } }))
                            .font(T.mono).scrollContentBackground(.hidden).padding(.horizontal, 11).padding(.vertical, 4).accessibilityLabel("Text of \(draft.path)")
                    }
                }.frame(maxHeight: .infinity, alignment: .top).clipped()
            }
            Divider()
            HStack {
                Text(draft.overLimit ? "\(draft.text.count.formatted()) of \(Limits.text.formatted()) characters. Shorten this file to save it." : (draft.path == skillFile && draft.dirty && !draft.canSave) ? "SKILL.md can’t be blank." : "\(lines) line\(lines == 1 ? "" : "s") · \(draft.text.count.formatted()) of \(Limits.text.formatted()) characters")
                    .font(T.foot).foregroundStyle(draft.overLimit ? Color.red : Color.label2).monospacedDigit()
                Spacer()
            }.padding(.horizontal, 16).frame(height: 36)
        }
        .environment(\.onPrimary, true)
        .background(Color.elevated)
        .onChange(of: draft) { _, d in m.editor = d }
        .disabled(m.discard)
    }
}

// MARK: - Overlays: menu, sheets, alert, action sheet

struct MenuItem { var title: String; var symbol: String; var danger = false; var action: () -> Void }
struct PullDown: View {
    var items: [MenuItem]; var dismiss: () -> Void
    var body: some View {
        VStack(spacing: 0) {
            ForEach(Array(items.enumerated()), id: \.offset) { i, it in
                Button { dismiss(); it.action() } label: {
                    HStack { Text(it.title).font(T.body); Spacer(); Image(systemName: it.symbol).font(.system(size: 17)) }
                        .foregroundStyle(it.danger ? Color.red : Color.label).padding(.horizontal, 16).frame(minHeight: 44).contentShape(Rectangle())
                }.buttonStyle(.plain)
                if i < items.count - 1 { Rectangle().fill(Color.sep).frame(height: 0.5) }
            }
        }
        .frame(width: 250).background(Color.elevated, in: RoundedRectangle(cornerRadius: 14)).compositingGroup()
        .shadow(color: .black.opacity(0.2), radius: 20, y: 10)
        .overlay(RoundedRectangle(cornerRadius: 14).stroke(Color.sep, lineWidth: 0.5))
    }
}

struct SheetView: View {
    @ObservedObject var m: Model
    @State var form: SheetForm
    init(m: Model, form: SheetForm) { self.m = m; _form = State(initialValue: form) }
    func field(_ label: String, _ text: Binding<String>, _ placeholder: String, _ a11y: String, invalid: Bool = false) -> some View {
        HStack(spacing: 12) {
            Text(label).font(T.body).foregroundStyle(Color.label).frame(width: 96, alignment: .leading)
            if renderMode { Text(text.wrappedValue.isEmpty ? placeholder : text.wrappedValue).font(T.body).foregroundStyle(text.wrappedValue.isEmpty ? Color.label2 : invalid ? Color.red : Color.label).frame(maxWidth: .infinity, alignment: .leading) }
            else { TextField(placeholder, text: text).textFieldStyle(.plain).font(T.body).accessibilityLabel(a11y) }
        }.padding(.horizontal, 16).frame(minHeight: 44)
    }
    var body: some View {
        let err = m.sheetError(form)
        VStack(spacing: 0) {
            NavBar(title: form.title, leading: [BarItem(title: "Cancel", label: "Cancel", shortcut: (.escape, []), action: { m.sheet = nil })],
                   trailing: [BarItem(title: form.confirm, label: form.confirm, confirm: true, enabled: m.sheetCanSave(form), shortcut: (.return, []), action: { m.sheet = form; m.commitSheet() })])
            VStack(alignment: .leading, spacing: 24) {
                if form.isSkill {
                    Section_(footer: err ?? (form.kind == .newSkill ? "A skill is a folder with a SKILL.md. You can add files to it next." : nil), footerError: err != nil) {
                        field("Name", $form.name, "release-notes", "Skill name", invalid: err != nil)
                        if form.kind == .newSkill { Hairline(); field("Description", $form.description, "Optional", "Skill description", invalid: err != nil && form.description.count > Limits.description) }
                    }
                } else {
                    Section_(footer: err ?? "Use a path inside the skill, like scripts/check.sh.", footerError: err != nil) { field("Path", $form.path, "scripts/check.sh", "File path", invalid: err != nil) }
                }
            }.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 20).frame(maxWidth: .infinity, alignment: .leading)
        }
        .background(Color.grouped, in: RoundedRectangle(cornerRadius: 14)).shadow(color: .black.opacity(0.2), radius: 20, y: 10)
        .onChange(of: form) { _, f in m.sheet = f }
    }
}

/// An alert: Cancel leads, the destructive answer trails and is red; two buttons side by side (MODAL-10/11/12).
struct AlertView: View {
    var title: String; var message: String; var confirm: String; var cancel: () -> Void; var perform: () -> Void
    var body: some View {
        VStack(spacing: 0) {
            Text(title).font(T.headline).foregroundStyle(Color.label).multilineTextAlignment(.center).padding(.top, 20).padding(.horizontal, 20)
            Text(message).font(T.foot).foregroundStyle(Color.label2).multilineTextAlignment(.center).padding(.top, 4).padding(.bottom, 18).padding(.horizontal, 20)
            Rectangle().fill(Color.sep).frame(height: 0.5)
            HStack(spacing: 0) {
                Button(action: cancel) { Text("Cancel").font(T.body).foregroundStyle(Color.tint).frame(maxWidth: .infinity, minHeight: 44) }.buttonStyle(.plain).keyboardShortcut(.cancelAction)
                Rectangle().fill(Color.sep).frame(width: 0.5, height: 44)
                Button(action: perform) { Text(confirm).font(T.body).foregroundStyle(Color.red).frame(maxWidth: .infinity, minHeight: 44) }.buttonStyle(.plain)
            }
        }
        .frame(width: 270).background(Color.elevated, in: RoundedRectangle(cornerRadius: 14)).shadow(color: .black.opacity(0.2), radius: 20, y: 10)
        .accessibilityElement(children: .contain).accessibilityAddTraits(.isModal)
    }
}
/// An action sheet for a choice about the person's own action: destructive first, Cancel apart (MODAL-14/15).
/// At regular width it is a popover anchored to the control that started it, without a Cancel button: clicking
/// outside, or Escape, keeps editing (MODAL-15, MODAL-19).
struct ActionSheet: View {
    var title: String; var destructive: String; var cancel: String; var popover: Bool
    var onDestructive: () -> Void; var onCancel: () -> Void
    var body: some View {
        let card = VStack(spacing: 0) {
            Text(title).font(T.foot).foregroundStyle(Color.label2).padding(.vertical, 14).padding(.horizontal, 16).multilineTextAlignment(.center)
            Rectangle().fill(Color.sep).frame(height: 0.5)
            Button(action: onDestructive) { Text(destructive).font(T.body).foregroundStyle(Color.red).frame(maxWidth: .infinity, minHeight: popover ? 44 : 56) }.buttonStyle(.plain)
        }.background(Color.elevated, in: RoundedRectangle(cornerRadius: 14))
        if popover {
            card.frame(width: 280).overlay(RoundedRectangle(cornerRadius: 14).stroke(Color.sep, lineWidth: 0.5))
                .background { Button("", action: onCancel).keyboardShortcut(.cancelAction).opacity(0).frame(width: 0, height: 0) }
        } else {
            VStack(spacing: 8) {
                card
                Button(action: onCancel) { Text(cancel).font(T.bodyBold).foregroundStyle(Color.tint).frame(maxWidth: .infinity, minHeight: 56) }
                    .buttonStyle(.plain).keyboardShortcut(.cancelAction).background(Color.elevated, in: RoundedRectangle(cornerRadius: 14))
            }.frame(maxWidth: 360).padding(8)
        }
    }
}

// MARK: - Root

struct SkillsView: View {
    @StateObject var m: Model
    init(script: String) { let model = Model(); model.apply(script: script); _m = StateObject(wrappedValue: model) }

    var body: some View {
        GeometryReader { geo in
            let w = geo.size.width
            let collapsed = w < railWidth
            let sw = min(280, max(200, w * 0.286)), cw = min(340, max(280, w * 0.34))
            ZStack {
                Color.grouped
                Group { if collapsed {
                    switch m.column {
                    case .sidebar: SidebarColumn(m: m, collapsed: true)
                    case .content: ContentColumn(m: m, collapsed: true)
                    case .detail: DetailColumn(m: m, collapsed: true)
                    }
                } else if w < 900 {
                    // Intermediate: the sidebar is hidden, a button shows it over the content (HIG: split views at intermediate widths)
                    HStack(spacing: 0) {
                        ContentColumn(m: m, collapsed: false, sidebarButton: true).frame(width: min(340, max(280, w * 0.34)))
                        Rectangle().fill(Color.sep).frame(width: 0.5)
                        DetailColumn(m: m, collapsed: false).frame(maxWidth: .infinity)
                    }
                    if m.sidebarOverlay {
                        Color.black.opacity(0.4).ignoresSafeArea().onTapGesture { m.sidebarOverlay = false }
                        SidebarColumn(m: m, collapsed: false).frame(width: 280).compositingGroup().shadow(color: .black.opacity(0.3), radius: 20)
                            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
                    }
                } else {
                    HStack(spacing: 0) {
                        SidebarColumn(m: m, collapsed: false).frame(width: sw)
                        Rectangle().fill(Color.sep).frame(width: 0.5)
                        ContentColumn(m: m, collapsed: false).frame(width: cw)
                        Rectangle().fill(Color.sep).frame(width: 0.5)
                        DetailColumn(m: m, collapsed: false).frame(maxWidth: .infinity)
                    }
                } }
                .disabled(m.editor != nil || m.sheet != nil || m.alert != nil).accessibilityHidden(m.editor != nil || m.sheet != nil || m.alert != nil)
                if let e = m.editor { EditorView(m: m, draft: e).id(e.path + e.skill) }
                overlays(w: w, compact: collapsed, geo: geo.size)
            }
            .onChange(of: collapsed || w >= 900) { _, hidden in if hidden { m.sidebarOverlay = false } }
        }
    }

    @ViewBuilder func overlays(w: CGFloat, compact: Bool, geo: CGSize) -> some View {
        if let menu = m.menu {
            Color.clear.contentShape(Rectangle()).onTapGesture { m.menu = nil }.accessibilityHidden(true)
            let _ = menu
        }
        if let f = m.sheet {
            Color.black.opacity(0.4).ignoresSafeArea()
            SheetView(m: m, form: f).id(f.title).frame(maxWidth: min(540, geo.width - 32))
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: compact ? .top : .center).padding(.top, compact ? 24 : 0)
        }
        if let a = m.alert {
            Color.black.opacity(0.4).ignoresSafeArea()
            switch a {
            case .deleteSkill(let n):
                AlertView(title: "Delete “\(n)”?", message: "Agents that ask for it are told there is no such skill. An agent given it before keeps its copy.", confirm: "Delete", cancel: { m.alert = nil }, perform: { m.deleteSkill(n) })
            case .deleteFile(let p):
                AlertView(title: "Delete “\(p)”?", message: "Agents given this skill earlier keep their copy.", confirm: "Delete", cancel: { m.alert = nil }, perform: { m.deleteFile(p) })
            }
        }
        if m.discard {
            if compact { Color.black.opacity(0.4).ignoresSafeArea() }   // a popover does not dim; a compact action sheet does (MODAL-03)
            else { Color.clear.contentShape(Rectangle()).onTapGesture { m.discard = false }.accessibilityHidden(true) }
            ActionSheet(title: "You have unsaved changes to \(m.editor?.path ?? "this file").", destructive: "Discard Changes", cancel: "Keep Editing", popover: !compact,
                        onDestructive: { m.closeEditor() }, onCancel: { m.discard = false })
                .compositingGroup().shadow(color: .black.opacity(compact ? 0 : 0.25), radius: 20, y: 8)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: compact ? .bottom : .topLeading)
                .padding(.top, compact ? 0 : 48).padding(.leading, compact ? 0 : 12)
        }
    }
}

// MARK: - Self-test

func flat(_ c: NSColor, over base: NSColor, _ appearance: NSAppearance.Name) -> NSColor {
    var out = NSColor.black
    NSAppearance(named: appearance)!.performAsCurrentDrawingAppearance {
        let f = c.usingColorSpace(.sRGB)!, b = base.usingColorSpace(.sRGB)!, a = f.alphaComponent
        out = NSColor(srgbRed: f.redComponent * a + b.redComponent * (1 - a), green: f.greenComponent * a + b.greenComponent * (1 - a), blue: f.blueComponent * a + b.blueComponent * (1 - a), alpha: 1)
    }
    return out
}
func contrast(_ fg: NSColor, _ bg: NSColor, _ appearance: NSAppearance.Name) -> Double {
    func resolve(_ c: NSColor, over: NSColor? = nil) -> (Double, Double, Double) {
        var out = (0.0, 0.0, 0.0)
        NSAppearance(named: appearance)!.performAsCurrentDrawingAppearance {
            let s = c.usingColorSpace(.sRGB)!; var r = s.redComponent, g = s.greenComponent, b = s.blueComponent
            if s.alphaComponent < 1, let back = over?.usingColorSpace(.sRGB) {
                let a = s.alphaComponent
                r = r * a + back.redComponent * (1 - a); g = g * a + back.greenComponent * (1 - a); b = b * a + back.blueComponent * (1 - a)
            }
            out = (r, g, b)
        }
        return out
    }
    func lum(_ c: (Double, Double, Double)) -> Double {
        func f(_ x: Double) -> Double { x <= 0.03928 ? x / 12.92 : pow((x + 0.055) / 1.055, 2.4) }
        return 0.2126 * f(c.0) + 0.7152 * f(c.1) + 0.0722 * f(c.2)
    }
    let (l1, l2) = (lum(resolve(fg, over: bg)), lum(resolve(bg)))
    return (max(l1, l2) + 0.05) / (min(l1, l2) + 0.05)
}

@MainActor func selfTest() -> Bool {
    var ok = true
    func check(_ name: String, _ c: Bool) { print((c ? "PASS " : "FAIL ") + name); if !c { ok = false } }
    let rn = sample[1], tri = sample[2]
    // 001 browse
    check("001 sorted by name", Model().sorted.map(\.name) == ["code-review", "release-notes", "triage"])
    check("001 folded description joined", description(of: rn.text) == "Draft release notes from the merged changes since the last tag")
    check("001 plain description", description(of: sample[0].text) == "Review a change for correctness bugs and unclear names")
    check("001 quoted description keeps #", description(of: "---\ndescription: \"Hi # there\"  # note\n---\nx") == "Hi # there")
    check("001 no front matter is empty", description(of: "# T") == "")
    check("001 unclosed front matter is empty", description(of: "---\ndescription: x\n") == "")
    check("001 front matter properties listed in order", frontMatter(of: rn.text).props.map(\.0) == ["name", "description", "version", "tags"])
    check("001 body excludes front matter", frontMatter(of: rn.text).body.hasPrefix("# Release notes"))
    // 002 read
    check("002 SKILL.md first, others sorted", rn.ordered.map(\.path) == ["SKILL.md", "scripts/changes.sh", "template.md"])
    check("002 file glyphs", glyph("a.sh") == "terminal" && glyph("a.md") == "doc.richtext" && glyph("a.txt") == "doc.plaintext" && glyph(skillFile) == "doc.text.fill")
    check("002 line count subtitle", subtitle(SkillFile(path: "a", text: "x\ny")) == "2 lines" && subtitle(SkillFile(path: "a", text: "")) == "Empty")
    check("002 preview strips SKILL.md front matter", !blocks(of: frontMatter(of: rn.text).body).contains { if case .paragraph(let t) = $0 { return t.contains("---") } else { return false } })
    check("002 markdown blocks", blocks(of: "# H\ntext one\ntext two\n\n- a\n- b\n\n```\ncode\n```") == [.heading(1, "H"), .paragraph("text one text two"), .bullets(["a", "b"]), .code("code")])
    check("002 heading level capped at 3", blocks(of: "##### x") == [.heading(3, "x")])
    check("002 non-heading hash is a paragraph", blocks(of: "#tag") == [.paragraph("#tag")])
    let mr = Model(); mr.choose("triage")
    check("002 choosing a skill opens SKILL.md in the detail", mr.file == skillFile && mr.column == .detail && mr.openFile?.path == skillFile)
    let mo = Model(); mo.sidebarOverlay = true; mo.choose("triage"); check("002 choosing a skill hides the overlay sidebar", !mo.sidebarOverlay)
    mr.open("x"); check("002 opening a file moves to the detail", mr.column == .detail)
    // 003 search
    let ms = Model(); ms.query = "CODE"; check("003 name, ignoring case", ms.visible.map(\.name) == ["code-review"])
    ms.query = "merged changes"; check("003 description", ms.visible.map(\.name) == ["release-notes"])
    ms.query = "zzz"; check("003 no match", ms.visible.isEmpty)
    ms.query = "  "; check("003 blank restores all", ms.visible.count == 3)
    // 004 add a skill and a file
    check("004 name digit start ok", checkName("1a", others: []) == nil)
    check("004 name with space refused", checkName("release notes", others: []) != nil)
    check("004 name 64 ok, 65 refused", checkName(String(repeating: "a", count: 64), others: []) == nil && checkName(String(repeating: "a", count: 65), others: []) != nil)
    check("004 name in use names the clash", checkName("triage", others: ["triage"])?.contains("triage") == true)
    check("004 path rules", checkPath("/etc/x", others: []) != nil && checkPath("../x", others: []) != nil && checkPath("a\\b", others: []) != nil && checkPath("a//b", others: []) != nil && checkPath("SKILL.md", others: []) != nil && checkPath("a.md", others: ["a.md"]) != nil && checkPath("scripts/check.sh", others: []) == nil)
    check("004 errors are one sentence (first problem only)", checkName("release notes", others: ["release notes"])?.hasPrefix("Start with") == true)
    let ma = Model(); ma.sheet = SheetForm(kind: .newSkill)
    check("004 add disabled when blank", !ma.sheetCanSave(ma.sheet!))
    ma.sheet = SheetForm(kind: .newSkill, name: "x", description: "Does x"); check("004 add enabled", ma.sheetCanSave(ma.sheet!))
    ma.commitSheet()
    check("004 new skill has a SKILL.md with the description", description(of: ma.skill?.text ?? "") == "Does x" && ma.names.contains("x"))
    check("004 new skill is selected", ma.selected == "x" && ma.file == skillFile)
    ma.sheet = SheetForm(kind: .newSkill, name: "y"); ma.commitSheet()
    check("004 no description means no front matter", frontMatter(of: ma.skill!.text).props.isEmpty && ma.skill!.text.hasPrefix("# y"))
    ma.sheet = SheetForm(kind: .newFile, path: "scripts/go.sh"); ma.commitSheet()
    check("004 new file is added and opens in the editor", ma.skill!.file("scripts/go.sh") != nil && ma.editor?.path == "scripts/go.sh")
    let mq = Model(); mq.query = "triage"; mq.sheet = SheetForm(kind: .newSkill, name: "zeta"); mq.commitSheet()
    check("004 adding clears the search", mq.visible.map(\.name).contains("zeta"))
    // 005 edit in the editor
    let me = Model(); me.choose("release-notes"); me.open("template.md"); me.startEdit()
    check("005 editor opens on the file, not dirty, cannot save", me.editor?.path == "template.md" && me.editor?.dirty == false && me.editor?.canSave == false)
    me.editor!.text += "More"; check("005 typing makes it dirty and saveable", me.editor!.dirty && me.editor!.canSave)
    me.saveEditor()
    check("005 save writes the file at once and closes", me.skill!.file("template.md")!.text.hasSuffix("More") && me.editor == nil)
    check("005 other files untouched", me.skill!.file("scripts/changes.sh") == rn.file("scripts/changes.sh"))
    me.startEdit(); me.editor!.text = String(repeating: "x", count: Limits.text + 1)
    check("005 over the limit cannot save", me.editor!.overLimit && !me.editor!.canSave)
    let mb = Model(); mb.choose("triage"); mb.startEdit(); mb.editor!.text = "  \n"
    check("005 blank SKILL.md cannot save", !mb.editor!.canSave)
    let mn = Model(); mn.choose("triage"); mn.open("x"); mn.file = "SKILL.md"
    mn.sheet = SheetForm(kind: .renameSkill("triage"), name: "triage2"); mn.commitSheet()
    check("005 rename skill keeps it selected", mn.selected == "triage2" && !mn.names.contains("triage"))
    mn.sheet = SheetForm(kind: .renameSkill("triage2"), name: "code-review")
    check("005 rename onto another refused", mn.sheetError(mn.sheet!) != nil && !mn.sheetCanSave(mn.sheet!))
    mn.sheet = SheetForm(kind: .renameSkill("triage2"), name: "triage2"); check("005 keeping own name is valid", mn.sheetError(mn.sheet!) == nil)
    let mf = Model(); mf.choose("release-notes"); mf.open("template.md")
    mf.sheet = SheetForm(kind: .renameFile("template.md"), path: "docs/template.md"); mf.commitSheet()
    check("005 rename file by path", mf.skill!.file("docs/template.md") != nil && mf.file == "docs/template.md")
    // 006 keep or discard
    let md = Model(); md.choose("triage"); md.startEdit(); md.cancelEditor()
    check("006 untouched cancel leaves at once", md.editor == nil && !md.discard)
    md.startEdit(); md.editor!.text += "x"; md.cancelEditor()
    check("006 changed cancel asks", md.editor != nil && md.discard)
    md.discard = false; check("006 keep editing keeps the text", md.editor!.text.hasSuffix("x"))
    md.cancelEditor(); md.closeEditor()
    check("006 discard leaves with the file unchanged", md.editor == nil && md.skill!.text == tri.text)
    // 007 delete
    let mx = Model(); mx.choose("release-notes"); mx.open("template.md"); mx.deleteFile("template.md")
    check("007 delete file", mx.skill!.file("template.md") == nil && mx.file == skillFile)
    mx.deleteFile(skillFile); check("007 SKILL.md is never deleted", mx.skill!.file(skillFile) != nil)
    mx.deleteSkill("release-notes"); check("007 delete skill", mx.names == ["code-review", "triage"] && mx.selected == nil && mx.column == .content)
    // 008 failure
    let mg = Model(); mg.choose("triage"); mg.startEdit(); mg.editor!.text += "x"; mg.skills.removeAll { $0.name == "triage" }; mg.saveEditor()
    check("008 saving into a removed skill reports and keeps the editor", mg.banner == "There is no such skill." && mg.editor != nil && !mg.names.contains("triage"))
    // review fixes
    let mq2 = Model(); mq2.sheet = SheetForm(kind: .newSkill, name: "q", description: "Review PRs #12: fix \"x\""); mq2.commitSheet()
    check("004 description is quoted and survives # : and quotes", description(of: mq2.skill!.text) == "Review PRs #12: fix \"x\"")
    mq2.sheet = SheetForm(kind: .newSkill, name: "q2", description: String(repeating: "d", count: Limits.description + 1))
    check("004 over-long description refused", mq2.sheetError(mq2.sheet!) != nil && !mq2.sheetCanSave(mq2.sheet!))
    let mren = Model(); mren.choose("release-notes"); mren.sheet = SheetForm(kind: .renameSkill("release-notes"), name: "notes"); mren.commitSheet()
    check("005 renaming a skill updates name: in its front matter", frontMatter(of: mren.skill!.text).props.first { $0.0 == "name" }?.1 == "notes")
    let mrm = Model(); mrm.choose("release-notes"); mrm.open("template.md"); mrm.startEdit(); mrm.editor!.text += "x"
    mrm.skills[1].files.removeAll { $0.path == "template.md" }; mrm.saveEditor()
    check("008 a file removed elsewhere has its own message", mrm.banner?.hasPrefix("This file was renamed or removed") == true && mrm.editor != nil)
    check("001 sorting is natural, case-insensitive", { let m = Model(); m.skills = [Skill(name: "Zeta", files: []), Skill(name: "alpha", files: []), Skill(name: "item10", files: []), Skill(name: "item2", files: [])]; return m.sorted.map(\.name) == ["alpha", "item2", "item10", "Zeta"] }())
    // library, tags, copy, tiles
    check("012 tags read from a flow list", tags(of: sample[0].text) == ["engineering", "review"])
    check("012 no tags is empty", tags(of: "# x").isEmpty && tags(of: "---\ntags: []\n---\n").isEmpty)
    check("012 version read", version(of: sample[0].text) == "1.4.0" && version(of: tri.text) == "")
    let ml = Model(); ml.skills = many
    check("012 tags counted across skills", ml.allTags.first { $0.name == "engineering" }?.count == 3 && ml.count(.all) == 7 + 0 && ml.allTags.map(\.name) == ml.allTags.map(\.name).sorted { byName($0, $1) })
    ml.chooseLibrary(.tag("review"))
    check("012 choosing a tag filters the list and shows it", ml.visible.map(\.name) == ["code-review", "sql-reviewer"] && ml.column == .content)
    ml.query = "sql"; check("012 search narrows within the tag", ml.visible.map(\.name) == ["sql-reviewer"])
    ml.query = ""; ml.chooseLibrary(.all); check("012 All Skills shows everything", ml.visible.count == 7)
    let mc = Model(); mc.choose("triage"); pasteboardEnabled = false; mc.copy(mc.openFile!.text)
    check("013 copy confirms", mc.copied)
    check("013 tile index is stable and in range", tileIndex("code-review") == tileIndex("code-review") && (0..<9).contains(tileIndex("api-docs")) && Set(many.map { tileIndex($0.name) }).count >= 4)
    for (n, a) in [("light", NSAppearance.Name.aqua), ("dark", NSAppearance.Name.darkAqua)] {
        for (i, tile) in Tok.palette.enumerated() {
            let g = Tok.glyph(on: tile, a); let r = contrast(g, tile, a)
            check("NFR \(n) tile \(i) glyph >= 3 (graphic)", r >= 3)
        }
    }
    // review round 3
    let mt = Model(); mt.skills = many; mt.choose("code-review"); mt.chooseLibrary(.tag("writing"))
    check("012 choosing a tag that excludes the open skill closes it", mt.selected == nil && mt.openFile == nil)
    let mt2 = Model(); mt2.skills = many; mt2.chooseLibrary(.tag("writing")); mt2.sheet = SheetForm(kind: .newSkill, name: "fresh"); mt2.commitSheet()
    check("004 adding inside a tag shows the new skill (library resets)", mt2.library == .all && mt2.visible.map(\.name).contains("fresh") && mt2.selected == "fresh")
    let mt3 = Model(); mt3.skills = many; mt3.chooseLibrary(.tag("brand")); mt3.deleteSkill("brand-voice")
    check("012 a tag nobody carries falls back to All Skills", mt3.library == .all)
    check("012 gone tag requested directly falls back", { let m = Model(); m.skills = many; m.chooseLibrary(.tag("nothing")); return m.library == .all }())
    check("012 block list tags", tags(of: "---\ntags:\n  - Writing\n  - review\n---\nx") == ["writing", "review"])
    check("012 quoted flow tags lose their quotes", tags(of: "---\ntags: [\"a\", 'b']\n---\nx") == ["a", "b"])
    check("012 tags are lowercased so Writing and writing are one", tags(of: "---\ntags: [Writing, writing]\n---\nx") == ["writing", "writing"] && { let m = Model(); m.skills = [Skill(name: "a", files: [SkillFile(path: skillFile, text: "---\ntags: [Writing]\n---\n")]), Skill(name: "b", files: [SkillFile(path: skillFile, text: "---\ntags: [writing]\n---\n")])]; return m.allTags.count == 1 && m.allTags[0].count == 2 }())
    check("001 file count means other files", sample[0].others.count == 1 && tri.others.isEmpty)
    // Overflow (NFR, decision 009): what the engine and the layout rules decide. Text wrapping inside a box is the platform's;
    // it is shown in the long-content images and cannot be measured here (no window, no layout pass).
    let lc = longSkill.files[0].text
    let lcBlocks = blocks(of: frontMatter(of: lc).body)
    func isP(_ b: Block) -> Bool { if case .paragraph = b { return true }; return false }
    func isC(_ b: Block) -> Bool { if case .code = b { return true }; return false }
    func isT(_ b: Block) -> Bool { if case .table = b { return true }; return false }
    check("009 the long-content skill has a 64-character name (the limit)", longName.count == Limits.name && checkName(longName, others: []) == nil)
    check("009 the long-content skill has a long path and a very long unbroken run", longPath.count > 80 && longPath.count <= Limits.path && lc.split(whereSeparator: { $0 == " " || $0 == "\n" }).map(\.count).max()! > 100)
    check("009 prose blocks wrap", lcBlocks.contains(where: isP) && lcBlocks.filter(isP).allSatisfy { $0.overflow == .wrap })
    check("009 headings and bullets wrap", Block.heading(1, "x").overflow == .wrap && Block.bullets(["x"]).overflow == .wrap)
    check("009 a fenced code block scrolls inside its box", lcBlocks.contains(where: isC) && lcBlocks.filter(isC).allSatisfy { $0.overflow == .scrollInside })
    check("009 a table is one block that scrolls inside its box", lcBlocks.filter(isT).count == 1 && lcBlocks.filter(isT).allSatisfy { $0.overflow == .scrollInside })
    check("009 table lines stay together, in order", { if case .table(let t)? = lcBlocks.first(where: isT) { return t.components(separatedBy: "\n").count == 3 && t.hasPrefix("| Name") } else { return false } }())
    check("009 the table row and the code line are wider than a phone's measure (so they must scroll)", ScrollBox(text: "| nightly-integration | platform | 2026-11-30 02:00 | 41m12s | passed | none |").lineWidth > 330 && ScrollBox(text: "let result = try await client.send(request, retries: 3, timeout: .seconds(30), headers: [:])").lineWidth > 330)
    let chipRows = flowPlacement(widths: [400, 90, 70], container: 300)
    check("009 a chip wider than its row is cut to the row", chipRows.cells[0].w == 300 && chipRows.cells.allSatisfy { $0.x + $0.w <= 300 } && chipRows.width <= 300)
    check("009 chips wrap onto further rows (the cut chip takes a row; the next two share the second)", chipRows.rows == 2 && chipRows.cells.map(\.row) == [0, 1, 1] && flowPlacement(widths: [90, 70, 60], container: 300).rows == 1)
    check("009 no chip row is ever wider than its container, at any width", [360, 330, 300, 200, 100].allSatisfy { w in let p = flowPlacement(widths: [400, 123, 77, 250, 41], container: CGFloat(w)); return p.cells.allSatisfy { $0.x + $0.w <= CGFloat(w) + 0.001 } && p.width <= CGFloat(w) + 0.001 })
    let wide = blocks(of: longSkill.files.first(where: { $0.path == "wide.md" })!.text)
    check("009 the wide.md Preview has a code block and a table, both scroll inside their box, and its prose wraps", wide.contains(where: isC) && wide.contains(where: isT) && wide.filter { isC($0) || isT($0) }.allSatisfy { $0.overflow == .scrollInside } && wide.filter(isP).allSatisfy { $0.overflow == .wrap })
    check("009 longcontent-code opens wide.md on Preview", { let m = Model(); m.apply(script: "longcontent-code"); return m.selected == longName && m.file == "wide.md" && m.tab == 0 }())
    check("009 longcontent selects the long skill and shows it", { let m = Model(); m.apply(script: "longcontent"); return m.selected == longName && m.skills.contains { $0.name == longName } && m.column == .detail }())
    check("009 the long skill's long tag stays whole in the data (the chip truncates, Properties keeps it)", tags(of: lc) == [longTag, "review"])
    // contrast: text 4.5:1 on its real surface, both appearances
    for (n, a) in [("light", NSAppearance.Name.aqua), ("dark", NSAppearance.Name.darkAqua)] {
        let pairs: [(String, NSColor, NSColor)] = [
            ("label/grouped", Tok.label, Tok.bgGroupedElevated), ("label2/grouped", Tok.label2, Tok.bgGroupedElevated),
            ("label2/row", Tok.label2, Tok.bgGroupedElevated2), ("label2/elevated", Tok.label2, Tok.bgElevated),
            ("tint/grouped", Tok.tint, Tok.bgGroupedElevated), ("tint/row", Tok.tint, Tok.bgGroupedElevated2), ("tint/elevated", Tok.tint, Tok.bgElevated),
            ("red/row", Tok.red, Tok.bgGroupedElevated2), ("red/elevated", Tok.red, Tok.bgElevated), ("red/grouped", Tok.red, Tok.bgGroupedElevated),
            ("white/tint-fill", .white, Tok.tintFill),
            ("label2/search field (fill4 over grouped)", Tok.label2, flat(Tok.fill4, over: Tok.bgGroupedElevated, a)),
            ("label/code chip (fill4 over elevated)", Tok.label, flat(Tok.fill4, over: Tok.bgElevated, a)),
            ("label/skill body on the primary ground", Tok.label, Tok.bgElevated),
            ("label2/Properties key on the secondary card", Tok.label2, Tok.bgSecondary), ("label/Properties value on the secondary card", Tok.label, Tok.bgSecondary),
            ("label2/Files subtitle on the secondary card", Tok.label2, Tok.bgSecondary), ("tint/Add File on the secondary card", Tok.tint, Tok.bgSecondary),
            ("label2/source line numbers on the primary ground", Tok.label2, Tok.bgElevated),
            ("label/chip in Properties (fill3 over the secondary card)", Tok.label, flat(Tok.fill3, over: Tok.bgSecondary, a)),
        ]
        for (name, fg, bg) in pairs {
            let r = contrast(fg, bg, a); print(String(format: "INFO %@ %@ %.2f", n, name, r))
            check("NFR \(n) \(name) >= 4.5", r >= 4.5)
        }
        // Standard-control look (no outline): the raised segment against its well is a graphic, 3:1 by COLOR-16, but Apple's own
        // control does not meet it. Recorded as MEASURED, neither asserted nor failed (a known limit in the handover).
        let well = flat(Tok.fill2, over: Tok.bgElevated, a)
        print(String(format: "MEASURED %@ segment thumb/well on the primary ground (the skill pane) %.2f (standard control, known limit; 3:1 not met)", n, contrast(Tok.thumb, well, a)))
        // No ring on a selected row's tile: the tile against the selected row's tint fill is a known limit, measured per tile.
        let tileOnSel = Tok.palette.indices.map { (i: $0, c: contrast(Tok.palette[$0], Tok.tintFill, a)) }
        let low = tileOnSel.min { $0.c < $1.c }!
        print(String(format: "MEASURED %@ tile/selected-row fill: lowest %.2f (tile %d), highest %.2f (no ring; known limit, 3:1 not asserted)", n, low.c, low.i, tileOnSel.map(\.c).max()!))
        let sep = contrast(Tok.separator, Tok.bgGroupedElevated2, a); print(String(format: "INFO %@ separator/row %.2f (a divider, not required to be 3:1)", n, sep))
    }
    print(ok ? "ALL PASS" : "SOME FAILED")
    return ok
}

// MARK: - Entry

func argument(_ name: String) -> String? {
    let a = CommandLine.arguments
    guard let i = a.firstIndex(of: name), i + 1 < a.count else { return nil }
    return a[i + 1]
}

@MainActor func renderGrab(to path: String) -> Bool {
    let parts = (argument("--size") ?? "960x640").split(separator: "x").compactMap { Double($0) }
    guard parts.count == 2 else { return false }
    let view = SkillsView(script: argument("--keys") ?? "many,select:code-review")
        .frame(width: parts[0], height: parts[1])
        .environment(\.colorScheme, argument("--appearance") == "dark" ? .dark : .light)
    let renderer = ImageRenderer(content: view)
    renderer.scale = 2
    guard let tiff = renderer.nsImage?.tiffRepresentation, let rep = NSBitmapImageRep(data: tiff),
          let png = rep.representation(using: .png, properties: [:]) else { return false }
    return (try? png.write(to: URL(fileURLWithPath: path))) != nil
}

@main
struct SkillsApp: App {
    init() {
        if CommandLine.arguments.contains("--selftest") { exit(MainActor.assumeIsolated { selfTest() } ? 0 : 1) }
        if let out = argument("--render") { exit(MainActor.assumeIsolated { renderGrab(to: out) } ? 0 : 1) }
        NSApplication.shared.setActivationPolicy(.regular)
        DispatchQueue.main.async { NSApplication.shared.activate(ignoringOtherApps: true) }
    }
    var body: some Scene {
        WindowGroup("Skills") {
            SkillsView(script: argument("--keys") ?? "many,select:code-review").frame(minWidth: 360, minHeight: 420)
        }
        .defaultSize(width: 980, height: 640)
    }
}
