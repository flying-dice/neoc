// Notebooks: a single-file SwiftUI prototype of the Notebooks window (designs/002-notebooks-window.md).
//
// Build and run (macOS 14 or later):
//   swiftc -parse-as-library -swift-version 5 -O Notebooks.swift -o /tmp/Notebooks && /tmp/Notebooks
// Check the story criteria without a window:
//   /tmp/Notebooks --selftest
// Render a screen grab at an exact size, with no window (used by the swift-prototypes capture script):
//   /tmp/Notebooks --render out.png --size 1000x660 --appearance dark --keys 'select:Launch plan,write'
//
// `--keys` is a comma-separated script of states, applied in order. Tokens:
//   many (four more notes) | select:<title> | library:all|bookmarked|<tag> | graph | notebook:<name>
//   | col:sidebar|content|detail (narrow windows) | search:<text> | empty | loadfail | sidebar (intermediate widths)
//   | write | write-dirty | edited | saving | savefail | over-limit | hostdown | read | newnote | today | tick:<n>
//   | switcher:<text> | newnotebook | newnotebook-error | rename | rename-error | delete-note | delete-notebook
//   | menu:notebook|list|note | copied | ext-delete:<title> | ext-write
//
// Built from the vault's stories, decisions and index, and the vos ui-styleguide (tokens, type ramp, rule ids in
// comments). Colours are the tokens in packages/ui/src/styles/tokens.css, written out here because SwiftUI cannot read
// CSS. Sizes are the type ramp in points. The vos font (Inter) is replaced by the system font. In --render, text
// fields, the text editor and scroll views are static stand-ins (ImageRenderer cannot draw AppKit controls); the live
// window uses real TextField, TextEditor and ScrollView. Time is fixed (30 Nov 2026, 14:20) so every run repeats.

import SwiftUI
import AppKit

// MARK: - Engine (no UI, so --selftest can drive it)

struct Note: Equatable { var title: String; var text: String; var bookmarked = false; var changed: Date }
struct Notebook: Equatable { var name: String; var notes: [Note] }

enum Limits { static let notebook = 60, title = 120, text = 200_000, query = 200, results = 50, switcher = 8, excerpt = 160 }

func key(_ s: String) -> String { s.trimmingCharacters(in: .whitespacesAndNewlines).lowercased() }
func byTitle(_ a: String, _ b: String) -> Bool { a.localizedStandardCompare(b) == .orderedAscending }

// Time is fixed so renders and the self-test repeat: "now" is 30 Nov 2026, 14:20, in a fixed calendar.
let cal: Calendar = { var c = Calendar(identifier: .gregorian); c.timeZone = TimeZone(identifier: "UTC")!; return c }()
func date(_ y: Int, _ m: Int, _ d: Int, _ h: Int = 12, _ mi: Int = 0) -> Date { cal.date(from: DateComponents(year: y, month: m, day: d, hour: h, minute: mi))! }
let now = date(2026, 11, 30, 14, 20)
let monthNames = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]
/// Clock time today, "Yesterday", or a date like 9 Jun 2026 (story 001).
func stamp(_ d: Date, now: Date = now) -> String {
    if cal.isDate(d, inSameDayAs: now) { return String(format: "%02d:%02d", cal.component(.hour, from: d), cal.component(.minute, from: d)) }
    if let y = cal.date(byAdding: .day, value: -1, to: now), cal.isDate(d, inSameDayAs: y) { return "Yesterday" }
    return "\(cal.component(.day, from: d)) \(monthNames[cal.component(.month, from: d) - 1]) \(cal.component(.year, from: d))"
}
func dailyTitle(_ d: Date = now) -> String { String(format: "%04d-%02d-%02d", cal.component(.year, from: d), cal.component(.month, from: d), cal.component(.day, from: d)) }
func isDaily(_ title: String) -> Bool { title.range(of: "^\\d{4}-\\d{2}-\\d{2}$", options: .regularExpression) != nil }

// MARK: Markdown text: code masking, links, tags, excerpt

func blank(_ s: String) -> String { String(repeating: " ", count: s.utf16.count) }
func blanking(_ s: String, ranges: [NSRange]) -> String {
    var out = s
    for r in ranges.sorted(by: { $0.location > $1.location }) { out = (out as NSString).replacingCharacters(in: r, with: blank((s as NSString).substring(with: r))) }
    return out
}
/// The text with fenced and inline code replaced by spaces of the same length, so links and tags in code are ignored.
func masked(_ text: String) -> String {
    var lines: [String] = []; var fence = false
    for l in text.components(separatedBy: "\n") {
        if l.trimmingCharacters(in: .whitespaces).hasPrefix("```") { fence.toggle(); lines.append(blank(l)); continue }
        lines.append(fence ? blank(l) : l)
    }
    let s = lines.joined(separator: "\n")
    let re = try! NSRegularExpression(pattern: "`[^`\\n]*`")
    return blanking(s, ranges: re.matches(in: s, range: NSRange(location: 0, length: (s as NSString).length)).map(\.range))
}

struct Link: Equatable { var target: String; var heading: String?; var shown: String?; var range: NSRange }
let linkRE = try! NSRegularExpression(pattern: "\\[\\[([^\\[\\]|#^]+?)(?:#([^\\[\\]|]*))?(?:\\|([^\\[\\]]*))?\\]\\]")
func links(in text: String) -> [Link] {
    let m = masked(text), ns = m as NSString
    return linkRE.matches(in: m, range: NSRange(location: 0, length: ns.length)).compactMap { r in
        func g(_ i: Int) -> String? { r.range(at: i).location == NSNotFound ? nil : ns.substring(with: r.range(at: i)) }
        let target = g(1)!.trimmingCharacters(in: .whitespacesAndNewlines)
        return target.isEmpty ? nil : Link(target: target, heading: g(2), shown: g(3), range: r.range)   // [[ ]] is not a link
    }
}
let tagRE = try! NSRegularExpression(pattern: "(?:^|(?<=[\\s(]))#([\\p{L}\\p{N}_/-]+)", options: .anchorsMatchLines)
/// Tags: lower-cased, letters digits _ - /, never all digits (so #1 is not a tag); none in code or link headings.
func tags(of text: String) -> [String] {
    let m = masked(text)
    let s = blanking(m, ranges: links(in: text).map(\.range)), ns = s as NSString
    var out: [String] = []
    for r in tagRE.matches(in: s, range: NSRange(location: 0, length: ns.length)) {
        let t = ns.substring(with: r.range(at: 1)).lowercased()
        if t.allSatisfy({ $0.isNumber }) || out.contains(t) { continue }
        out.append(t)
    }
    return out
}
func plain(_ s: String) -> String {
    var t = s.trimmingCharacters(in: .whitespaces)
    for p in ["^#{1,6}\\s+", "^>\\s?", "^[-*+]\\s+\\[[ xX]\\]\\s+", "^[-*+]\\s+", "^\\d+\\.\\s+"] { t = t.replacingOccurrences(of: p, with: "", options: .regularExpression) }
    t = t.replacingOccurrences(of: "\\[\\[([^\\[\\]|#]+)(?:#[^\\[\\]|]*)?\\|([^\\[\\]]*)\\]\\]", with: "$2", options: .regularExpression)
    t = t.replacingOccurrences(of: "\\[\\[([^\\[\\]|#]+)(?:#[^\\[\\]|]*)?\\]\\]", with: "$1", options: .regularExpression)
    t = t.replacingOccurrences(of: "\\[([^\\]]*)\\]\\([^)]*\\)", with: "$1", options: .regularExpression)
    for m in ["**", "__", "~~", "==", "`", "*"] { t = t.replacingOccurrences(of: m, with: "") }
    return t.trimmingCharacters(in: .whitespaces)
}
/// The list excerpt: the first non-heading line, or the first heading when there is nothing else; marks stripped; 160 characters.
func excerpt(of text: String) -> String {
    let lines = text.components(separatedBy: "\n").map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty && !$0.hasPrefix("```") }
    let pick = lines.first { !$0.hasPrefix("#") } ?? lines.first ?? ""
    let s = plain(pick)
    return s.count > Limits.excerpt ? String(s.prefix(Limits.excerpt - 1)) + "…" : s
}
/// The reading view drops a leading "# Title" that repeats the note's title, which is already shown above the text.
func withoutTitleHeading(_ text: String, title: String) -> String {
    var lines = text.components(separatedBy: "\n")
    guard let i = lines.firstIndex(where: { !$0.trimmingCharacters(in: .whitespaces).isEmpty }) else { return text }
    let t = lines[i].trimmingCharacters(in: .whitespaces)
    guard t.hasPrefix("# "), key(String(t.dropFirst(2))) == key(title) else { return text }
    lines.remove(at: i)
    return lines.joined(separator: "\n").trimmingCharacters(in: .newlines)
}
func clip(_ s: String) -> String { s.count > Limits.excerpt ? String(s.prefix(Limits.excerpt - 1)) + "…" : s }
/// The line of `text` that contains the UTF-16 offset.
func line(of text: String, at loc: Int) -> String {
    var pos = 0
    for l in text.components(separatedBy: "\n") { let n = l.utf16.count; if loc <= pos + n { return l }; pos += n + 1 }
    return ""
}

/// Rewrites every [[old]], [[old|shown]], [[old#heading]] to the new title, keeping the shown text and heading.
func rewriteLinks(_ text: String, from old: String, to new: String) -> String {
    var out = text
    for l in links(in: text).reversed() where key(l.target) == key(old) {
        var s = "[[" + new
        if let h = l.heading { s += "#" + h }
        if let sh = l.shown { s += "|" + sh }
        out = (out as NSString).replacingCharacters(in: l.range, with: s + "]]")
    }
    return out
}

// MARK: Reading view blocks

struct Item: Equatable { var depth: Int; var ordered: Int?; var task: Bool?; var text: String; var taskIndex: Int? }
enum Block: Equatable { case heading(Int, String), paragraph(String), list([Item]), quote(String), code(String), table(String), rule }
/// What a block does when its content is wider than the page (NFR, decision 012): prose wraps anywhere; code and tables
/// keep their lines and scroll sideways inside their own box.
enum Overflow: Equatable { case wrap, scrollInside }
extension Block { var overflow: Overflow { switch self { case .code, .table: .scrollInside; default: .wrap } } }
let itemRE = try! NSRegularExpression(pattern: "^(\\s*)([-*+]|\\d+\\.)\\s+(.*)$")
func blocks(of md: String) -> [Block] {
    var out: [Block] = [], para: [String] = [], items: [Item] = [], quote: [String] = [], code: [String] = [], table: [String] = [], inCode = false, tasks = 0
    func flush() {
        if !para.isEmpty { out.append(.paragraph(para.joined(separator: "\n"))); para = [] }
        if !items.isEmpty { out.append(.list(items)); items = [] }
        if !quote.isEmpty { out.append(.quote(quote.joined(separator: "\n"))); quote = [] }
        if !table.isEmpty { out.append(.table(table.joined(separator: "\n"))); table = [] }
    }
    for l in md.components(separatedBy: "\n") {
        if l.trimmingCharacters(in: .whitespaces).hasPrefix("```") { if inCode { out.append(.code(code.joined(separator: "\n"))); code = [] } else { flush() }; inCode.toggle(); continue }
        if inCode { code.append(l); continue }
        let t = l.trimmingCharacters(in: .whitespaces)
        if t.isEmpty { flush(); continue }
        if t.range(of: "^(-{3,}|\\*{3,}|_{3,})$", options: .regularExpression) != nil { flush(); out.append(.rule); continue }
        if t.hasPrefix("|") { if !para.isEmpty || !items.isEmpty || !quote.isEmpty { flush() }; table.append(t); continue }
        if t.hasPrefix("#"), let sp = t.firstIndex(of: " "), t[..<sp].allSatisfy({ $0 == "#" }), t.distance(from: t.startIndex, to: sp) <= 6 {
            flush(); out.append(.heading(min(t.distance(from: t.startIndex, to: sp), 3), String(t[t.index(after: sp)...]))); continue
        }
        if t.hasPrefix(">") { if !para.isEmpty || !items.isEmpty || !table.isEmpty { flush() }; quote.append(String(t.dropFirst()).trimmingCharacters(in: .whitespaces)); continue }
        if let m = itemRE.firstMatch(in: l, range: NSRange(location: 0, length: (l as NSString).length)) {
            if !para.isEmpty || !quote.isEmpty || !table.isEmpty { flush() }
            let ns = l as NSString
            let indent = ns.substring(with: m.range(at: 1)).replacingOccurrences(of: "\t", with: "  ").count
            let marker = ns.substring(with: m.range(at: 2)); var text = ns.substring(with: m.range(at: 3)); var task: Bool? = nil; var ti: Int? = nil
            if let tm = text.range(of: "^\\[([ xX])\\]\\s+", options: .regularExpression) { task = text[text.index(after: text.startIndex)] != " "; text = String(text[tm.upperBound...]); ti = tasks; tasks += 1 }
            items.append(Item(depth: min(indent / 2, 4), ordered: marker.last == "." ? Int(marker.dropLast()) : nil, task: task, text: text, taskIndex: ti)); continue
        }
        if !items.isEmpty || !quote.isEmpty || !table.isEmpty { flush() }
        para.append(t)
    }
    if inCode { out.append(.code(code.joined(separator: "\n"))) }
    flush()
    return out
}
let taskRE = try! NSRegularExpression(pattern: "^(\\s*(?:[-*+]|\\d+\\.)\\s+)\\[([ xX])\\](?=\\s)")
/// Ticks or unticks the nth task, outside fenced code.
func toggleTask(_ text: String, _ index: Int) -> String {
    var lines = text.components(separatedBy: "\n"), n = 0, fence = false
    for i in lines.indices {
        if lines[i].trimmingCharacters(in: .whitespaces).hasPrefix("```") { fence.toggle(); continue }
        if fence { continue }
        let ns = lines[i] as NSString
        if let m = taskRE.firstMatch(in: lines[i], range: NSRange(location: 0, length: ns.length)) {
            if n == index { lines[i] = ns.replacingCharacters(in: m.range(at: 2), with: ns.substring(with: m.range(at: 2)) == " " ? "x" : " ") }
            n += 1
        }
    }
    return lines.joined(separator: "\n")
}

// MARK: Rules

/// One sentence, the first problem; nil when fine. Blank is not an error (it only gates the button).
func checkTitle(_ raw: String, others: [String]) -> String? {
    let t = raw.trimmingCharacters(in: .whitespacesAndNewlines)
    if t.isEmpty { return nil }
    if t.count > Limits.title { return "Use \(Limits.title) characters or fewer." }
    if t.contains(where: { "[]|#^".contains($0) }) { return "A title can’t have [ ] | # or ^ in it." }
    if others.contains(where: { key($0) == key(t) }) { return "There is a note called “\(t)” already." }
    return nil
}
func checkNotebook(_ raw: String, others: [String]) -> String? {
    let n = raw.trimmingCharacters(in: .whitespacesAndNewlines)
    if n.isEmpty { return nil }
    if n.count > Limits.notebook { return "Use \(Limits.notebook) characters or fewer." }
    if others.contains(where: { key($0) == key(n) }) { return "There is a notebook called “\(n)” already." }
    return nil
}
/// "Untitled", then "Untitled 2", "Untitled 3"…
func untitled(_ titles: [String]) -> String {
    let taken = Set(titles.map(key)); if !taken.contains("untitled") { return "Untitled" }
    var i = 2; while taken.contains("untitled \(i)") { i += 1 }; return "Untitled \(i)"
}
/// Switcher score: nil when the query does not match; higher is better. Exact, prefix, contains, then in-order letters.
func fuzzy(_ q: String, _ title: String) -> Int? {
    let q = key(q), t = title.lowercased()
    if q.isEmpty { return 0 }
    if t == q { return 1000 }
    if t.hasPrefix(q) { return 800 - t.count }
    if let r = t.range(of: q) { return 600 - t.distance(from: t.startIndex, to: r.lowerBound) }
    var i = t.startIndex, gaps = 0
    for c in q { guard let f = t[i...].firstIndex(of: c) else { return nil }; gaps += t.distance(from: i, to: f); i = t.index(after: f) }
    return max(1, 300 - gaps)
}

/// Dots and lines of a notebook: a fixed spring layout in the unit square, so the picture repeats.
struct GraphData { var titles: [String]; var edges: [(Int, Int)]; var pos: [CGPoint] }
func graph(of notes: [Note]) -> GraphData {
    let titles = notes.map(\.title).sorted(by: byTitle), idx = Dictionary(uniqueKeysWithValues: titles.enumerated().map { (key($1), $0) })
    var edgeSet = Set<[Int]>()
    for n in notes {
        guard let a = idx[key(n.title)] else { continue }
        for l in links(in: n.text) { if let b = idx[key(l.target)], b != a { edgeSet.insert([min(a, b), max(a, b)]) } }
    }
    let edges = edgeSet.sorted { $0.lexicographicallyPrecedes($1) }.map { ($0[0], $0[1]) }
    let n = titles.count
    guard n > 0 else { return GraphData(titles: [], edges: [], pos: []) }
    var p = (0..<n).map { CGPoint(x: 0.5 + 0.4 * cos(Double($0) * 2 * .pi / Double(n)), y: 0.5 + 0.4 * sin(Double($0) * 2 * .pi / Double(n))) }
    let k = 0.95 / sqrt(Double(n))   // Fruchterman-Reingold: repulsion k²/d, attraction d²/k, a cooling step, kept inside the frame
    for it in 0..<300 {
        var f = [CGPoint](repeating: .zero, count: n)
        for i in 0..<n { for j in 0..<n where i != j {
            let dx = p[i].x - p[j].x, dy = p[i].y - p[j].y, d = max(0.01, hypot(dx, dy)), r = k * k / d
            f[i].x += dx / d * r; f[i].y += dy / d * r
        } }
        for (a, b) in edges {
            let dx = p[a].x - p[b].x, dy = p[a].y - p[b].y, d = max(0.01, hypot(dx, dy)), r = d * d / k
            f[a].x -= dx / d * r; f[a].y -= dy / d * r; f[b].x += dx / d * r; f[b].y += dy / d * r
        }
        let temp = 0.12 * (1 - Double(it) / 300) + 0.002
        for i in 0..<n {
            let m = max(0.0001, hypot(f[i].x, f[i].y)), s = min(m, temp) / m
            p[i].x = min(max(p[i].x + f[i].x * s, 0), 1); p[i].y = min(max(p[i].y + f[i].y * s, 0), 1)
        }
    }
    let xs = p.map(\.x), ys = p.map(\.y), x0 = xs.min()!, x1 = xs.max()!, y0 = ys.min()!, y1 = ys.max()!
    let pos = p.map { CGPoint(x: x1 > x0 ? ($0.x - x0) / (x1 - x0) : 0.5, y: y1 > y0 ? ($0.y - y0) / (y1 - y0) : 0.5) }
    return GraphData(titles: titles, edges: edges, pos: pos)
}

/// How many pairs of node labels overlap in a graph card of this size (dot 16 pt, label 13 pt text under it, at most 96 pt wide).
func labelOverlaps(_ g: GraphData, width: Double, height: Double) -> Int {
    let pad = 52.0, w = width - pad * 2, h = height - pad * 2
    let boxes: [(x0: Double, x1: Double, y0: Double, y1: Double)] = g.titles.enumerated().map { i, t in
        let lw = min(96, Double(t.count) * 7 + 8), cx = pad + Double(g.pos[i].x) * w, cy = pad + Double(g.pos[i].y) * h
        return (cx - lw / 2, cx + lw / 2, cy + 10, cy + 28)
    }
    var n = 0
    for i in 0..<boxes.count { for j in (i + 1)..<boxes.count where boxes[i].x0 < boxes[j].x1 && boxes[j].x0 < boxes[i].x1 && boxes[i].y0 < boxes[j].y1 && boxes[j].y0 < boxes[i].y1 { n += 1 } }
    return n
}
/// The sort of the list: bookmarked first, then the most recently changed.
func listOrder(_ a: Note, _ b: Note) -> Bool {
    if a.bookmarked != b.bookmarked { return a.bookmarked }
    if a.changed != b.changed { return a.changed > b.changed }
    return byTitle(a.title, b.title)
}
/// A tile colour from a note's first tag, so notes that share a tag share a colour; no tag is gray.
func tileIndex(_ tag: String?) -> Int { guard let tag else { return 9 }; return tag.unicodeScalars.reduce(0) { ($0 &* 31 &+ Int($1.value)) % 10_007 } % 9 }

// MARK: State

struct SheetForm: Equatable {
    enum Kind: Equatable { case newNotebook, renameNote(String) }
    var kind: Kind; var text = ""
    var title: String { switch kind { case .newNotebook: "New Notebook"; case .renameNote: "Rename Note" } }
    var confirm: String { switch kind { case .newNotebook: "Add"; case .renameNote: "Save" } }
    var label: String { switch kind { case .newNotebook: "Name"; case .renameNote: "Title" } }
    var placeholder: String { switch kind { case .newNotebook: "Reading"; case .renameNote: "Title" } }
}
enum SaveState: Equatable { case saved, edited, saving, failed }
struct Draft: Equatable {
    var title: String; var text: String; var state = SaveState.saved
    var overLimit: Bool { text.count > Limits.text }
}
enum Library: Equatable {
    case all, bookmarked, tag(String)
    var title: String { switch self { case .all: "All Notes"; case .bookmarked: "Bookmarked"; case .tag(let t): "#\(t)" } }
}
enum Col { case sidebar, content, detail }
enum Mode { case read, write }
enum Alert: Equatable { case deleteNote(String), deleteNotebook(String) }
enum MenuKind: Equatable { case notebook, list, note }
nonisolated(unsafe) var pasteboardEnabled = true

enum AgentResult<T> { case ok(T), error(String) }
struct AgentNote: Equatable { var title: String; var excerpt: String; var tags: [String] }

let hostSaveFailed = "VOS didn’t answer, so this note isn’t saved yet. Your text is still here."
let hostTaskFailed = "VOS didn’t answer, so the task wasn’t changed."
let hostRenameFailed = "VOS didn’t answer, so nothing was renamed. Try again in a moment."
let conflictBanner = "This note changed somewhere else while you were writing. Keep Mine replaces their version; Use Theirs drops your edits."

func sampleNotes() -> [Note] {
    [Note(title: "Home", text: "# Home\nStart here. The [[Launch plan]] is the main thread; the weekly [[Meeting notes]] sit beside it.\n\n## Areas\n- [[Reading list]]\n- [[Ideas]] #ideas\n- [[Glossary]]\n\n#hub", bookmarked: true, changed: date(2026, 11, 30, 9, 12)),
     Note(title: "Launch plan", text: "# Launch plan\nShip the notebooks beta by **16 December**. Owner: Sam.\n\n## Tasks\n- [x] Draft the announcement\n- [ ] Review the [[Glossary|glossary terms]]\n- [ ] Book the demo, see [[Meeting notes]]\n  - [ ] Pick a date\n\n> Keep the scope small. ==No new features after freeze.==\n\n```\n#not-a-tag [[not a link]]\n```\n\nNumbers are in [[Pricing]]. Questions to the [[Ideas#Backlog]]. #project #launch", bookmarked: true, changed: date(2026, 11, 30, 13, 40)),
     Note(title: "Meeting notes", text: "# Meeting notes\nTuesday’s sync. Freeze on the 9th; docs by the 12th.\n\n1. Review [[Launch plan]]\n2. Agree owners\n3. Next sync\n\n#meetings #project", changed: date(2026, 11, 29, 17, 5)),
     Note(title: "2026-11-30", text: "# 2026-11-30\n- [ ] Reply to Sam\n- [x] Outline [[Launch plan]]\n\n#daily", changed: date(2026, 11, 30, 8, 30)),
     Note(title: "Reading list", text: "# Reading list\n- *Shape Up*, chapter 3\n- [A pattern language](https://example.com/patterns)\n- ~~Old RFC~~, replaced by [[Ideas#Backlog]]\n\n#reading", changed: date(2026, 11, 12, 10, 0)),
     Note(title: "Ideas", text: "# Ideas\nHalf-formed thoughts.\n\n## Backlog\n- Graph view with clusters #ideas\n- A daily note template #ideas", changed: date(2026, 10, 29, 16, 30)),
     Note(title: "Glossary", text: "# Glossary\n**Note**: a page of Markdown.\n**Notebook**: notes that link to each other.\nUsed in the [[Launch plan]].\n\n#reference", changed: date(2026, 9, 3, 11, 0))]
}
func extraNotes() -> [Note] {
    func n(_ t: String, _ body: String, _ d: Date) -> Note { Note(title: t, text: "# \(t)\n\(body)", changed: d) }
    return [n("Roadmap", "Q1 and Q2 themes, ordered by the [[Launch plan]]. #project", date(2026, 11, 27, 15, 0)),
            n("Onboarding checklist", "- [ ] Accounts\n- [ ] Read the [[Glossary]] #reference", date(2026, 11, 24, 9, 30)),
            n("Retro Q3", "What went well, what to change. #meetings", date(2026, 10, 2, 14, 0)),
            n("Formatting sampler", "A paragraph with *italic*, **bold**, ~~strikethrough~~, `inline code` and a [web link](https://example.com).\nA second line in the same paragraph.\n\n1. First\n   1. Nested first\n   2. Nested second\n2. Second\n\n---\n\n<b>Raw HTML</b> stays text. #reference", date(2026, 11, 22, 12, 0)),
            n("Customer calls", "Notes from calls with early users; themes go to [[Ideas]]. #research", date(2026, 11, 20, 10, 15))]
}
/// Content that does not fit (decision 012): a note with a title at the 120-character limit, a very long unbroken line,
/// a long URL, a long link label, a tag too long for any chip, a long task and quote; a second note with a code block
/// and a table wider than the screen; and a notebook name at the 60-character limit. Shown by `--keys longcontent`.
let longTitle = "A very long note title that reaches the one hundred and twenty character limit, so every row that shows it has to cut it"
let longNotebook = "A notebook name that is exactly the sixty characters allowed"
let longTag = "a-tag-that-is-far-too-long-to-fit-beside-anything-on-a-phone-screen"
let unbroken = String(repeating: "Unbroken", count: 14)
let longQuery = String(repeating: "searching", count: 12)
let wideTitle = "Wide content"
func longNotes() -> [Note] {
    [Note(title: longTitle, text: "# \(longTitle)\nUnbroken run: \(unbroken) ends here.\n\n## Heading-with-one-very-long-word-that-has-no-break-in-it-anywhere-at-all-and-keeps-going-on\n\nRead https://example.com/docs/a/very/long/path/without/any/break/in/it/at/all/and/more/and/more/and/more/please.\n\nSee [[Glossary|a-link-label-with-no-spaces-that-is-much-too-long-to-fit-on-one-line-of-a-phone]] and [[Launch plan]].\n\n- [ ] A task whose text is one very long run \(unbroken)\n\n> A quote with a very long unbroken word: \(unbroken)\n\n#project #\(longTag)", changed: date(2026, 11, 30, 14, 5)),
     Note(title: wideTitle, text: "# \(wideTitle)\nA code block and a table, each wider than the screen, scroll inside their own box.\n\n```\nlet result = try await client.send(request, retries: 3, timeout: .seconds(30), headers: [\"X-Trace\": traceID, \"X-Tenant\": tenantID])\n```\n\n| Name | Owner | Last run | Duration | Result | Notes |\n| --- | --- | --- | --- | --- | --- |\n| nightly-integration | platform | 2026-11-30 02:00 | 41m12s | passed | none |\n\nProse around them still wraps. #reference", changed: date(2026, 11, 30, 13, 55))]
}
func sampleNotebooks() -> [Notebook] {
    [Notebook(name: "Projects", notes: sampleNotes()),
     Notebook(name: "Journal", notes: [Note(title: "2026-11-29", text: "# 2026-11-29\nA slow Sunday. Planned the week. #daily", changed: date(2026, 11, 29, 21, 0))]),
     Notebook(name: "Recipes", notes: [])]
}

@MainActor final class Model: ObservableObject {
    @Published var notebooks: [Notebook] = sampleNotebooks()
    @Published var nb = 0
    @Published var query = ""
    @Published var selected: String?
    @Published var library: Library = .all
    @Published var showGraph = false
    @Published var column: Col = .sidebar
    @Published var mode: Mode = .read
    @Published var draft: Draft?
    @Published var sheet: SheetForm?
    @Published var alert: Alert?
    @Published var menu: MenuKind?
    @Published var switcher: String?
    @Published var banner: String?
    @Published var loadFailed = false
    @Published var copied = false
    @Published var sidebarOverlay = false
    @Published var hostDown = false   // the next save fails (the self-test and --keys use it)

    var book: Notebook { notebooks[nb] }
    var notes: [Note] { book.notes }
    var titles: [String] { notes.map(\.title) }
    func note(_ t: String?) -> Note? { t.flatMap { t in notes.first { key($0.title) == key(t) } } }
    var open: Note? { note(selected) }
    func setNotes(_ n: [Note]) { notebooks[nb].notes = n }
    func mutate(_ title: String, _ f: (inout Note) -> Void) { if let i = notes.firstIndex(where: { key($0.title) == key(title) }) { f(&notebooks[nb].notes[i]) } }

    // Library, search
    var tagCounts: [(name: String, count: Int)] {
        var c: [String: Int] = [:]
        for n in notes { for t in tags(of: n.text) { c[t, default: 0] += 1 } }
        return c.map { (name: $0.key, count: $0.value) }.sorted { byTitle($0.name, $1.name) }
    }
    func count(_ l: Library) -> Int { notes.filter { inLibrary($0, l) }.count }
    func inLibrary(_ n: Note, _ l: Library) -> Bool {
        switch l { case .all: true; case .bookmarked: n.bookmarked; case .tag(let t): tags(of: n.text).contains(t) }
    }
    var searching: Bool { !query.trimmingCharacters(in: .whitespaces).isEmpty }
    /// Search: a case-insensitive substring match on title and text, titles first then newest, at most 50, with the matching line.
    func search(_ q: String) -> [(note: Note, snippet: String)] {
        let q = key(String(q.prefix(Limits.query))); if q.isEmpty { return [] }
        var hits: [(Note, String, Bool)] = []
        for n in notes {
            let inTitle = n.title.lowercased().contains(q)
            let heading = "# " + n.title.trimmingCharacters(in: .whitespaces)
            if let l = n.text.components(separatedBy: "\n").first(where: { $0.lowercased().contains(q) && key($0) != key(heading) }) { hits.append((n, clip(plain(l)), inTitle)) }
            else if inTitle { hits.append((n, excerpt(of: n.text), true)) }
        }
        hits.sort { $0.2 != $1.2 ? $0.2 : $0.0.changed > $1.0.changed }
        return hits.prefix(Limits.results).map { (note: $0.0, snippet: $0.1) }
    }
    var visible: [(note: Note, snippet: String?)] {
        if searching { return search(query).map { (note: $0.note, snippet: $0.snippet) } }
        return notes.filter { inLibrary($0, library) || key($0.title) == key(selected ?? "\u{0}") }.sorted(by: listOrder).map { (note: $0, snippet: nil) }   // the open note stays listed until another entry is chosen
    }
    func backlinks(to title: String) -> [(title: String, line: String)] {
        notes.filter { key($0.title) != key(title) }.compactMap { n in
            links(in: n.text).first { key($0.target) == key(title) }.map { (title: n.title, line: plain(line(of: n.text, at: $0.range.location))) }
        }.sorted { byTitle($0.title, $1.title) }
    }
    func exists(_ target: String) -> Bool { note(target) != nil }
    /// How many other notes a rename will touch.
    func renameImpact(_ old: String) -> Int { notes.filter { key($0.title) != key(old) && links(in: $0.text).contains { key($0.target) == key(old) } }.count }
    /// A tag nobody carries any more is not a place to be: fall back to All Notes.
    func normalizeLibrary() { if case .tag(let t) = library, !tagCounts.contains(where: { $0.name == t }) { library = .all } }

    // Leaving a note: its draft is written first, and a failed save keeps you here so typing is not lost.
    @Published var conflict = false
    @Published var orphan: Draft?   // text being written in a note that was deleted somewhere else
    var lastTyped = 0.0
    func type(_ t: String, at time: Double = Date.timeIntervalSinceReferenceDate) {
        guard var d = draft else { return }
        d.text = t; d.state = (t == (open?.text ?? "")) ? .saved : (d.overLimit ? .failed : .edited); draft = d; lastTyped = time
        if d.overLimit { banner = "A note is at most \(Limits.text.formatted()) characters. Shorten it to save." }
        else if !conflict { banner = nil }   // typing again clears a save or limit message
    }
    /// The autosave tick: 0.8 s after the last keystroke, unless a conflict is waiting for the person's choice.
    @discardableResult func idle(at time: Double) -> Bool {
        guard draft?.state == .edited, !conflict, time - lastTyped >= 0.8 else { return false }
        draft?.state = .saving; return flush()
    }
    func resolveConflict(keepMine: Bool) {
        guard conflict else { return }
        conflict = false; banner = nil
        if keepMine { flush() } else if let n = open { draft = Draft(title: n.title, text: n.text) }
    }
    @discardableResult func flush() -> Bool {
        guard var d = draft, d.state != .saved, let n = open else { return true }
        if d.overLimit { banner = "A note is at most \(Limits.text.formatted()) characters. Shorten it to save."; d.state = .failed; draft = d; return false }
        if hostDown { d.state = .failed; draft = d; banner = hostSaveFailed; return false }
        mutate(n.title) { $0.text = d.text; $0.changed = now }
        d.state = .saved; draft = d; banner = nil; conflict = false; normalizeLibrary(); return true
    }
    func leave() -> Bool { orphan == nil && !conflict && flush() }   // a failed save, an unresolved conflict or a note to rescue keeps you here
    func openNote(_ t: String) {
        guard leave(), let n = note(t) else { return }
        banner = nil; conflict = false
        selected = n.title; showGraph = false; column = .detail; sidebarOverlay = false
        if n.text.isEmpty { mode = .write; draft = Draft(title: n.title, text: "") } else { mode = .read; draft = nil }
    }
    func setMode(_ m: Mode) {
        guard let n = open else { return }
        if m == .write { mode = .write; draft = Draft(title: n.title, text: n.text) }
        else if leave() { mode = .read; draft = nil }
    }
    func newNote() {
        guard leave() else { return }
        let t = untitled(titles); setNotes(notes + [Note(title: t, text: "", changed: now)]); query = ""
        library = .all; openNote(t)
    }
    func todaysNote() {
        guard leave() else { return }
        let t = dailyTitle(); if !exists(t) { setNotes(notes + [Note(title: t, text: "", changed: now)]) }
        query = ""; library = .all; openNote(t)
    }
    /// Following a link opens its note, or makes it when it does not exist yet.
    func follow(_ target: String) {
        guard !key(target).isEmpty, leave() else { return }
        if !exists(target) {
            if checkTitle(target, others: []) != nil { banner = "That link’s title can’t be a note’s title, so no note was made."; return }
            setNotes(notes + [Note(title: target, text: "", changed: now)])
        }
        openNote(target)
    }
    func toggleBookmark() { if let n = open { mutate(n.title) { $0.bookmarked.toggle() }; normalizeLibrary() } }
    func tick(_ i: Int) {
        guard let n = open, mode == .read else { return }
        let t = toggleTask(n.text, i)
        if hostDown { banner = hostTaskFailed; return }
        mutate(n.title) { $0.text = t; $0.changed = now }
    }
    func rename(_ old: String, to raw: String) -> Bool {
        let new = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard checkTitle(new, others: titles.filter { key($0) != key(old) }) == nil, !new.isEmpty, leave() else { return false }
        if hostDown { banner = hostRenameFailed; return false }
        for n in notes { mutate(n.title) { $0.text = rewriteLinks($0.text, from: old, to: new) } }   // every note, the note itself included
        mutate(old) { n in
            n.title = new
            var lines = n.text.components(separatedBy: "\n")
            if let i = lines.firstIndex(where: { !$0.trimmingCharacters(in: .whitespaces).isEmpty }), key(lines[i]) == key("# " + old) { lines[i] = "# " + new; n.text = lines.joined(separator: "\n") }
        }
        selected = new; banner = nil; if draft != nil { draft = Draft(title: new, text: open?.text ?? "") }
        return true
    }
    func delete(_ t: String) {
        setNotes(notes.filter { key($0.title) != key(t) }); selected = nil; draft = nil; mode = .read; alert = nil; column = .content; banner = nil; normalizeLibrary()
    }
    func copy(_ text: String) { if pasteboardEnabled { NSPasteboard.general.clearContents(); NSPasteboard.general.setString(text, forType: .string) }; copied = true }

    // Notebooks
    func switchNotebook(_ i: Int) {
        guard i != nb, notebooks.indices.contains(i), leave() else { menu = nil; return }
        banner = nil; nb = i; selected = nil; draft = nil; mode = .read; library = .all; query = ""; showGraph = false; column = .content; menu = nil
    }
    func addNotebook(_ raw: String) -> Bool {
        let n = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !n.isEmpty, checkNotebook(n, others: notebooks.map(\.name)) == nil, leave() else { return false }
        banner = nil; notebooks.append(Notebook(name: n, notes: [])); nb = notebooks.count - 1; selected = nil; draft = nil; library = .all; query = ""; showGraph = false; column = .content
        return true
    }
    func deleteNotebook() {
        guard notebooks.count > 1 else { return }
        banner = nil; notebooks.remove(at: nb); nb = 0; selected = nil; draft = nil; mode = .read; library = .all; query = ""; showGraph = false; alert = nil; column = .content
    }

    // The host changed something (an agent, another window)
    func hostDeleted(_ t: String) {
        let wasOpen = key(selected ?? "") == key(t), stored = open?.title ?? t
        setNotes(notes.filter { key($0.title) != key(t) })
        if wasOpen {
            if let d = draft, d.state != .saved { orphan = d; banner = "“\(stored)” was deleted somewhere else. What you were writing is kept; save it as a new note or discard it." }
            else { banner = "“\(stored)” was deleted somewhere else, so it was closed." }
            selected = nil; draft = nil; mode = .read; column = .content; conflict = false
        }
        normalizeLibrary()
    }
    /// Rescue text from a note that was deleted elsewhere: make the note again (under a free title) and open it.
    func saveOrphan() {
        guard let o = orphan else { return }
        var title = o.title; if exists(title) { title += " (restored)"; var i = 2; while exists(title) { title = "\(o.title) (restored \(i))"; i += 1 } }
        setNotes(notes + [Note(title: title, text: o.text, changed: now)]); orphan = nil; banner = nil; openNote(title)
    }
    func discardOrphan() { orphan = nil; banner = nil }
    /// An open window follows an agent's write: it reloads, unless there are unsaved edits, which it keeps.
    func hostChanged(_ t: String) {
        guard key(selected ?? "") == key(t), let n = open else { return }
        if draft == nil { return }
        if draft?.state == .saved { draft = Draft(title: n.title, text: n.text) }
        else { conflict = true; banner = conflictBanner }
    }

    // The agent surface (designs/001-agent-notes.md)
    func agentNotebook(_ name: String?) -> AgentResult<Int> {
        guard let name, !name.trimmingCharacters(in: .whitespaces).isEmpty else { return .ok(0) }
        if let i = notebooks.firstIndex(where: { key($0.name) == key(name) }) { return .ok(i) }
        return .error("There is no notebook called \(name).")
    }
    func agentList(notebook: String? = nil, tag: String? = nil) -> AgentResult<(notebook: String, notes: [AgentNote], notebooks: [String])> {
        switch agentNotebook(notebook) {
        case .error(let e): return .error(e)
        case .ok(let i):
            let t = tag.map { key($0.hasPrefix("#") ? String($0.dropFirst()) : $0) }.flatMap { $0.isEmpty ? nil : $0 }
            let list = notebooks[i].notes.filter { t == nil || tags(of: $0.text).contains(t!) }.sorted { $0.changed > $1.changed }
                .map { AgentNote(title: $0.title, excerpt: excerpt(of: $0.text), tags: tags(of: $0.text)) }
            return .ok((notebook: notebooks[i].name, notes: list, notebooks: notebooks.map(\.name)))
        }
    }
    func agentRead(title: String, notebook: String? = nil) -> AgentResult<(title: String, notebook: String, body: String, linkedFrom: [String])> {
        switch agentNotebook(notebook) {
        case .error(let e): return .error(e)
        case .ok(let i):
            guard let n = notebooks[i].notes.first(where: { key($0.title) == key(title) }) else { return .error("There is no note called \(title) in \(notebooks[i].name).") }
            let from = notebooks[i].notes.filter { key($0.title) != key(n.title) && links(in: $0.text).contains { key($0.target) == key(n.title) } }.map(\.title).sorted(by: byTitle)
            return .ok((title: n.title, notebook: notebooks[i].name, body: n.text, linkedFrom: from))
        }
    }
    func agentWrite(title: String, body: String, notebook: String? = nil, append: Bool = false) -> AgentResult<(notebook: String, created: Bool)> {
        switch agentNotebook(notebook) {
        case .error(let e): return .error(e)
        case .ok(let i):
            let t = title.trimmingCharacters(in: .whitespacesAndNewlines)
            if t.isEmpty { return .error("A note needs a title.") }
            if let e = checkTitle(t, others: []) { return .error(e) }
            if body.count > Limits.text { return .error("A note is at most \(Limits.text.formatted()) characters.") }
            let name = notebooks[i].name
            if let j = notebooks[i].notes.firstIndex(where: { key($0.title) == key(t) }) {
                let old = notebooks[i].notes[j].text
                let sep = old.isEmpty ? "" : old.hasSuffix("\n\n") ? "" : old.hasSuffix("\n") ? "\n" : "\n\n"
                let text = append ? (body.isEmpty ? old : old + sep + body) : body
                if text.count > Limits.text { return .error("A note is at most \(Limits.text.formatted()) characters.") }
                notebooks[i].notes[j].text = text; notebooks[i].notes[j].changed = now
                if i == nb { hostChanged(t); normalizeLibrary() }
                return .ok((notebook: name, created: false))
            }
            notebooks[i].notes.append(Note(title: t, text: body, changed: now))
            return .ok((notebook: name, created: true))
        }
    }
    func agentSearch(query: String, notebook: String? = nil) -> AgentResult<(notebook: String, notes: [AgentNote])> {
        switch agentNotebook(notebook) {
        case .error(let e): return .error(e)
        case .ok(let i):
            let saved = nb; nb = i; defer { nb = saved }
            return .ok((notebook: notebooks[i].name, notes: search(query).map { AgentNote(title: $0.note.title, excerpt: $0.snippet, tags: tags(of: $0.note.text)) }))
        }
    }

    // Switcher
    var switcherResults: [Note] {
        guard let q = switcher else { return [] }
        let scored = notes.compactMap { n in fuzzy(q, n.title).map { (n, $0) } }
        return scored.sorted { $0.1 != $1.1 ? $0.1 > $1.1 : $0.0.changed > $1.0.changed }.prefix(Limits.switcher).map(\.0)
    }
    /// The last switcher row: make a note of the typed name when none has exactly that title.
    var switcherMake: String? {
        guard let q = switcher?.trimmingCharacters(in: .whitespacesAndNewlines), !q.isEmpty, checkTitle(q, others: []) == nil, !exists(q) else { return nil }
        return q
    }
    @Published var switcherIndex = 0
    enum SwitchRow: Equatable { case note(String), make(String) }
    var switcherRows: [SwitchRow] { switcherResults.map { .note($0.title) } + (switcherMake.map { [SwitchRow.make($0)] } ?? []) }
    func moveSwitcher(_ d: Int) { let n = switcherRows.count; if n > 0 { switcherIndex = min(max(switcherIndex + d, 0), n - 1) } }
    /// Return: open the marked row (or make the typed name).
    func submitSwitcher() {
        let r = switcherRows; guard r.indices.contains(switcherIndex) else { return }
        if case .make(let t) = r[switcherIndex] { commitSwitcher(t, make: true) } else if case .note(let t) = r[switcherIndex] { commitSwitcher(t, make: false) }
    }
    func commitSwitcher(_ t: String, make: Bool) { switcher = nil; switcherIndex = 0; if make { follow(t) } else { openNote(t) } }

    func sheetError(_ f: SheetForm) -> String? {
        switch f.kind {
        case .newNotebook: return checkNotebook(f.text, others: notebooks.map(\.name))
        case .renameNote(let old):
            if draft?.state == .failed { return "Your last change to this note hasn’t saved, so it can’t be renamed yet." }
            if hostDown { return hostRenameFailed }
            return checkTitle(f.text, others: titles.filter { key($0) != key(old) })
        }
    }
    func sheetCanSave(_ f: SheetForm) -> Bool { !f.text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && sheetError(f) == nil }
    func commitSheet() {
        guard let f = sheet, sheetCanSave(f) else { return }
        switch f.kind {
        case .newNotebook: if addNotebook(f.text) { sheet = nil }
        case .renameNote(let old): if rename(old, to: f.text) { sheet = nil }
        }
    }
    func menuItems(_ k: MenuKind) -> [MenuItem] {
        switch k {
        case .notebook:
            notebooks.enumerated().map { i, b in MenuItem(title: b.name, symbol: i == nb ? "checkmark" : "", action: { self.switchNotebook(i) }) } + [
                MenuItem(title: "New Notebook…", symbol: "plus", divider: true, action: { self.sheet = SheetForm(kind: .newNotebook) }),
                MenuItem(title: "Delete “\(book.name)”", symbol: "trash", danger: true, enabled: notebooks.count > 1, action: { self.alert = .deleteNotebook(self.book.name) })]
        case .list:
            [MenuItem(title: "Today’s Note", symbol: "calendar", action: { self.todaysNote() }),
             MenuItem(title: "Go to Note…", symbol: "magnifyingglass", detail: "⌘O", action: { self.switcher = "" })]
        case .note:
            [MenuItem(title: "Rename…", symbol: "pencil", action: { self.sheet = SheetForm(kind: .renameNote(self.selected ?? ""), text: self.selected ?? "") }),
             MenuItem(title: "Copy Markdown", symbol: "doc.on.doc", action: { self.copy(self.open?.text ?? "") }),
             MenuItem(title: "Delete Note", symbol: "trash", danger: true, action: { self.alert = .deleteNote(self.selected ?? "") })]
        }
    }
    func chooseLibrary(_ l: Library) {
        guard leave() else { return }
        banner = nil; library = l; showGraph = false; query = ""; column = .content; sidebarOverlay = false; normalizeLibrary()
        if let n = open, !inLibrary(n, library) { selected = nil; draft = nil; mode = .read }   // the open note is always in the list
    }
    func chooseGraph() { guard leave() else { return }; banner = nil; showGraph = true; library = .all; query = ""; column = .detail; sidebarOverlay = false; draft = nil; mode = .read }   // the open note stays, ringed in the graph

    func apply(script: String) {
        for t in script.split(separator: ",").map(String.init) {
            let k = t.split(separator: ":", maxSplits: 1).first.map(String.init) ?? t
            let v = t.contains(":") ? String(t[t.index(after: t.firstIndex(of: ":")!)...]) : ""
            switch k {
            case "many": setNotes(sampleNotes() + extraNotes())
            case "select": openNote(v)
            case "longcontent": setNotes(sampleNotes() + extraNotes() + longNotes()); notebooks[nb].name = longNotebook; openNote(longTitle)
            case "longcontent-code": setNotes(sampleNotes() + extraNotes() + longNotes()); notebooks[nb].name = longNotebook; openNote(wideTitle)
            case "longsearch": query = longQuery; column = .content
            case "library": chooseLibrary(v == "all" ? .all : v == "bookmarked" ? .bookmarked : .tag(v))
            case "graph": chooseGraph()
            case "notebook": switchNotebook(notebooks.firstIndex { key($0.name) == key(v) } ?? 0)
            case "col": column = v == "sidebar" ? .sidebar : v == "content" ? .content : .detail
            case "search": query = v; column = .content
            case "empty": notebooks = [Notebook(name: "Notebook", notes: [])]; nb = 0; selected = nil
            case "loadfail": loadFailed = true
            case "write": setMode(.write)
            case "write-dirty": setMode(.write); type((open?.text ?? "") + "\n- [ ] Send the invite to [[Glossary]]")
            case "edited": type((draft?.text ?? "") + " x")
            case "saving": type((draft?.text ?? "") + " x"); draft?.state = .saving
            case "hostdown": hostDown = true
            case "savefail": hostDown = true; type((draft?.text ?? "") + "\n- [ ] One more step"); _ = flush()
            case "newnote": newNote()
            case "today": todaysNote()
            case "over-limit": type(String(repeating: "x", count: Limits.text + 1)); _ = flush()
            case "read": setMode(.read)
            case "copied": copied = true
            case "sidebar": sidebarOverlay = true
            case "switcher": switcher = v
            case "newnotebook": sheet = SheetForm(kind: .newNotebook)
            case "newnotebook-error": sheet = SheetForm(kind: .newNotebook, text: "journal")
            case "rename": sheet = SheetForm(kind: .renameNote(selected ?? ""), text: selected ?? "")
            case "rename-error": sheet = SheetForm(kind: .renameNote(selected ?? ""), text: "Launch [plan]")
            case "delete-note": alert = .deleteNote(selected ?? "")
            case "delete-notebook": alert = .deleteNotebook(book.name)
            case "ext-delete": hostDeleted(v)
            case "ext-write": _ = agentWrite(title: selected ?? "", body: "- Added by an agent: confirm the demo date.", append: true)
            case "menu": menu = v == "notebook" ? .notebook : v == "list" ? .list : .note
            case "tick": tick(Int(v) ?? 0)
            case "follow": follow(v)
            case "rename-to": _ = rename(selected ?? "", to: v)
            case "delete-do": delete(v)
            case "agentwrite": _ = agentWrite(title: selected ?? "", body: "- Added by an agent: confirm the demo date.", append: true)
            case "unbookmark": toggleBookmark()
            case "down": moveSwitcher(1)
            default: break
            }
        }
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
    /// Bookmark star: a darker amber than systemYellow, which fails 3:1 on white (the star's filled shape is the other cue).
    static let star = dyn(rgb(0xb25000), rgb(0xff9f0a))
    /// ==highlight== in a note: amber at 30% under the text.
    static let highlight = NSColor(srgbRed: 1, green: 0.8, blue: 0, alpha: 0.3)
    static let bgTertiary = dyn(rgb(0xffffff), rgb(0x2c2c2e))
    /// secondarySystemBackground: the card fill on the primary (white) ground, where the grouped-row white would vanish.
    static let bgSecondary = dyn(rgb(0xf2f2f7), rgb(0x2c2c2e))
    /// The --ios-* tile colours, indexed by tileIndex.
    static let palette: [NSColor] = [
        dyn(rgb(0x5856d6), rgb(0x5e5ce6)), dyn(rgb(0xaf52de), rgb(0xbf5af2)), dyn(rgb(0xff2d55), rgb(0xff375f)),
        dyn(rgb(0xff9500), rgb(0xff9f0a)), dyn(rgb(0x34c759), rgb(0x30d158)), dyn(rgb(0x30b0c7), rgb(0x40c8e0)), dyn(rgb(0xa2845e), rgb(0xac8e68)),
        dyn(rgb(0x00c7be), rgb(0x63e6e2)), dyn(rgb(0x32ade6), rgb(0x64d2ff)),
        dyn(rgb(0x8e8e93), rgb(0x8e8e93))]   // index 9: a note with no tag
    /// Glyph on a tile: white or black, whichever holds the higher contrast (a glyph needs 3:1, COLOR-16).
    static func glyph(on tile: NSColor, _ a: NSAppearance.Name) -> NSColor { contrast(.white, tile, a) >= contrast(.black, tile, a) ? .white : .black }
}
extension Color {
    static let tint = Color(nsColor: Tok.tint), tintFill = Color(nsColor: Tok.tintFill), red = Color(nsColor: Tok.red)
    static let label = Color(nsColor: Tok.label), label2 = Color(nsColor: Tok.label2), label3 = Color(nsColor: Tok.label3)
    static let sep = Color(nsColor: Tok.separator), fill = Color(nsColor: Tok.fill), fill2 = Color(nsColor: Tok.fill2), fill3 = Color(nsColor: Tok.fill3), fill4 = Color(nsColor: Tok.fill4)
    static let elevated = Color(nsColor: Tok.bgElevated), grouped = Color(nsColor: Tok.bgGroupedElevated), groupedRow = Color(nsColor: Tok.bgGroupedElevated2), secondaryBg = Color(nsColor: Tok.bgSecondary)
}
/// True inside the note pane, which sits on the primary ground (white) instead of the grouped grey: cards there use the secondary fill.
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
            bar(lead)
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
        }.frame(height: 50)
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
            if renderMode { Text(text.isEmpty ? "Search" : text).font(T.body).foregroundStyle(text.isEmpty ? Color.label2 : Color.label).lineLimit(1).truncationMode(.head); Spacer(minLength: 0) }
            else { TextField("Search", text: $text).textFieldStyle(.plain).font(T.body).accessibilityLabel("Search notes") }
            if !text.isEmpty {
                Button { text = "" } label: { Image(systemName: "xmark.circle.fill").frame(width: 44, height: 44).contentShape(Rectangle()) }
                    .buttonStyle(.plain).foregroundStyle(Color.label2).padding(.vertical, -4).accessibilityLabel("Clear search")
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
    var text: String; var notice = false; var actions: [(String, () -> Void)] = []
    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack(alignment: .top, spacing: 10) {
                Image(systemName: notice ? "info.circle.fill" : "exclamationmark.triangle.fill").foregroundStyle(notice ? Color.tint : Color.red).accessibilityHidden(true)
                Text(text).font(T.sub).foregroundStyle(Color.label).fixedSize(horizontal: false, vertical: true)
                Spacer(minLength: 0)
            }
            if !actions.isEmpty {
                HStack(spacing: 0) {
                    ForEach(Array(actions.enumerated()), id: \.offset) { _, a in
                        Button(action: a.1) { Text(a.0).font(T.bodyBold).foregroundStyle(Color.tint).frame(minHeight: 44).padding(.trailing, 20).contentShape(Rectangle()) }.buttonStyle(.plain)
                    }
                    Spacer(minLength: 0)
                }.padding(.leading, 28)
            }
        }.padding(.horizontal, 14).padding(.top, 14).padding(.bottom, actions.isEmpty ? 14 : 2).background(onPrimary ? Color.secondaryBg : Color.groupedRow, in: RoundedRectangle(cornerRadius: 14)).overlay(RoundedRectangle(cornerRadius: 14).stroke(Color.sep, lineWidth: 0.5))
        .accessibilityElement(children: actions.isEmpty ? .combine : .contain).accessibilityLabel("\(notice ? "Notice" : "Error"): \(text)")
    }
}
/// Where a row of chips goes in a container: a chip wider than the container is cut to it, chips wrap onto further rows
/// (NFR, decision 012). Pure, so the self-test can check it at any width.
func flowPlacement(widths: [CGFloat], container: CGFloat, spacing: CGFloat = 8) -> (cells: [(x: CGFloat, row: Int, w: CGFloat)], rows: Int, width: CGFloat) {
    var x: CGFloat = 0, row = 0, widest: CGFloat = 0, cells: [(x: CGFloat, row: Int, w: CGFloat)] = []
    for raw in widths {
        let w = min(raw, container)
        if x > 0, x + w > container { x = 0; row += 1 }
        cells.append((x, row, w)); widest = max(widest, x + w); x += w + spacing
    }
    return (cells, widths.isEmpty ? 0 : row + 1, widest)
}
/// Chips that wrap onto further lines; a chip too long for the line is cut to it.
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
struct Toast: View {
    var text: String
    var body: some View {
        Label(text, systemImage: "checkmark.circle.fill").font(T.sub).foregroundStyle(Color.label).padding(.horizontal, 16).frame(height: 44)
            .background(Color(nsColor: Tok.bgTertiary), in: RoundedRectangle(cornerRadius: 14)).overlay(RoundedRectangle(cornerRadius: 14).stroke(Color.sep, lineWidth: 0.5)).compositingGroup()
            .shadow(color: .black.opacity(0.2), radius: 12, y: 4)
    }
}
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
        .frame(width: 270).background(Color(nsColor: Tok.bgTertiary), in: RoundedRectangle(cornerRadius: 14)).shadow(color: .black.opacity(0.2), radius: 20, y: 10)
        .accessibilityElement(children: .contain).accessibilityAddTraits(.isModal)
    }
}
// MARK: - Notebooks building blocks

extension Color { static let star = Color(nsColor: Tok.star) }

/// A stable coloured tile with a glyph: a 29 pt icon tile on an --ios-* colour (COLOR-16 picks the glyph colour by contrast).
func tileGlyphNS(_ i: Int) -> NSColor { dyn(Tok.glyph(on: Tok.palette[i], .aqua), Tok.glyph(on: Tok.palette[i], .darkAqua)) }
struct IconTile: View {
    var index: Int; var symbol = "doc.text.fill"; var size: CGFloat = 29
    var body: some View {
        RoundedRectangle(cornerRadius: 6).fill(Color(nsColor: Tok.palette[index])).frame(width: size, height: size)
            .overlay(Image(systemName: symbol).font(.system(size: size * 0.48, weight: .semibold)).foregroundStyle(Color(nsColor: tileGlyphNS(index))))
            .accessibilityHidden(true)
    }
}
func tile(for n: Note) -> (Int, String) { (tileIndex(tags(of: n.text).first), isDaily(n.title) ? "calendar" : "doc.text.fill") }

struct MenuItem { var title: String; var symbol: String; var detail: String? = nil; var divider = false; var danger = false; var enabled = true; var action: () -> Void }
/// A pull-down menu: leading text, trailing glyph, destructive last and red, a divider before a new group (MENU rules).
struct PullDown: View {
    var items: [MenuItem]; var dismiss: () -> Void; var width: CGFloat = 250
    var body: some View {
        VStack(spacing: 0) {
            ForEach(Array(items.enumerated()), id: \.offset) { i, it in
                if it.divider { Rectangle().fill(Color.fill3).frame(height: 6) }
                Button { dismiss(); if it.enabled { it.action() } } label: {
                    HStack(spacing: 8) {
                        Text(it.title).font(T.body).lineLimit(1).truncationMode(.middle); Spacer(minLength: 8)
                        if let d = it.detail { Text(d).font(T.sub).foregroundStyle(Color.label2) }
                        Image(systemName: it.symbol.isEmpty ? "circle" : it.symbol).font(.system(size: 17)).opacity(it.symbol.isEmpty ? 0 : 1)
                    }
                    .foregroundStyle(!it.enabled ? Color.label3 : it.danger ? Color.red : Color.label).padding(.horizontal, 16).frame(minHeight: 44).contentShape(Rectangle())
                }.buttonStyle(.plain).disabled(!it.enabled).accessibilityLabel(it.title)
                if i < items.count - 1, !items[i + 1].divider { Rectangle().fill(Color.sep).frame(height: 0.5) }
            }
        }
        .frame(width: width).background(Color(nsColor: Tok.bgTertiary), in: RoundedRectangle(cornerRadius: 14)).clipShape(RoundedRectangle(cornerRadius: 14)).compositingGroup()
        .shadow(color: .black.opacity(0.2), radius: 20, y: 10)
        .overlay(RoundedRectangle(cornerRadius: 14).stroke(Color.sep, lineWidth: 0.5))
    }
}

/// Reading view text: Markdown marks, plus [[links]] (tint; fainter and dotted when the note does not exist yet),
/// #tags (tint) and ==highlight==, built as one attributed string so links are tappable.
let inlineRE = try! NSRegularExpression(pattern: "\\[\\[([^\\[\\]|#^]+?)(?:#([^\\[\\]|]*))?(?:\\|([^\\[\\]]*))?\\]\\]|(?:^|(?<=[\\s(]))#([\\p{L}\\p{N}_/-]+)|==([^=\\n]+)==", options: .anchorsMatchLines)
func richText(_ s: String, exists: (String) -> Bool) -> AttributedString {
    var out = AttributedString(); let ns = s as NSString; var pos = 0
    func md(_ p: String) -> AttributedString { (try? AttributedString(markdown: p, options: .init(interpretedSyntax: .inlineOnlyPreservingWhitespace))) ?? AttributedString(p) }
    func url(_ kind: String, _ v: String) -> URL? { URL(string: "nb://\(kind)/" + (v.addingPercentEncoding(withAllowedCharacters: .alphanumerics) ?? v)) }
    for m in inlineRE.matches(in: masked(s), range: NSRange(location: 0, length: ns.length)) {
        if m.range.location < pos { continue }
        if m.range(at: 4).location != NSNotFound, ns.substring(with: m.range(at: 4)).allSatisfy({ $0.isNumber }) { continue }   // #42 is not a tag
        if m.range.location > pos { out += md(ns.substring(with: NSRange(location: pos, length: m.range.location - pos))) }
        func g(_ i: Int) -> String? { m.range(at: i).location == NSNotFound ? nil : ns.substring(with: m.range(at: i)) }
        if let target = g(1)?.trimmingCharacters(in: .whitespaces) {
            var a = AttributedString(g(3) ?? target); a.link = url("note", target)
            if exists(target) { a.foregroundColor = Color.tint } else { a.foregroundColor = Color.label2; a.underlineStyle = Text.LineStyle(pattern: .dot) }
            out += a
        } else if let tag = g(4) {
            var a = AttributedString("#" + tag); a.link = url("tag", tag.lowercased()); a.foregroundColor = Color.tint; out += a
        } else if let h = g(5) {
            var a = md(h); a.backgroundColor = Color(nsColor: Tok.highlight); out += a
        }
        pos = m.range.location + m.range.length
    }
    if pos < ns.length { out += md(ns.substring(from: pos)) }
    return out
}

struct MarkdownView: View {
    var text: String
    var exists: (String) -> Bool = { _ in true }
    var follow: (String) -> Void = { _ in }
    var tag: (String) -> Void = { _ in }
    var tick: ((Int) -> Void)? = nil
    func inline(_ s: String) -> Text { Text(richText(s, exists: exists)) }
    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            ForEach(Array(blocks(of: text).enumerated()), id: \.offset) { _, b in
                switch b {
                case .heading(let l, let s):
                    inline(s).font(l == 1 ? Font.system(size: 22, weight: .bold) : l == 2 ? T.title3 : T.headline).foregroundStyle(Color.label).padding(.top, l == 1 ? 0 : 6).accessibilityAddTraits(.isHeader)
                case .paragraph(let s): inline(s).font(T.body).foregroundStyle(Color.label).fixedSize(horizontal: false, vertical: true)
                case .list(let items):
                    VStack(alignment: .leading, spacing: 0) {
                        ForEach(Array(items.enumerated()), id: \.offset) { _, i in
                            HStack(alignment: .firstTextBaseline, spacing: 8) {
                                if let done = i.task {
                                    Button { if let ti = i.taskIndex { tick?(ti) } } label: {
                                        Image(systemName: done ? "checkmark.circle.fill" : "circle").font(.system(size: 20)).foregroundStyle(done ? Color.tint : Color.label2).frame(width: 44, height: 44).contentShape(Rectangle())
                                    }.buttonStyle(.plain).accessibilityLabel(done ? "Done: \(plain(i.text))" : "Not done: \(plain(i.text))").accessibilityHint("Toggles this task")
                                } else { Text(i.ordered.map { "\($0)." } ?? "•").font(T.body).foregroundStyle(Color.label2).frame(minWidth: 18, alignment: .trailing) }
                                inline(i.text).font(T.body).foregroundStyle(i.task == true ? Color.label2 : Color.label).strikethrough(i.task == true).fixedSize(horizontal: false, vertical: true)
                            }.padding(.leading, CGFloat(i.depth) * 22).padding(.vertical, i.task == nil ? 3 : 0)
                        }
                    }
                case .quote(let s):
                    HStack(spacing: 12) {
                        Rectangle().fill(Color.tint).frame(width: 3)
                        inline(s).font(T.body).foregroundStyle(Color.label).fixedSize(horizontal: false, vertical: true)
                    }.fixedSize(horizontal: false, vertical: true)
                case .code(let s): ScrollBox(text: s)
                case .table(let s): ScrollBox(text: s)
                case .rule: Rectangle().fill(Color.sep).frame(height: 0.5).padding(.vertical, 4)
                }
            }
        }.frame(maxWidth: 640, alignment: .leading)   // a readable measure (TYPE-36)
        .environment(\.openURL, OpenURLAction { u in
            guard u.scheme == "nb", let kind = u.host else { return .systemAction }
            let v = (u.path.dropFirst()).removingPercentEncoding ?? String(u.path.dropFirst())
            if kind == "note" { follow(v) } else if kind == "tag" { tag(v) }
            return .handled
        })
    }
}

/// A code block or table: it keeps its lines and scrolls sideways inside its own box, so a wide line never widens the page
/// (decision 012). ImageRenderer cannot draw a ScrollView, so the render shows the box clipped at its edge with a scroll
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
                ScrollView(.horizontal) { t.textSelection(.enabled).padding(.bottom, 4) }
            }
        }
        .padding(12).frame(maxWidth: .infinity, alignment: .leading).background(Color.fill4, in: RoundedRectangle(cornerRadius: 8))
        .accessibilityElement(children: .combine).accessibilityLabel("Scrolls sideways: \(text.components(separatedBy: "\n").first ?? "")")
    }
}

// MARK: - Columns

/// The sidebar: a notebook switcher, the Library and the tags in use, each with a count (NAV-05, TYPE-13).
struct SidebarColumn: View {
    @ObservedObject var m: Model
    var collapsed: Bool
    func row(_ symbol: String, _ title: String, _ count: Int?, on: Bool, label: String, action: @escaping () -> Void, tile: Int? = nil) -> some View {
        let on = !collapsed && on
        return Button(action: action) {
            HStack(spacing: 10) {
                if let t = tile { IconTile(index: t, symbol: symbol) } else { Image(systemName: symbol).font(.system(size: 17)).frame(width: 24).foregroundStyle(on ? Color.white : Color.tint) }
                Text(title).font(T.body).foregroundStyle(on ? Color.white : Color.label).lineLimit(1).truncationMode(.tail)
                Spacer(minLength: 4)
                if let c = count { Text("\(c)").font(T.body).monospacedDigit().foregroundStyle(on ? Color.white : Color.label2) }
                if collapsed { Image(systemName: "chevron.right").font(.system(size: 13, weight: .semibold)).foregroundStyle(Color.label3) }
            }
            .padding(.horizontal, 12).frame(minHeight: 44).contentShape(Rectangle())
            .background(on ? Color.tintFill : Color.clear, in: RoundedRectangle(cornerRadius: 10))
        }.buttonStyle(.plain).accessibilityElement(children: .ignore).accessibilityLabel(label)
        .accessibilityAddTraits(on ? [.isButton, .isSelected] : .isButton)
    }
    func header(_ t: String) -> some View { Text(t).font(T.headline).foregroundStyle(Color.label).padding(.horizontal, 24).padding(.top, 22).padding(.bottom, 4).accessibilityAddTraits(.isHeader) }
    var body: some View {
        VStack(spacing: 0) {
            NavBar(title: "")
            Text("Notebooks").font(T.largeTitle).foregroundStyle(Color.label).frame(maxWidth: .infinity, alignment: .leading).padding(.horizontal, 24).padding(.bottom, 4).accessibilityAddTraits(.isHeader)
            if m.loadFailed {
                if collapsed { EmptyState(symbol: "exclamationmark.triangle", title: "Notes Didn’t Load", message: "VOS didn’t answer. Try again in a moment.", action: ("Try Again", { m.loadFailed = false })) }
                else { Color.clear.frame(maxHeight: .infinity) }
            } else {
                Scroller {
                    VStack(alignment: .leading, spacing: 0) {
                        header("Notebook")
                        Button { m.menu = m.menu == .notebook ? nil : .notebook } label: {
                            HStack(spacing: 12) {
                                IconTile(index: 7, symbol: "books.vertical.fill")
                                VStack(alignment: .leading, spacing: 1) {
                                    Text(m.book.name).font(T.body).foregroundStyle(Color.label).lineLimit(1)
                                    Text("\(m.notes.count) note\(m.notes.count == 1 ? "" : "s")").font(T.foot).foregroundStyle(Color.label2)
                                }
                                Spacer(minLength: 4)
                                Image(systemName: "chevron.up.chevron.down").font(.system(size: 13, weight: .semibold)).foregroundStyle(Color.label3)
                            }.padding(.horizontal, 12).frame(minHeight: 52).background(Color.groupedRow, in: RoundedRectangle(cornerRadius: 10)).contentShape(Rectangle())
                        }.buttonStyle(.plain).padding(.horizontal, 12).padding(.top, 4)
                            .accessibilityElement(children: .ignore).accessibilityLabel("Notebook: \(m.book.name), \(m.notes.count) notes. Choose another notebook").accessibilityAddTraits(.isButton)
                        header("Library")
                        VStack(spacing: 2) {
                            row("note.text", "All Notes", m.count(.all), on: m.library == .all && !m.showGraph, label: "All Notes, \(m.count(.all))", action: { m.chooseLibrary(.all) })
                            row("calendar", "Today’s Note", nil, on: false, label: "Today’s Note, opens or makes the note for today", action: { m.todaysNote() })
                            row("star.fill", "Bookmarked", m.count(.bookmarked), on: m.library == .bookmarked && !m.showGraph, label: "Bookmarked, \(m.count(.bookmarked))", action: { m.chooseLibrary(.bookmarked) })
                            row("point.3.connected.trianglepath.dotted", "Graph", nil, on: m.showGraph, label: "Graph of links", action: { m.chooseGraph() })
                        }.padding(.horizontal, 12)
                        if !m.tagCounts.isEmpty {
                            header("Tags")
                            VStack(spacing: 2) {
                                ForEach(m.tagCounts, id: \.name) { t in
                                    row("number", t.name, t.count, on: m.library == .tag(t.name) && !m.showGraph, label: "Tag \(t.name), \(t.count) note\(t.count == 1 ? "" : "s")", action: { m.chooseLibrary(.tag(t.name)) }, tile: tileIndex(t.name))
                                }
                            }.padding(.horizontal, 12)
                        }
                    }.padding(.bottom, 12)
                }
            }
        }.background(Color.grouped)
        .overlay(alignment: .topLeading) {
            if m.menu == .notebook { PullDown(items: m.menuItems(.notebook), dismiss: { m.menu = nil }, width: 250).padding(.top, 204).padding(.leading, 12) }
        }
    }
}

/// The notes list: rich rows (tile, title, time, excerpt or matching line, tags); the open note highlighted.
struct ListColumn: View {
    @ObservedObject var m: Model
    var collapsed: Bool
    var sidebarButton = false
    func noteRow(_ n: Note, snippet: String?, last: Bool) -> some View {
        let on = !collapsed && m.selected.map { key($0) == key(n.title) } == true
        let (ti, glyph) = tile(for: n), tg = tags(of: n.text), ex = snippet ?? excerpt(of: n.text)
        return VStack(spacing: 0) {
            Button { m.openNote(n.title) } label: {
                HStack(alignment: .top, spacing: 12) {
                    IconTile(index: ti, symbol: glyph).padding(.top, 2)
                    VStack(alignment: .leading, spacing: 2) {
                        HStack(alignment: .firstTextBaseline, spacing: 6) {
                            Text(n.title).font(T.body).foregroundStyle(on ? Color.white : Color.label).lineLimit(1).truncationMode(.tail)
                            if n.bookmarked { Image(systemName: "star.fill").font(.system(size: 13)).foregroundStyle(on ? Color.white : Color.star) }
                        }
                        if !ex.isEmpty { Text(ex).font(T.sub).foregroundStyle(on ? Color.white : Color.label2).lineLimit(2).fixedSize(horizontal: false, vertical: true) }
                        Text(([stamp(n.changed)] + tg.map { "#\($0)" }).joined(separator: " · ")).font(T.foot).foregroundStyle(on ? Color.white : Color.label2).lineLimit(1)
                    }.frame(maxWidth: .infinity, alignment: .leading)
                    if collapsed { Image(systemName: "chevron.right").font(.system(size: 13, weight: .semibold)).foregroundStyle(Color.label3).padding(.top, 4) }
                }.frame(maxWidth: .infinity, alignment: .leading).padding(.horizontal, 16).padding(.vertical, 10).frame(minHeight: 44, alignment: .top).contentShape(Rectangle()).background(on ? Color.tintFill : Color.clear)
            }.buttonStyle(.plain)
            if !last { Hairline(inset: 57) }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("\(n.title), \(n.bookmarked ? "bookmarked, " : "")changed \(stamp(n.changed))\(ex.isEmpty ? "" : ", \(ex)")\(tg.isEmpty ? "" : ", tags \(tg.joined(separator: ", "))")")
        .accessibilityAddTraits(on ? [.isButton, .isSelected] : .isButton)
    }
    var title: String { m.searching ? "Search" : m.library.title }
    var body: some View {
        let vis = m.visible
        VStack(spacing: 0) {
            NavBar(title: title,
                   leading: collapsed ? [BarItem(title: "‹ Notebooks", label: "Notebooks", action: { m.column = .sidebar })] : sidebarButton ? [BarItem(symbol: "sidebar.leading", label: "Show Library", action: { m.sidebarOverlay = true })] : [],
                   trailing: m.loadFailed ? [] : [BarItem(symbol: "ellipsis.circle", label: "More", action: { m.menu = m.menu == .list ? nil : .list }),
                                                  BarItem(symbol: "square.and.pencil", label: "New Note", shortcut: ("n", .command), action: { m.sidebarOverlay = false; m.newNote() })])
            if m.loadFailed {
                EmptyState(symbol: "exclamationmark.triangle", title: "Notes Didn’t Load", message: "VOS didn’t answer. Try again in a moment.", action: ("Try Again", { m.loadFailed = false }))
            } else if m.notes.isEmpty {
                EmptyState(symbol: "note.text", title: "No Notes", message: "A note is Markdown. Link notes with [[double brackets]] and tag them with #tags.", action: ("New Note", { m.newNote() }))
            } else {
                if collapsed, m.selected == nil, let b = m.banner { Banner(text: b, notice: true, actions: m.orphan == nil ? [] : [("Save as New Note", { m.saveOrphan() }), ("Discard", { m.discardOrphan() })]).padding(.horizontal, 16).padding(.bottom, 8) }
                SearchField(text: $m.query).padding(.horizontal, 16).padding(.bottom, 8)
                if vis.isEmpty {
                    if m.searching { EmptyState(symbol: "magnifyingglass", title: "Nothing Found", message: "No note in “\(m.book.name)” has “\(m.query)” in it.") }
                    else { EmptyState(symbol: m.library == .bookmarked ? "star" : "number", title: "No Notes Here", message: m.library == .bookmarked ? "Bookmark a note to keep it at the top." : "No note carries this tag.") }
                } else {
                    Scroller {
                        VStack(alignment: .leading, spacing: 8) {
                            Text("\(vis.count) note\(vis.count == 1 ? "" : "s")\(m.searching ? " in “\(m.book.name)”" : "")").font(T.foot).foregroundStyle(Color.label2).padding(.horizontal, 16)
                            VStack(spacing: 0) { ForEach(Array(vis.enumerated()), id: \.element.note.title) { i, v in noteRow(v.note, snippet: v.snippet, last: i == vis.count - 1) } }
                                .background(Color.groupedRow).clipShape(RoundedRectangle(cornerRadius: 10))
                        }.padding(.horizontal, 16).padding(.bottom, 24)
                    }
                }
            }
        }.background(Color.grouped)
        .overlay(alignment: .topTrailing) { if m.menu == .list { PullDown(items: m.menuItems(.list), dismiss: { m.menu = nil }).padding(.top, 50).padding(.trailing, 12) } }
    }
}

/// The links of a notebook as dots and lines. A dot opens its note; the open note is ringed.
struct GraphView: View {
    @ObservedObject var m: Model
    var body: some View {
        let g = graph(of: m.notes)
        VStack(alignment: .leading, spacing: 8) {
            Text("\(g.titles.count) note\(g.titles.count == 1 ? "" : "s") · \(g.edges.count) link\(g.edges.count == 1 ? "" : "s")").font(T.foot).foregroundStyle(Color.label2).padding(.horizontal, 16)
            GeometryReader { geo in
                let pad: CGFloat = 52, w = geo.size.width - pad * 2, h = geo.size.height - pad * 2
                let pt: (Int) -> CGPoint = { i in CGPoint(x: pad + g.pos[i].x * w, y: pad + g.pos[i].y * h) }
                ZStack {
                    ForEach(Array(g.edges.enumerated()), id: \.offset) { _, e in
                        Path { p in p.move(to: pt(e.0)); p.addLine(to: pt(e.1)) }.stroke(Color.label2, lineWidth: 1)
                    }
                    ForEach(Array(g.titles.enumerated()), id: \.offset) { i, t in
                        let note = m.note(t)!; let on = m.selected.map { key($0) == key(t) } == true; let (ti, _) = tile(for: note)
                        Button { m.openNote(t) } label: {
                            VStack(spacing: 2) {
                                Circle().fill(Color(nsColor: Tok.palette[ti])).frame(width: 16, height: 16).overlay(Circle().stroke(Color.label2, lineWidth: 1.5))
                                    .overlay(Circle().stroke(on ? Color.label : Color.clear, lineWidth: 2).frame(width: 24, height: 24))
                                Text(t).font(T.foot).foregroundStyle(Color.label).lineLimit(1).frame(maxWidth: 96)
                                    .padding(.horizontal, 4).background(Color.groupedRow.opacity(0.85), in: RoundedRectangle(cornerRadius: 4))
                            }.frame(minWidth: 44, minHeight: 44).contentShape(Rectangle())
                        }.buttonStyle(.plain).position(pt(i)).accessibilityLabel("\(t), \(m.backlinks(to: t).count) note\(m.backlinks(to: t).count == 1 ? "" : "s") link here").accessibilityAddTraits(on ? [.isButton, .isSelected] : .isButton)
                    }
                }
            }.background(Color.groupedRow, in: RoundedRectangle(cornerRadius: 10)).padding(.horizontal, 16).padding(.bottom, 16)
        }
    }
}

struct StatusBar: View {
    var d: Draft
    var label: String { switch d.state { case .saved: "Saved"; case .edited: "Edited"; case .saving: "Saving…"; case .failed: d.overLimit ? "Not saved" : "Couldn’t save" } }
    var symbol: String { switch d.state { case .saved: "checkmark.circle"; case .edited: "pencil"; case .saving: "arrow.triangle.2.circlepath"; case .failed: "exclamationmark.triangle.fill" } }
    var body: some View {
        let lines = d.text.isEmpty ? 0 : d.text.split(separator: "\n", omittingEmptySubsequences: false).count
        HStack(spacing: 6) {
            Image(systemName: symbol).accessibilityHidden(true)
            Text(label).font(T.foot)
            Spacer()
            Text(d.overLimit ? "\(d.text.count.formatted()) of \(Limits.text.formatted())" : "\(lines) line\(lines == 1 ? "" : "s") · \(d.text.count.formatted()) characters").font(T.foot).monospacedDigit().lineLimit(1).truncationMode(.head)
        }.foregroundStyle(d.state == .failed ? Color.red : Color.label2).padding(.horizontal, 16).frame(height: 36)
        .accessibilityElement(children: .combine).accessibilityLabel("\(label). \(d.text.count) characters")
    }
}

/// The note: Read and Write, the title, when it changed and its tags, the text, and what links here.
struct DetailColumn: View {
    @ObservedObject var m: Model
    var collapsed: Bool
    @State var saveItem: DispatchWorkItem? = nil
    /// The graph is a card on the grouped ground; every other state of the pane (a note, empty, failed) is on the primary ground.
    var graphGround: Bool { m.showGraph && !m.loadFailed }
    func scheduleSave() {
        guard !renderMode else { return }
        saveItem?.cancel()
        let w = DispatchWorkItem { m.idle(at: Date.timeIntervalSinceReferenceDate) }
        saveItem = w; DispatchQueue.main.asyncAfter(deadline: .now() + 0.8, execute: w)
    }
    var body: some View {
        VStack(spacing: 0) {
            if m.loadFailed { Color.clear.frame(maxHeight: .infinity) }
            else if m.showGraph {
                NavBar(title: "Graph", leading: collapsed ? [BarItem(title: "‹ Notebooks", label: "Notebooks", action: { m.column = .sidebar })] : [])
                if m.notes.isEmpty { EmptyState(symbol: "point.3.connected.trianglepath.dotted", title: "No Notes", message: "A note is a dot here, and a link between notes a line.") }
                else { GraphView(m: m) }
            } else if let n = m.open { content(n) }
            else {
                NavBar(title: "", leading: collapsed ? [BarItem(title: "‹ \(m.library.title)", label: "Back", action: { m.column = .content })] : [])
                if let b = m.banner { Banner(text: b, notice: true, actions: m.orphan == nil ? [] : [("Save as New Note", { m.saveOrphan() }), ("Discard", { m.discardOrphan() })]).padding(.horizontal, 16).padding(.bottom, 8) }
                if m.notes.isEmpty { Color.clear.frame(maxHeight: .infinity) }
                else { EmptyState(symbol: "note.text", title: "No Note Open", message: "Pick a note, or start one with New Note.") }
            }
        }
        .environment(\.onPrimary, !graphGround)
        .background(graphGround ? Color.grouped : Color.elevated)
        .overlay(alignment: .bottom) {
            if m.copied { Toast(text: "Copied").padding(.bottom, 56).onAppear { if !renderMode { AccessibilityNotification.Announcement("Copied").post(); DispatchQueue.main.asyncAfter(deadline: .now() + 1.6) { m.copied = false } } } }
        }
        .overlay(alignment: .topTrailing) { if m.menu == .note { PullDown(items: m.menuItems(.note), dismiss: { m.menu = nil }).padding(.top, 50).padding(.trailing, 12) } }
    }
    func content(_ n: Note) -> some View {
        let writing = m.mode == .write
        let tg = tags(of: writing ? (m.draft?.text ?? n.text) : n.text)
        let back: [BarItem] = collapsed ? [BarItem(title: "‹ \(m.library.title)", label: "Back", action: { m.setMode(.read); if m.draft == nil || m.draft?.state != .failed { m.column = .content } })] : []
        return VStack(spacing: 0) {
            NavBar(title: "", leading: back,
                   trailing: [BarItem(symbol: n.bookmarked ? "star.fill" : "star", label: n.bookmarked ? "Remove Bookmark" : "Bookmark", action: { m.toggleBookmark() }),
                              BarItem(symbol: "ellipsis.circle", label: "More", action: { m.menu = m.menu == .note ? nil : .note })], titleMiddleTruncated: true)
            if let b = m.banner {
                Banner(text: b, notice: m.conflict, actions: m.conflict ? [("Keep Mine", { m.resolveConflict(keepMine: true) }), ("Use Theirs", { m.resolveConflict(keepMine: false) })] : [])
                    .padding(.horizontal, 16).padding(.bottom, 8)
            }
            Segmented(options: ["Read", "Write"], selection: Binding(get: { writing ? 1 : 0 }, set: { m.setMode($0 == 1 ? .write : .read) }), label: "Read or write")
                .padding(.horizontal, 16).padding(.bottom, 8)
                .background { Button("", action: { m.setMode(writing ? .read : .write) }).keyboardShortcut("e", modifiers: .command).opacity(0).frame(width: 0, height: 0) }
            if writing {
                Text(n.title).font(Font.system(size: 28, weight: .bold)).foregroundStyle(Color.label).lineLimit(2).truncationMode(.tail).accessibilityAddTraits(.isHeader)
                    .padding(.horizontal, 16).padding(.bottom, 8).frame(maxWidth: .infinity, alignment: .leading)
                Divider()
                let text = m.draft?.text ?? ""
                if renderMode {
                    ZStack(alignment: .topLeading) {
                        Text(text.isEmpty ? "Write in Markdown. [[Another note]] links to it, #tag tags this one." : text).font(T.mono).foregroundStyle(text.isEmpty ? Color.label2 : Color.label)
                            .frame(maxWidth: .infinity, alignment: .topLeading).padding(16)
                    }.frame(maxHeight: .infinity, alignment: .top).clipped().background(Color.elevated)
                } else {
                    TextEditor(text: Binding(get: { m.draft?.text ?? "" }, set: { m.type($0); scheduleSave() })).font(T.mono).scrollContentBackground(.hidden)
                        .padding(.horizontal, 11).padding(.vertical, 4).background(Color.elevated).accessibilityLabel("Text of \(n.title)")
                        .overlay(alignment: .topLeading) {
                            if text.isEmpty { Text("Write in Markdown. [[Another note]] links to it, #tag tags this one.").font(T.mono).foregroundStyle(Color.label2).padding(16).allowsHitTesting(false) }
                        }
                }
                Divider()
                if let d = m.draft { StatusBar(d: d).background(Color.elevated) }
            } else {
                Scroller {
                    VStack(alignment: .leading, spacing: 24) {
                        VStack(alignment: .leading, spacing: 8) {
                            Text(n.title).font(Font.system(size: 28, weight: .bold)).foregroundStyle(Color.label).fixedSize(horizontal: false, vertical: true).accessibilityAddTraits(.isHeader)
                            Text("Changed \(stamp(n.changed).lowercased() == "yesterday" ? "yesterday" : stamp(n.changed))").font(T.foot).foregroundStyle(Color.label2)
                            if !tg.isEmpty { FlowLayout { ForEach(tg, id: \.self) { t in Button { m.chooseLibrary(.tag(t)) } label: { Chip(text: "#\(t)").padding(.vertical, 10).contentShape(Rectangle()) }.buttonStyle(.plain).padding(.vertical, -10).accessibilityLabel("Tag \(t)") } } }
                        }
                        if n.text.isEmpty {
                            EmptyState(symbol: "square.and.pencil", title: "Nothing Written", message: "Choose Write to start the note.").frame(height: 200)
                        } else {
                            MarkdownView(text: withoutTitleHeading(n.text, title: n.title), exists: { m.exists($0) }, follow: { m.follow($0) }, tag: { m.chooseLibrary(.tag($0)) }, tick: { m.tick($0) })
                        }
                        let back = m.backlinks(to: n.title)
                        Section_(header: "Linked from", footer: back.isEmpty ? "No other note links here yet. Write [[\(n.title)]] in another note to link it." : nil) {
                            ForEach(Array(back.enumerated()), id: \.offset) { i, b in
                                Row(symbol: "arrow.turn.down.left", title: b.title, subtitle: b.line, chevron: true, last: i == back.count - 1, action: { m.openNote(b.title) })
                            }
                        }
                    }.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 24).frame(maxWidth: .infinity, alignment: .leading)
                }
            }
        }
    }
}

// MARK: - Overlays: sheets, switcher, alert

struct SheetView: View {
    @ObservedObject var m: Model
    @State var form: SheetForm
    init(m: Model, form: SheetForm) { self.m = m; _form = State(initialValue: form) }
    var body: some View {
        let err = m.sheetError(form)
        let footer: String = err ?? { switch form.kind {
            case .newNotebook: return "A notebook holds notes that link to each other."
            case .renameNote(let old): let n = m.renameImpact(old)
                return n == 0 ? "No other note links here." : "Links to it in \(n) other note\(n == 1 ? "" : "s") will change too." } }()
        VStack(spacing: 0) {
            NavBar(title: form.title, leading: [BarItem(title: "Cancel", label: "Cancel", shortcut: (.escape, []), action: { m.sheet = nil })],
                   trailing: [BarItem(title: form.confirm, label: form.confirm, confirm: true, enabled: m.sheetCanSave(form), shortcut: (.return, []), action: { m.sheet = form; m.commitSheet() })])
            VStack(alignment: .leading, spacing: 24) {
                Section_(footer: footer, footerError: err != nil) {
                    HStack(spacing: 12) {
                        Text(form.label).font(T.body).foregroundStyle(Color.label).frame(width: 96, alignment: .leading)
                        if renderMode { Text(form.text.isEmpty ? form.placeholder : form.text).font(T.body).foregroundStyle(form.text.isEmpty ? Color.label2 : err != nil ? Color.red : Color.label).frame(maxWidth: .infinity, alignment: .leading) }
                        else { TextField(form.placeholder, text: $form.text).textFieldStyle(.plain).font(T.body).accessibilityLabel(form.label) }
                    }.padding(.horizontal, 16).frame(minHeight: 44)
                }
            }.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 20).frame(maxWidth: .infinity, alignment: .leading)
        }
        .background(Color.grouped, in: RoundedRectangle(cornerRadius: 14)).shadow(color: .black.opacity(0.2), radius: 20, y: 10)
        .onChange(of: form) { _, f in m.sheet = f }
    }
}

/// Go to Note: a field and up to eight matches; Return opens the first; the last row makes the typed name.
struct SwitcherView: View {
    @ObservedObject var m: Model
    var body: some View {
        let q = m.switcher ?? "", res = m.switcherResults, make = m.switcherMake
        VStack(spacing: 0) {
            NavBar(title: "Go to Note", leading: [BarItem(title: "Cancel", label: "Cancel", shortcut: (.escape, []), action: { m.switcher = nil })])
            HStack(spacing: 8) {
                Image(systemName: "magnifyingglass").foregroundStyle(Color.label2)
                if renderMode { Text(q.isEmpty ? "Find or make a note" : q).font(T.body).foregroundStyle(q.isEmpty ? Color.label2 : Color.label); Spacer() }
                else { TextField("Find or make a note", text: Binding(get: { m.switcher ?? "" }, set: { m.switcher = $0; m.switcherIndex = 0 })).textFieldStyle(.plain).font(T.body).accessibilityLabel("Find or make a note")
                    .onSubmit { m.submitSwitcher() }.onKeyPress(.downArrow) { m.moveSwitcher(1); return .handled }.onKeyPress(.upArrow) { m.moveSwitcher(-1); return .handled } }
            }.padding(.horizontal, 12).frame(height: 44).background(Color.groupedRow, in: RoundedRectangle(cornerRadius: 10)).padding(.horizontal, 16).padding(.bottom, 8)
            if res.isEmpty && make == nil {
                Text(m.notes.isEmpty ? "No notes yet. Type a name to make one." : "No note matches.").font(T.sub).foregroundStyle(Color.label2).padding(.vertical, 24)
            } else {
                VStack(spacing: 0) {
                    ForEach(Array(res.enumerated()), id: \.element.title) { i, n in
                        let (ti, glyph) = tile(for: n)
                        VStack(spacing: 0) {
                            Button { m.commitSwitcher(n.title, make: false) } label: {
                                HStack(spacing: 12) {
                                    IconTile(index: ti, symbol: glyph)
                                    Text(n.title).font(T.body).foregroundStyle(Color.label).lineLimit(1).truncationMode(.tail)
                                    Spacer(minLength: 4)
                                    if i == m.switcherIndex { Image(systemName: "return").font(.system(size: 13, weight: .semibold)).foregroundStyle(Color.label2) }
                                }.padding(.horizontal, 16).frame(minHeight: 44).contentShape(Rectangle()).background(i == m.switcherIndex ? Color.fill4 : Color.clear)
                            }.buttonStyle(.plain)
                            if i < res.count - 1 || make != nil { Hairline(inset: 52) }
                        }.accessibilityElement(children: .ignore).accessibilityLabel(n.title).accessibilityAddTraits(.isButton)
                    }
                    if let name = make {
                        Button { m.commitSwitcher(name, make: true) } label: {
                            HStack(spacing: 12) {
                                Image(systemName: "plus.circle.fill").font(.system(size: 20)).foregroundStyle(Color.tint).frame(width: 24)
                                Text("Make “\(name)”").font(T.body).foregroundStyle(Color.label).lineLimit(1).truncationMode(.middle); Spacer()
                                if m.switcherIndex == res.count { Image(systemName: "return").font(.system(size: 13, weight: .semibold)).foregroundStyle(Color.label2) }
                            }.padding(.horizontal, 16).frame(minHeight: 44).contentShape(Rectangle()).background(m.switcherIndex == res.count ? Color.fill4 : Color.clear)
                        }.buttonStyle(.plain)
                    }
                }.background(Color.groupedRow, in: RoundedRectangle(cornerRadius: 10)).padding(.horizontal, 16).padding(.bottom, 16)
            }
        }
        .background(Color.grouped, in: RoundedRectangle(cornerRadius: 14)).shadow(color: .black.opacity(0.2), radius: 20, y: 10)
    }
}

// MARK: - Root

struct NotebooksView: View {
    @StateObject var m: Model
    init(script: String) { let model = Model(); model.apply(script: script); _m = StateObject(wrappedValue: model) }
    var modal: Bool { m.sheet != nil || m.alert != nil || m.switcher != nil }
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
                    case .content: ListColumn(m: m, collapsed: true)
                    case .detail: DetailColumn(m: m, collapsed: true)
                    }
                } else if w < 900 {
                    HStack(spacing: 0) {
                        ListColumn(m: m, collapsed: false, sidebarButton: true).frame(width: cw)
                        Rectangle().fill(Color.sep).frame(width: 0.5)
                        DetailColumn(m: m, collapsed: false).frame(maxWidth: .infinity)
                    }
                    if m.sidebarOverlay {
                        Color.black.opacity(0.4).ignoresSafeArea().onTapGesture { m.sidebarOverlay = false }
                        SidebarColumn(m: m, collapsed: false).frame(width: 280).compositingGroup().shadow(color: .black.opacity(0.3), radius: 20).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
                    }
                } else {
                    HStack(spacing: 0) {
                        SidebarColumn(m: m, collapsed: false).frame(width: sw)
                        Rectangle().fill(Color.sep).frame(width: 0.5)
                        ListColumn(m: m, collapsed: false).frame(width: cw)
                        Rectangle().fill(Color.sep).frame(width: 0.5)
                        DetailColumn(m: m, collapsed: false).frame(maxWidth: .infinity)
                    }
                } }
                .disabled(modal).accessibilityHidden(modal)
                .background { Button("", action: { m.switcher = "" }).keyboardShortcut("o", modifiers: .command).opacity(0).frame(width: 0, height: 0) }
                if m.menu != nil { Color.clear.contentShape(Rectangle()).onTapGesture { m.menu = nil }.accessibilityHidden(true).zIndex(0) }
                overlays(w: w, compact: collapsed, geo: geo.size)
            }
            .onChange(of: collapsed || w >= 900) { _, hidden in if hidden { m.sidebarOverlay = false } }
        }
    }
    @ViewBuilder func overlays(w: CGFloat, compact: Bool, geo: CGSize) -> some View {
        if let f = m.sheet {
            Color.black.opacity(0.4).ignoresSafeArea()
            SheetView(m: m, form: f).id(f.title).frame(maxWidth: min(540, geo.width - 32)).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: compact ? .top : .center).padding(.top, compact ? 24 : 0)
        }
        if m.switcher != nil {
            Color.black.opacity(0.4).ignoresSafeArea().onTapGesture { m.switcher = nil }
            SwitcherView(m: m).frame(maxWidth: min(540, geo.width - 32)).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top).padding(.top, compact ? 24 : 80)
        }
        if let a = m.alert {
            Color.black.opacity(0.4).ignoresSafeArea()
            switch a {
            case .deleteNote(let t):
                AlertView(title: "Delete “\(t)”?", message: "Links to it stay. Following one makes a new, empty note.", confirm: "Delete", cancel: { m.alert = nil }, perform: { m.delete(t) })
            case .deleteNotebook(let n):
                AlertView(title: "Delete “\(n)”?", message: "Its notes are deleted with it.", confirm: "Delete", cancel: { m.alert = nil }, perform: { m.deleteNotebook() })
            }
        }
    }
}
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
    var ok = true, count = 0
    func check(_ name: String, _ c: Bool) { count += 1; print((c ? "PASS " : "FAIL ") + name); if !c { ok = false } }
    let lp = sampleNotes()[1], home = sampleNotes()[0]
    func fresh(_ keys: String = "") -> Model { let m = Model(); m.apply(script: keys); return m }
    func err<T>(_ r: AgentResult<T>) -> String? { if case .error(let e) = r { return e }; return nil }
    func val<T>(_ r: AgentResult<T>) -> T? { if case .ok(let v) = r { return v }; return nil }

    // 001 browse
    let m1 = fresh()
    check("001 bookmarked first, then newest", m1.visible.map(\.note.title) == ["Launch plan", "Home", "2026-11-30", "Meeting notes", "Reading list", "Ideas", "Glossary"])
    check("001 time: clock today", stamp(date(2026, 11, 30, 9, 5)) == "09:05")
    check("001 time: Yesterday", stamp(date(2026, 11, 29, 23, 59)) == "Yesterday")
    check("001 time: date", stamp(date(2026, 6, 9)) == "9 Jun 2026")
    check("001 excerpt skips the heading", excerpt(of: home.text).hasPrefix("Start here. The Launch plan is the main thread"))
    check("001 excerpt uses the heading when nothing else", excerpt(of: "# Only a heading") == "Only a heading")
    check("001 excerpt strips marks", excerpt(of: "**Bold** and ==mark== with `code` and [site](http://x.y) and [[A|shown]] and [[B#h]]") == "Bold and mark with code and site and shown and B")
    check("001 excerpt strips list and task marks", excerpt(of: "- [ ] Reply to Sam") == "Reply to Sam" && excerpt(of: "> quoted") == "quoted")
    check("001 excerpt capped at 160", excerpt(of: String(repeating: "word ", count: 80)).count == 160)
    check("001 empty note has an empty excerpt", excerpt(of: "") == "")
    check("001 note count in library", m1.count(.all) == 7 && m1.count(.bookmarked) == 2)
    check("001 tile colour follows the first tag; untagged is gray", tileIndex("project") == tileIndex("project") && tileIndex(nil) == 9 && tile(for: Note(title: "x", text: "no tags", changed: now)).0 == 9)
    check("001 daily notes get a calendar tile", tile(for: sampleNotes()[3]).1 == "calendar" && tile(for: lp).1 == "doc.text.fill")
    check("001 sort ties fall back to the title", listOrder(Note(title: "a", text: "", changed: now), Note(title: "b", text: "", changed: now)))

    // 002 write
    let m2 = fresh("select:Ideas")
    check("002 a note with text opens in Read", m2.mode == .read && m2.draft == nil)
    m2.setMode(.write)
    check("002 Write starts saved, with the text", m2.draft?.state == .saved && m2.draft?.text == m2.open?.text)
    m2.type(m2.draft!.text + "\n- More"); check("002 typing marks it Edited", m2.draft?.state == .edited)
    check("002 an edit is not written until it is saved", m2.open?.text.hasSuffix("More") == false)
    check("002 flush saves it", m2.flush() && m2.open?.text.hasSuffix("More") == true && m2.draft?.state == .saved)
    check("002 saving moves the note to the top of the list", m2.visible.first { !$0.note.bookmarked }?.note.title == "Ideas")
    m2.type(m2.draft!.text); check("002 typing back to the saved text is Saved again", m2.draft?.state == .saved)
    let m2b = fresh("newnote")
    check("002 New Note is Untitled and opens empty in Write", m2b.selected == "Untitled" && m2b.mode == .write && m2b.draft?.text == "")
    m2b.newNote(); check("002 the next one is Untitled 2", m2b.selected == "Untitled 2")
    m2b.newNote(); check("002 and then Untitled 3", m2b.selected == "Untitled 3")
    check("002 untitled skips names taken in any case", untitled(["untitled", "UNTITLED 2"]) == "Untitled 3")
    check("002 a new note is in the list", fresh("newnote").visible.contains { $0.note.title == "Untitled" })
    let m2c = fresh("select:Ideas,write"); m2c.type(String(repeating: "x", count: Limits.text + 1))
    check("002 over the limit does not save and says why", !m2c.flush() && m2c.draft?.state == .failed && m2c.banner?.contains("200,000") == true)
    check("002 200,000 characters is allowed", { let m = fresh("select:Ideas,write"); m.type(String(repeating: "x", count: Limits.text)); return m.flush() }())
    let m2d = fresh("select:Ideas,write"); m2d.type("edited"); m2d.setMode(.read)
    check("002 leaving Write saves first", m2d.mode == .read && m2d.open?.text == "edited")
    check("002 an empty note shows Write when opened", { let m = fresh("newnote"); m.setMode(.read); m.openNote("Ideas"); m.openNote("Untitled"); return m.mode == .write }())

    // 003 read
    let b = blocks(of: lp.text)
    check("003 headings, lists, quote, code and paragraphs", b.first == .heading(1, "Launch plan") && b.contains { if case .quote = $0 { true } else { false } } && b.contains { if case .code = $0 { true } else { false } } && b.contains { if case .list = $0 { true } else { false } })
    check("003 heading level capped at 3", blocks(of: "##### x") == [.heading(3, "x")])
    check("003 #tag at line start is a paragraph, not a heading", blocks(of: "#tag") == [.paragraph("#tag")])
    check("003 paragraph lines keep their breaks", blocks(of: "a\nb") == [.paragraph("a\nb")])
    check("003 numbered list", blocks(of: "1. one\n2. two") == [.list([Item(depth: 0, ordered: 1, task: nil, text: "one", taskIndex: nil), Item(depth: 0, ordered: 2, task: nil, text: "two", taskIndex: nil)])])
    check("003 nested list depth", blocks(of: "- a\n  - b\n    - c") == [.list([Item(depth: 0, ordered: nil, task: nil, text: "a", taskIndex: nil), Item(depth: 1, ordered: nil, task: nil, text: "b", taskIndex: nil), Item(depth: 2, ordered: nil, task: nil, text: "c", taskIndex: nil)])])
    check("003 rule", blocks(of: "a\n\n---\n\nb") == [.paragraph("a"), .rule, .paragraph("b")])
    check("003 code fence kept as code", blocks(of: "```\n#x [[y]]\n```") == [.code("#x [[y]]")])
    check("003 unclosed fence still reads as code", blocks(of: "```\nabc") == [.code("abc")])
    check("003 raw HTML is plain text, not markup", blocks(of: "<b>hi</b>") == [.paragraph("<b>hi</b>")])
    check("003 an empty note reads as empty", blocks(of: "").isEmpty)
    check("003 a leading heading that repeats the title is not shown twice", withoutTitleHeading("# Home\nbody", title: "home") == "body" && withoutTitleHeading("\n# Other\nbody", title: "Home") == "\n# Other\nbody" && withoutTitleHeading("## Home\nx", title: "Home") == "## Home\nx")
    check("003 changed time shown", stamp(lp.changed) == "13:40")

    // 004 link
    let ls = links(in: lp.text)
    check("004 links found, in order", ls.map(\.target) == ["Glossary", "Meeting notes", "Pricing", "Ideas"])
    check("004 shown text and heading parsed", ls[0].shown == "glossary terms" && ls[3].heading == "Backlog" && ls[1].shown == nil)
    check("004 no links inside code", !ls.contains { $0.target == "not a link" } && links(in: "`[[x]]` and\n```\n[[y]]\n```").isEmpty)
    check("004 a missing target is reported", !fresh().exists("Pricing") && fresh().exists("glossary"))
    check("004 targets match ignoring capitals", fresh().exists("LAUNCH PLAN"))
    let m4 = fresh("select:Home"); m4.follow("Reading list")
    check("004 following opens the note", m4.selected == "Reading list" && m4.column == .detail)
    m4.follow("Pricing"); check("004 following a missing link makes the note and opens it for writing", m4.selected == "Pricing" && m4.exists("Pricing") && m4.mode == .write && m4.open?.text == "")
    check("004 once it exists the link is no longer missing", m4.exists("Pricing"))
    m4.follow(String(repeating: "x", count: 121)); check("004 a too-long link target makes nothing", m4.banner != nil && m4.notes.count == 8)
    check("004 links stay inside a notebook", { let m = fresh(); m.switchNotebook(1); return !m.exists("Home") && m.backlinks(to: "Home").isEmpty }())

    // 005 backlinks
    let m5 = fresh()
    check("005 Linked from lists notes that link here, with the line", m5.backlinks(to: "Launch plan").map(\.title) == ["2026-11-30", "Glossary", "Home", "Meeting notes"])
    check("005 the line is the plain text of the mentioning line", m5.backlinks(to: "Glossary").first { $0.title == "Launch plan" }?.line == "Review the glossary terms")
    check("005 no backlinks for an unlinked note", m5.backlinks(to: "Home").isEmpty)
    check("005 a note does not list itself", !m5.backlinks(to: "Launch plan").contains { $0.title == "Launch plan" })
    check("005 a missing note still has backlinks", m5.backlinks(to: "Pricing").map(\.title) == ["Launch plan"])
    check("005 links to a heading count", m5.backlinks(to: "Ideas").contains { $0.title == "Launch plan" })
    m5.openNote("Home"); m5.openNote(m5.backlinks(to: "Launch plan")[0].title); check("005 choosing one opens it", m5.selected == "2026-11-30")

    // 006 tags
    check("006 tags found, lower-cased, unique", tags(of: lp.text) == ["project", "launch"] && tags(of: "#A #a #B") == ["a", "b"])
    check("006 all-digit tags are not tags", tags(of: "#1 #2026 #v2") == ["v2"])
    check("006 no tags in code or link headings", tags(of: "`#x` [[Note#Heading]]\n```\n#y\n```") == [])
    check("006 slash, underscore and dash allowed", tags(of: "#a/b #c_d #e-f") == ["a/b", "c_d", "e-f"])
    check("006 headings and URL fragments are not tags", tags(of: "# Title\nsee http://x.y/#frag") == [])
    check("006 tag in brackets or after a paren", tags(of: "(#a) text#b") == ["a"])
    check("006 counts across notes", fresh().tagCounts.first { $0.name == "project" }?.count == 2 && fresh().tagCounts.map(\.name) == fresh().tagCounts.map(\.name).sorted(by: byTitle))
    let m6 = fresh("many,select:Home"); m6.chooseLibrary(.tag("project"))
    check("006 a tag filters the list", m6.visible.map(\.note.title) == ["Launch plan", "Meeting notes", "Roadmap"] && m6.column == .content)
    check("006 choosing a tag that excludes the open note closes it", m6.selected == nil)
    m6.chooseLibrary(.bookmarked); check("006 Bookmarked lists bookmarked notes", m6.visible.map(\.note.title) == ["Launch plan", "Home"])
    let m6b = fresh("select:Reading list,library:reading"); check("006 the open note stays when it carries the tag", m6b.selected == "Reading list")
    m6b.chooseLibrary(.tag("nothing")); check("006 a tag nobody carries falls back to All Notes", m6b.library == .all)
    let m6c = fresh("library:reading,select:Reading list,write"); m6c.type("# Reading list\nno tag"); _ = m6c.flush()
    check("006 removing the last use of a tag returns to All Notes", m6c.library == .all)
    let m6d = fresh("library:project"); m6d.query = "roadmap"; check("006 a tag does not narrow a search (search covers the notebook)", m6d.visible.isEmpty)

    // 007 search
    let m7 = fresh("many"); m7.query = "LAUNCH"
    check("007 title matches first, then newest", m7.visible.map(\.note.title) == ["Launch plan", "Home", "2026-11-30", "Meeting notes", "Roadmap", "Glossary"])
    check("007 shows the matching line", m7.visible[1].snippet?.contains("launch plan") == true || m7.visible[1].snippet?.contains("Launch plan") == true)
    m7.query = "no new features"; check("007 matches the text, not only the title", m7.visible.map(\.note.title) == ["Launch plan"])
    m7.query = "zzz"; check("007 no match", m7.visible.isEmpty)
    m7.query = "   "; check("007 blank restores the list", !m7.searching && m7.visible.count == 12)
    m7.query = "[[Pricing"; check("007 brackets and wildcards are plain text", m7.visible.count == 1 && fresh("search:%").visible.isEmpty && fresh("search:_").visible.isEmpty)
    m7.query = "pricing"; check("007 a title-less hit shows its line", m7.visible.map(\.note.title) == ["Launch plan"])
    check("007 at most 50 results", { let m = fresh(); m.setNotes((0..<80).map { Note(title: "n\($0)", text: "common", changed: now) }); m.query = "common"; return m.visible.count == 50 }())
    check("007 a query over 200 characters is cut to 200", { let m = fresh(); return m.search(String(repeating: "a", count: 300)).isEmpty }())
    check("007 search stays in this notebook", { let m = fresh(); m.query = "slow"; return m.visible.isEmpty }())

    // 008 switcher
    let m8 = fresh(); m8.switcher = "lau"
    check("008 prefix match first", m8.switcherResults.first?.title == "Launch plan")
    m8.switcher = "lpn"; check("008 letters in order match", m8.switcherResults.map(\.title) == ["Launch plan"])
    m8.switcher = "xyzq"; check("008 no match offers Make", m8.switcherResults.isEmpty && m8.switcherMake == "xyzq")
    m8.switcher = "Launch plan"; check("008 an exact title does not offer Make", m8.switcherMake == nil && m8.switcherResults.first?.title == "Launch plan")
    m8.switcher = "launch PLAN"; check("008 exact match ignores capitals", m8.switcherMake == nil)
    m8.switcher = "bad[title]"; check("008 an invalid title cannot be made", m8.switcherMake == nil)
    m8.switcher = ""; check("008 an empty query lists recent notes, at most 8", m8.switcherResults.count == 7 && m8.switcherMake == nil)
    check("008 at most 8 results", { let m = fresh("many"); m.setNotes(m.notes + (0..<10).map { Note(title: "z\($0)", text: "", changed: now) }); m.switcher = ""; return m.switcherResults.count == 8 }())
    m8.switcher = "gloss"; m8.commitSwitcher(m8.switcherResults[0].title, make: false); check("008 Return opens the note and closes the switcher", m8.selected == "Glossary" && m8.switcher == nil)
    m8.switcher = "Fresh idea"; m8.commitSwitcher("Fresh idea", make: true); check("008 Make creates the note and opens it for writing", m8.selected == "Fresh idea" && m8.mode == .write)
    check("008 the switcher opens from the menu", { let m = fresh(); m.menuItems(.list)[1].action(); return m.switcher == "" }())
    check("008 exact beats prefix beats contains", fuzzy("ideas", "Ideas")! > fuzzy("idea", "Ideas")! && fuzzy("idea", "Ideas")! > fuzzy("dea", "Ideas")!)
    check("008 an empty notebook says so", { let m = fresh("empty"); m.switcher = ""; return m.switcherResults.isEmpty && m.switcherMake == nil }())

    // 009 today
    check("009 the daily title is the local date", dailyTitle() == "2026-11-30" && dailyTitle(date(2026, 1, 5)) == "2026-01-05")
    let m9 = fresh(); m9.todaysNote(); check("009 opens today's note when it exists", m9.selected == "2026-11-30" && m9.notes.count == 7 && m9.mode == .read)
    let m9b = fresh(); m9b.setNotes(m9b.notes.filter { $0.title != "2026-11-30" }); m9b.todaysNote()
    check("009 makes it when it does not exist, opened for writing", m9b.selected == "2026-11-30" && m9b.notes.count == 7 && m9b.mode == .write)
    m9b.todaysNote(); check("009 later taps open the same note", m9b.notes.filter { $0.title == "2026-11-30" }.count == 1)
    check("009 daily titles are recognised", isDaily("2026-11-30") && !isDaily("2026-11-3") && !isDaily("Notes 2026-11-30"))

    // 010 rename
    let m10 = fresh("select:Launch plan")
    check("010 rules: blank is quiet, others are one sentence", checkTitle("  ", others: []) == nil && checkTitle("a|b", others: []) != nil && checkTitle("a[b", others: []) != nil && checkTitle("a]b", others: []) != nil && checkTitle("a#b", others: []) != nil && checkTitle("a^b", others: []) != nil)
    check("010 120 characters ok, 121 refused", checkTitle(String(repeating: "a", count: 120), others: []) == nil && checkTitle(String(repeating: "a", count: 121), others: []) != nil)
    check("010 a title is unique ignoring capitals and outer spaces", checkTitle(" HOME ", others: ["Home"])?.contains("HOME") == true)
    check("010 keeping the own title is valid", m10.sheetError(SheetForm(kind: .renameNote("Launch plan"), text: "launch PLAN")) == nil)
    check("010 another note's title is refused", m10.sheetError(SheetForm(kind: .renameNote("Launch plan"), text: "Home")) != nil && !m10.sheetCanSave(SheetForm(kind: .renameNote("Launch plan"), text: "Home")))
    check("010 Save is off for a blank title", !m10.sheetCanSave(SheetForm(kind: .renameNote("Launch plan"), text: "  ")))
    m10.sheet = SheetForm(kind: .renameNote("Launch plan"), text: "Beta plan"); m10.commitSheet()
    check("010 the note is renamed and stays open", m10.selected == "Beta plan" && m10.exists("Beta plan") && !m10.exists("Launch plan") && m10.sheet == nil)
    check("010 links in other notes follow", m10.note("Home")!.text.contains("[[Beta plan]]") && m10.note("Meeting notes")!.text.contains("[[Beta plan]]") && !m10.note("Home")!.text.contains("[[Launch plan]]"))
    check("010 shown text and heading survive", rewriteLinks("[[A|x]] [[a#H]] [[A#H|y]] [[B]]", from: "A", to: "C") == "[[C|x]] [[C#H]] [[C#H|y]] [[B]]")
    check("010 links in code are not rewritten", rewriteLinks("`[[A]]` [[A]]\n```\n[[A]]\n```", from: "A", to: "C") == "`[[A]]` [[C]]\n```\n[[A]]\n```")
    check("010 backlinks follow the new title", m10.backlinks(to: "Beta plan").count == 4)
    check("010 the sheet says how many notes change", { let m = fresh("select:Launch plan"); return m.backlinks(to: "Launch plan").count == 4 }())
    check("010 a rename is not allowed with a failed save pending", { let m = fresh("select:Home,write"); m.hostDown = true; m.type("x"); return !m.rename("Home", to: "Start") && m.exists("Home") }())

    // 011 bookmark
    let m11 = fresh("select:Ideas"); m11.toggleBookmark()
    check("011 bookmarking moves it up", m11.visible.first?.note.title == "Ideas" || m11.visible.prefix(3).contains { $0.note.title == "Ideas" })
    check("011 the star is stored", m11.open?.bookmarked == true && m11.count(.bookmarked) == 3)
    m11.toggleBookmark(); check("011 bookmarking again removes it", m11.open?.bookmarked == false)
    let m11b = fresh("library:bookmarked,select:Home"); m11b.toggleBookmark()
    check("011 unbookmarking in Bookmarked leaves the note listed until you move", m11b.library == .bookmarked)

    // 012 delete
    let m12 = fresh("select:Glossary"); m12.alert = .deleteNote("Glossary"); m12.delete("Glossary")
    check("012 the note is gone and the list shows", !m12.exists("Glossary") && m12.selected == nil && m12.column == .content && m12.alert == nil)
    check("012 links to it stay as written, and are now missing", m12.note("Launch plan")!.text.contains("[[Glossary|glossary terms]]") && !m12.exists("Glossary"))
    check("012 following the link makes a new note", { m12.follow("Glossary"); return m12.exists("Glossary") && m12.open?.text == "" }())
    check("012 tags of a deleted note go from the sidebar", !fresh("select:Glossary").tagCounts.isEmpty && { let m = fresh("select:Glossary"); m.delete("Glossary"); return !m.tagCounts.contains { $0.name == "reference" } }())

    // 013 notebooks
    check("013 notebook names: blank quiet, 60 ok, 61 refused", checkNotebook(" ", others: []) == nil && checkNotebook(String(repeating: "a", count: 60), others: []) == nil && checkNotebook(String(repeating: "a", count: 61), others: []) != nil)
    check("013 a name another notebook has is refused ignoring capitals", checkNotebook("journal", others: ["Journal"]) != nil)
    let m13 = fresh()
    check("013 the first notebook is current", m13.book.name == "Projects")
    m13.switchNotebook(1); check("013 switching shows that notebook with nothing open", m13.book.name == "Journal" && m13.selected == nil && m13.library == .all && m13.column == .content)
    check("013 each notebook has its own notes and tags", m13.notes.count == 1 && m13.tagCounts.map(\.name) == ["daily"])
    m13.sheet = SheetForm(kind: .newNotebook, text: "Reading"); m13.commitSheet()
    check("013 a new notebook is added, empty and current", m13.book.name == "Reading" && m13.notes.isEmpty && m13.notebooks.count == 4 && m13.sheet == nil)
    m13.sheet = SheetForm(kind: .newNotebook, text: "reading"); check("013 a duplicate is refused with one sentence", m13.sheetError(m13.sheet!)?.contains("reading") == true && !m13.sheetCanSave(m13.sheet!))
    m13.deleteNotebook(); check("013 deleting a notebook removes its notes and selects the first", m13.notebooks.count == 3 && m13.book.name == "Projects")
    let m13b = Model(); m13b.apply(script: "empty"); m13b.deleteNotebook(); check("013 the last notebook cannot be deleted", m13b.notebooks.count == 1)
    check("013 Delete is off with one notebook", { let m = Model(); m.apply(script: "empty"); return m.menuItems(.notebook).last!.enabled == false }())
    check("013 the menu lists notebooks, New Notebook and Delete", fresh().menuItems(.notebook).map(\.title) == ["Projects", "Journal", "Recipes", "New Notebook…", "Delete “Projects”"])
    check("013 the current notebook has the check", fresh().menuItems(.notebook)[0].symbol == "checkmark" && fresh().menuItems(.notebook)[1].symbol == "")
    check("013 a note's search is per notebook", { let m = fresh(); m.switchNotebook(1); m.query = "launch"; return m.visible.isEmpty }())
    check("013 an empty notebook shows its empty state", fresh("notebook:Recipes").notes.isEmpty)

    // 014 graph
    let g = graph(of: sampleNotes())
    check("014 a dot per note and a line per linked pair, once", g.titles.count == 7 && g.edges.count == 10)
    check("014 links to missing notes draw no line", !g.titles.contains("Pricing"))
    check("014 positions are inside the unit square", g.pos.allSatisfy { (0...1).contains($0.x) && (0...1).contains($0.y) })
    check("014 the layout repeats", graph(of: sampleNotes()).pos == g.pos)
    check("014 an empty notebook has an empty graph", graph(of: []).titles.isEmpty)
    check("014 one note gets a centred dot", graph(of: [sampleNotes()[0]]).pos == [CGPoint(x: 0.5, y: 0.5)])
    let m14 = fresh(); m14.chooseGraph(); check("014 Graph is a Library destination, list stays All Notes", m14.showGraph && m14.library == .all && m14.column == .detail)
    check("014 the open note stays open (ringed) when Graph is chosen", { let m = fresh("select:Home"); m.chooseGraph(); return m.selected == "Home" && m.showGraph }())
    m14.openNote("Home"); check("014 a dot opens its note and leaves the graph", m14.selected == "Home" && !m14.showGraph)
    check("014 choosing a library row leaves the graph", { let m = fresh(); m.chooseGraph(); m.chooseLibrary(.bookmarked); return !m.showGraph }())

    // 015 tasks
    let t = "- [ ] a\n- [x] b\n```\n- [ ] code\n```\n  - [ ] c"
    check("015 task items carry their order", { if case .list(let it) = blocks(of: "- [ ] a\n- [x] b\n- plain")[0] { return it.map(\.taskIndex) == [0, 1, nil] && it.map(\.task) == [false, true, nil] }; return false }())
    check("015 ticking edits the text", toggleTask(t, 0) == "- [x] a\n- [x] b\n```\n- [ ] code\n```\n  - [ ] c")
    check("015 unticking", toggleTask(t, 1).hasPrefix("- [ ] a\n- [ ] b"))
    check("015 tasks in code do not count", toggleTask(t, 2).hasSuffix("  - [x] c") && toggleTask(t, 2).contains("- [ ] code"))
    let m15 = fresh("select:2026-11-30,tick:0")
    check("015 ticking in Read saves the note", m15.open?.text.contains("- [x] Reply to Sam") == true && m15.open?.changed == now)
    check("015 ticking keeps the note open and in Read", m15.mode == .read && m15.selected == "2026-11-30")
    let m15b = fresh("select:2026-11-30,hostdown,tick:0"); check("015 a failed tick changes nothing and says why", m15b.open?.text.contains("- [ ] Reply to Sam") == true && m15b.banner == hostTaskFailed)
    check("015 not while writing", { let m = fresh("select:2026-11-30,write"); m.tick(0); return m.open?.text.contains("- [ ] Reply") == true }())

    // 016 failures
    let m16 = fresh("select:Home,write,hostdown"); m16.type(m16.draft!.text + "!"); let left = m16.flush()
    check("016 a failed save keeps the text and says so", !left && m16.draft?.state == .failed && m16.banner == hostSaveFailed && m16.draft?.text.hasSuffix("!") == true)
    m16.openNote("Ideas"); check("016 you cannot leave a note while its save fails", m16.selected == "Home")
    m16.switchNotebook(1); check("016 nor switch notebook", m16.nb == 0)
    m16.hostDown = false; m16.type(m16.draft!.text + "?"); check("016 typing again clears the banner", m16.banner == nil && m16.draft?.state == .edited)
    check("016 and a later save works", m16.flush() && m16.open?.text.hasSuffix("!?") == true)
    let m16b = fresh("select:Home,write"); m16b.hostDeleted("home")
    check("016 a note deleted elsewhere is closed with a reason", m16b.selected == nil && m16b.draft == nil && m16b.banner == "“Home” was deleted somewhere else, so it was closed.")
    let m16c = fresh("select:Home"); m16c.hostDeleted("Ideas"); check("016 another note deleted elsewhere leaves this one open", m16c.selected == "Home" && m16c.banner == nil)
    let m16d = fresh("select:Ideas,write"); _ = m16d.agentWrite(title: "Ideas", body: "agent text")
    check("016 an open, saved note follows an agent's write", m16d.draft?.text == "agent text")
    let m16e = fresh("select:Ideas,write,edited"); _ = m16e.agentWrite(title: "Ideas", body: "agent text")
    check("016 unsaved edits are kept, with a warning", m16e.draft?.text.hasSuffix(" x") == true && m16e.banner?.contains("changed somewhere else") == true)
    check("016 in Read the new text shows at once", { let m = fresh("select:Ideas"); _ = m.agentWrite(title: "Ideas", body: "agent text"); return m.open?.text == "agent text" }())
    check("016 the unsaved note is saved on leaving when the host is back", { let m = fresh("select:Home,write,edited"); m.openNote("Ideas"); return m.selected == "Ideas" && m.note("Home")!.text.hasSuffix(" x") }())

    // 017-020 agent
    let a = fresh()
    let l = val(a.agentList())!
    check("017 list: default notebook is the first", l.notebook == "Projects" && l.notebooks == ["Projects", "Journal", "Recipes"])
    check("017 list: newest first, no bookmark ordering", l.notes.map(\.title) == ["Launch plan", "Home", "2026-11-30", "Meeting notes", "Reading list", "Ideas", "Glossary"].sorted { a.note($0)!.changed > a.note($1)!.changed })
    check("017 list: title, excerpt and tags", l.notes[0].excerpt.hasPrefix("Ship the notebooks beta") && l.notes[0].tags == ["project", "launch"])
    check("017 list: by tag, # allowed, any case", val(a.agentList(tag: "#Project"))!.notes.map(\.title) == ["Launch plan", "Meeting notes"])
    check("017 list: another notebook, any case", val(a.agentList(notebook: "JOURNAL"))!.notes.map(\.title) == ["2026-11-29"])
    check("017 list: unknown notebook", err(a.agentList(notebook: "Nope")) == "There is no notebook called Nope.")
    check("017 list: an unknown tag is an empty list, not an error", val(a.agentList(tag: "zz"))!.notes.isEmpty)
    check("017 list changes nothing", a.notes == sampleNotes())
    let r = val(a.agentRead(title: "launch PLAN"))!
    check("018 read: any case, canonical title and body", r.title == "Launch plan" && r.body == lp.text && r.notebook == "Projects")
    check("018 read: linkedFrom lists titles", r.linkedFrom == ["2026-11-30", "Glossary", "Home", "Meeting notes"])
    check("018 read: unknown note", err(a.agentRead(title: "Nope")) == "There is no note called Nope in Projects.")
    check("018 read: unknown notebook", err(a.agentRead(title: "Home", notebook: "Nope")) == "There is no notebook called Nope.")
    check("018 read: in another notebook", val(a.agentRead(title: "2026-11-29", notebook: "Journal"))?.body.hasPrefix("# 2026-11-29") == true)
    check("018 read: links do not cross notebooks", val(a.agentRead(title: "Home", notebook: "Journal")) == nil)
    let w1 = val(a.agentWrite(title: "Agent note", body: "# Agent note\nHello"))!
    check("019 write: a new title makes a note", w1.created && w1.notebook == "Projects" && a.exists("Agent note"))
    let w2 = val(a.agentWrite(title: "agent NOTE", body: "Replaced"))!
    check("019 write: an existing title (any case) replaces the text", !w2.created && a.note("Agent note")!.text == "Replaced" && a.notes.filter { key($0.title) == "agent note" }.count == 1)
    _ = a.agentWrite(title: "Agent note", body: "More", append: true); check("019 write: append adds after a blank line", a.note("Agent note")!.text == "Replaced\n\nMore")
    _ = a.agentWrite(title: "Empty one", body: ""); _ = a.agentWrite(title: "Empty one", body: "First", append: true); check("019 write: appending to an empty note adds no blank line", a.note("Empty one")!.text == "First")
    check("019 write: an empty body makes an empty note", { let m = fresh(); _ = m.agentWrite(title: "E", body: ""); return m.note("E")?.text == "" }())
    check("019 write: blank title", err(a.agentWrite(title: "  ", body: "x")) == "A note needs a title.")
    check("019 write: forbidden characters", err(a.agentWrite(title: "a|b", body: "x")) == "A title can’t have [ ] | # or ^ in it.")
    check("019 write: title over 120", err(a.agentWrite(title: String(repeating: "t", count: 121), body: "x")) == "Use 120 characters or fewer.")
    check("019 write: body over 200,000", err(a.agentWrite(title: "Big", body: String(repeating: "x", count: Limits.text + 1))) == "A note is at most 200,000 characters." && !a.exists("Big"))
    check("019 write: append that would pass the limit is refused whole", { let m = fresh(); _ = m.agentWrite(title: "L", body: String(repeating: "x", count: Limits.text)); let before = m.note("L")!.text; return err(m.agentWrite(title: "L", body: "y", append: true)) != nil && m.note("L")!.text == before }())
    check("019 write: unknown notebook is not created", err(a.agentWrite(title: "x", body: "x", notebook: "Nope")) == "There is no notebook called Nope." && a.notebooks.count == 3)
    check("019 write: another notebook", val(a.agentWrite(title: "Soup", body: "Leeks", notebook: "recipes"))?.created == true && a.notebooks[2].notes.count == 1)
    check("019 write: a window closed on another notebook is not disturbed", { let m = fresh("select:Home,write,edited"); _ = m.agentWrite(title: "Soup", body: "x", notebook: "Recipes"); return m.banner == nil }())
    check("019 write: the title keeps the trimmed text", { let m = fresh(); _ = m.agentWrite(title: "  Spaced  ", body: "x"); return m.exists("Spaced") }())
    let s = val(a.agentSearch(query: "launch"))!
    check("020 search: title matches first, with the matching line", s.notebook == "Projects" && s.notes.first?.title == "Launch plan" && s.notes.count >= 4)
    check("020 search: blank query returns nothing", val(a.agentSearch(query: " "))!.notes.isEmpty)
    check("020 search: unknown notebook", err(a.agentSearch(query: "x", notebook: "Nope")) == "There is no notebook called Nope.")
    check("020 search: another notebook", val(a.agentSearch(query: "sunday", notebook: "Journal"))!.notes.map(\.title) == ["2026-11-29"])
    check("020 search: the window's current notebook is untouched", { let m = fresh(); _ = m.agentSearch(query: "x", notebook: "Journal"); return m.nb == 0 }())
    check("020 search: at most 50", { let m = fresh(); m.setNotes((0..<80).map { Note(title: "n\($0)", text: "common", changed: now) }); return val(m.agentSearch(query: "common"))!.notes.count == 50 }())
    check("020 search: wildcards are plain text", val(a.agentSearch(query: "%"))!.notes.isEmpty)
    check("017-20 agents cannot delete, rename or bookmark (no such operation in the model)", { let m = fresh(); _ = m.agentWrite(title: "Home", body: "x"); return m.exists("Home") && m.note("Home")!.bookmarked }())

    // review round 1
    let r1 = fresh("select:Home,write"); r1.type(r1.draft!.text + "\n- unsaved line"); r1.chooseLibrary(.tag("project"))
    check("R1 choosing a tag saves what was typed first", r1.note("Home")!.text.hasSuffix("- unsaved line") && r1.library == .tag("project"))
    let r1b = fresh("select:Home,write,hostdown"); r1b.type("typed"); r1b.chooseLibrary(.bookmarked)
    check("R1 a failing save blocks choosing a library entry, and the text stays", r1b.library == .all && r1b.draft?.text == "typed" && r1b.selected == "Home")
    let r2 = fresh("library:bookmarked,select:Home,unbookmark")
    check("R2 unbookmarking in Bookmarked keeps the open note listed", r2.visible.map(\.note.title).contains("Home") && r2.selected == "Home")
    r2.chooseLibrary(.all); r2.chooseLibrary(.bookmarked); check("R2 and it is gone once another entry was chosen", !r2.visible.map(\.note.title).contains("Home"))
    let r2b = fresh("library:reading,select:Reading list"); _ = r2b.agentWrite(title: "Reading list", body: "# Reading list\nno tag now")
    check("R2 an agent removing the last use of a tag leaves the open note open and listed (the view falls back to All Notes)", r2b.selected == "Reading list" && r2b.library == .all && r2b.visible.map(\.note.title).contains("Reading list"))
    func targets(_ s: String) -> [String] { richText(s, exists: { _ in true }).runs.compactMap { $0.link?.absoluteString } }
    check("R3 reading: code is text, not a link or tag", targets("`[[Secret]]` and `#x` and [[Real]]") == ["nb://note/Real"])
    check("R3 reading: #42 and a heading hash are not tags, #tag is", targets("Issue #42 and #tag and #2026") == ["nb://tag/tag"])
    check("R3 reading: shown text links to the target", richText("[[Home|the start]]", exists: { _ in true }).characters.count == 9 && targets("[[Home|the start]]") == ["nb://note/Home"])
    check("R3 reading: link headings and tags in links do not make tags", targets("[[Home#Areas]]") == ["nb://note/Home"])
    let r4 = fresh("select:Launch plan"); _ = r4.rename("Launch plan", to: "Beta plan")
    check("R4 a leading # Old heading follows the rename", r4.open!.text.hasPrefix("# Beta plan\n") && withoutTitleHeading(r4.open!.text, title: "Beta plan").hasPrefix("Ship"))
    let r4b = fresh(); r4b.mutate("Home") { $0.text += "\nSee [[Home]]" }; _ = r4b.rename("Home", to: "Start")
    check("R4 links to the note from itself change too", r4b.note("Start")!.text.hasSuffix("See [[Start]]"))
    let r4c = fresh("select:Launch plan,hostdown"); let ok4 = r4c.rename("Launch plan", to: "Beta plan")
    check("R4 with the host down a rename changes nothing and says why", !ok4 && r4c.exists("Launch plan") && r4c.note("Home")!.text.contains("[[Launch plan]]") && r4c.banner == hostRenameFailed)
    check("R4 the sheet explains a rename that cannot be made", { let m = fresh("select:Home,write,hostdown"); m.type("x"); _ = m.flush(); let f = SheetForm(kind: .renameNote("Home"), text: "Start"); return m.sheetError(f)?.contains("hasn’t saved") == true && !m.sheetCanSave(f) }())
    let r5 = fresh("select:Home,write"); r5.type("a", at: 0)
    check("R5 autosave waits for typing to stop", !r5.idle(at: 0.5) && r5.draft?.state == .edited)
    r5.type("ab", at: 0.6); check("R5 each keystroke restarts the wait", !r5.idle(at: 1.0) && r5.draft?.state == .edited)
    check("R5 0.8 s after the last keystroke it saves", r5.idle(at: 1.5) && r5.draft?.state == .saved && r5.note("Home")!.text == "ab")
    check("R5 nothing to save means no save", !r5.idle(at: 9))
    let r5b = fresh("select:Ideas,write"); r5b.type("mine", at: 0); _ = r5b.agentWrite(title: "Ideas", body: "theirs")
    check("R5 an agent's write while there are unsaved edits raises a conflict and pauses autosave", r5b.conflict && r5b.banner == conflictBanner && !r5b.idle(at: 5) && r5b.note("Ideas")!.text == "theirs")
    r5b.resolveConflict(keepMine: true); check("R5 Keep Mine saves the person's text", !r5b.conflict && r5b.note("Ideas")!.text == "mine" && r5b.banner == nil)
    let r5c = fresh("select:Ideas,write"); r5c.type("mine", at: 0); _ = r5c.agentWrite(title: "Ideas", body: "theirs"); r5c.resolveConflict(keepMine: false)
    check("R5 Use Theirs reloads the agent's text and drops the edit", r5c.draft?.text == "theirs" && r5c.draft?.state == .saved && r5c.note("Ideas")!.text == "theirs")
    let r5d = fresh("select:Ideas,write"); r5d.type("mine", at: 0); _ = r5d.agentWrite(title: "Ideas", body: "theirs"); r5d.openNote("Home")
    check("R5 leaving is blocked until the person chooses", r5d.selected == "Ideas" && r5d.conflict && r5d.note("Ideas")!.text == "theirs")
    let r6 = fresh("select:Ideas,ext-delete:Ideas,select:Home")
    check("R6 opening another note clears an old message", r6.banner == nil)
    let r6b = fresh("select:Home,write,over-limit"); check("R6 the limit message is there while over", r6b.banner?.contains("200,000") == true)
    r6b.type("short"); check("R6 and goes when the text is shortened", r6b.banner == nil)
    let r6c = fresh("select:2026-11-30,hostdown,tick:0"); r6c.openNote("Home"); check("R6 a failed-tick message does not follow you to the next note", r6c.banner == nil)
    let r7 = fresh("select:Home,switcher:lau"); check("R7 the first row is marked, Down moves, Return opens it", r7.switcherIndex == 0)
    r7.apply(script: "down"); check("R7 Down marks the next row (Make)", r7.switcherRows == [.note("Launch plan"), .make("lau")] && r7.switcherIndex == 1)
    r7.moveSwitcher(5); check("R7 the mark stops at the last row", r7.switcherIndex == 1)
    r7.moveSwitcher(-9); r7.submitSwitcher(); check("R7 Return opens the marked note and closes the switcher", r7.selected == "Launch plan" && r7.switcher == nil)
    let r7b = fresh("select:Home,switcher:Weekly review"); r7b.submitSwitcher(); check("R7 Return on a name with no match makes the note", r7b.selected == "Weekly review" && r7b.exists("Weekly review") && r7b.mode == .write)
    let r7c = fresh("notebook:Recipes,switcher:Soup"); check("R7 an empty notebook offers Make only", r7c.switcherRows == [.make("Soup")]); r7c.submitSwitcher(); check("R7 and Return makes it", r7c.exists("Soup"))
    check("R8 a tab after the task box is still a task", { if case .list(let it) = blocks(of: "- [x]\tA\n- [ ] B")[0] { return it.map(\.taskIndex) == [0, 1] && it.map(\.text) == ["A", "B"] }; return false }())
    check("R8 agent list with an empty tag ignores the filter", val(fresh().agentList(tag: ""))!.notes.count == 7 && val(fresh().agentList(tag: "#"))!.notes.count == 7)
    let r9 = fresh(); r9.query = "launch plan"
    check("R9 a title hit shows a line other than the title heading", r9.visible.first?.snippet != "Launch plan")
    check("R9 and the excerpt when only the heading matches", { let m = fresh(); m.setNotes([Note(title: "Solo", text: "# Solo", changed: now)]); m.query = "solo"; return m.visible.first?.snippet == "Solo" }())
    let r10 = fresh(); r10.todaysNote(); check("R10 Today’s Note is one row in the Library", r10.selected == "2026-11-30")
    check("R11 notebook menu has no ellipsis on Delete", fresh().menuItems(.notebook).last!.title == "Delete “Projects”")
    // review round 2
    let q1 = fresh("select:Home,write"); q1.type(q1.draft!.text + "\nNEVER LOST", at: 0); q1.hostDeleted("Home")
    check("S1 a note deleted elsewhere keeps unsaved typing to rescue", q1.selected == nil && q1.orphan?.text.hasSuffix("NEVER LOST") == true && q1.banner?.contains("What you were writing is kept") == true)
    q1.openNote("Ideas"); check("S1 and you cannot navigate away until you choose", q1.selected == nil && q1.orphan != nil)
    q1.saveOrphan(); check("S1 Save as New Note makes it again and opens it", q1.selected == "Home" && q1.note("Home")!.text.hasSuffix("NEVER LOST") && q1.orphan == nil)
    let q1b = fresh("select:Home,write"); q1b.type("x", at: 0); q1b.hostDeleted("Home"); q1b.discardOrphan(); q1b.openNote("Ideas")
    check("S1 Discard lets go", q1b.selected == "Ideas" && q1b.orphan == nil && !q1b.exists("Home"))
    let q1c = fresh("select:Home,write"); q1c.type("x", at: 0); q1c.hostDeleted("Home"); q1c.setNotes(q1c.notes + [Note(title: "Home", text: "new", changed: now)]); q1c.saveOrphan()
    check("S1 a title taken since is not overwritten", q1c.note("Home")!.text == "new" && q1c.exists("Home (restored)"))
    let q1d = fresh("select:Home"); q1d.hostDeleted("home"); check("S1 the message uses the stored title", q1d.banner == "“Home” was deleted somewhere else, so it was closed." && q1d.orphan == nil)
    let q2 = fresh("select:2026-11-30,hostdown,tick:0"); q2.delete("2026-11-30"); check("S2 a failed-tick message goes when the note is deleted", q2.banner == nil)
    let q2b = fresh("select:2026-11-30,hostdown,tick:0"); q2b.switchNotebook(1); check("S2 or the notebook changes", q2b.banner == nil)
    let q2c = fresh("select:2026-11-30,hostdown,tick:0"); q2c.chooseLibrary(.tag("project")); check("S2 or a library entry is chosen", q2c.banner == nil)
    let q3 = fresh("library:reading"); _ = q3.agentWrite(title: "Reading list", body: "# Reading list\nno tag now")
    check("S3 an agent removing the last use of a tag returns an idle window to All Notes", q3.library == .all)
    let q4 = fresh(); q4.setNotes(q4.notes + [Note(title: "Long", text: String(repeating: "word ", count: 300), changed: now)]); q4.query = "word"
    check("S4 a search snippet is cut at 160 characters", q4.visible.first!.snippet!.count == 160 && val(q4.agentSearch(query: "word"))!.notes[0].excerpt.count == 160)
    let q5 = fresh(); _ = q5.agentWrite(title: "A", body: "one\n"); _ = q5.agentWrite(title: "A", body: "two", append: true)
    check("S5 append after a trailing newline adds one more to make a blank line", q5.note("A")!.text == "one\n\ntwo")
    _ = q5.agentWrite(title: "A", body: "", append: true); check("S5 appending nothing changes nothing", q5.note("A")!.text == "one\n\ntwo")
    _ = q5.agentWrite(title: "B", body: "x\n\n"); _ = q5.agentWrite(title: "B", body: "y", append: true); check("S5 append after a blank line adds none", q5.note("B")!.text == "x\n\ny")
    check("S6 [[ ]] is not a link and makes no note", links(in: "see [[ ]] and [[   ]]").isEmpty && { let m = fresh(); m.follow(" "); return m.notes.count == 7 }())
    let q7 = fresh("select:Home,write"); q7.type(String(repeating: "x", count: Limits.text + 1), at: 0)
    check("S7 over the limit is a failed state at once and keeps its message while typing on", q7.draft?.state == .failed && q7.banner?.contains("200,000") == true)
    q7.type(String(repeating: "x", count: Limits.text + 5), at: 1); check("S7 still there after another keystroke", q7.banner?.contains("200,000") == true && q7.draft?.state == .failed)
    check("S8 the rename sheet counts the notes it will change", fresh().renameImpact("Launch plan") == 4 && fresh().renameImpact("Home") == 0)
    check("S9 the too-long link message names the problem", { let m = fresh(); m.follow(String(repeating: "x", count: 121)); return m.banner?.contains("link’s title") == true }())
    check("S10 stories: the unsaved conflict text says what Keep Mine replaces", conflictBanner.contains("Keep Mine replaces their version"))
    let gdata = graph(of: sampleNotes() + extraNotes())
    for (n, w, h) in [("1000x660 window (card 367x520)", 367.0, 520.0), ("iPhone 393x852 (card 361x700)", 361.0, 700.0), ("minimum 360x420 (card 328x300)", 328.0, 300.0)] { print("INFO graph label overlaps, \(n): \(labelOverlaps(gdata, width: w, height: h))") }
    // layout, state, misc
    check("NAV an open note is always in the list", { let m = fresh("select:Home"); m.chooseLibrary(.bookmarked); return m.selected == "Home" }() && { let m = fresh("select:Home"); m.chooseLibrary(.tag("project")); return m.selected == nil }())
    check("NAV choosing a note hides the overlay sidebar", { let m = fresh(); m.sidebarOverlay = true; m.openNote("Home"); return !m.sidebarOverlay }())
    check("NAV switching notebook clears the search", { let m = fresh(); m.query = "x"; m.switchNotebook(1); return m.query.isEmpty }())
    check("NAV copy confirms", { pasteboardEnabled = false; let m = fresh("select:Home"); m.copy(m.open!.text); return m.copied }())
    check("NAV Write for a note with a failed save is not left by Read", { let m = fresh("select:Home,write,hostdown"); m.type("x"); m.setMode(.read); return m.mode == .write }())
    check("MD the empty notebook has no tags and no graph", fresh("empty").tagCounts.isEmpty && graph(of: fresh("empty").notes).titles.isEmpty)
    // Overflow (NFR, decision 012): what the engine and the layout rules decide. Text wrapping inside a box is the platform's;
    // it is shown in the long-content images and cannot be measured here (no window, no layout pass).
    let lcNote = longNotes()[0], wideNote = longNotes()[1]
    let lcBlocks = blocks(of: withoutTitleHeading(lcNote.text, title: lcNote.title)), wideBlocks = blocks(of: withoutTitleHeading(wideNote.text, title: wideNote.title))
    func isP(_ b: Block) -> Bool { if case .paragraph = b { return true }; return false }
    func isC(_ b: Block) -> Bool { if case .code = b { return true }; return false }
    func isT(_ b: Block) -> Bool { if case .table = b { return true }; return false }
    check("OVF the long-content note has a title at the limit and its notebook a name at the limit", longTitle.count == Limits.title && checkTitle(longTitle, others: []) == nil && longNotebook.count == Limits.notebook && checkNotebook(longNotebook, others: []) == nil)
    check("OVF it has a very long unbroken run, a long URL and a tag too long for any chip", lcNote.text.split(whereSeparator: { $0 == " " || $0 == "\n" }).map(\.count).max()! > 100 && lcNote.text.contains("https://example.com/docs/a/very/long") && Set(tags(of: lcNote.text)) == Set(["project", longTag]) && longTag.count > 60)
    check("OVF the long-content text and the long search are within the limits", lcNote.text.count < Limits.text && longQuery.count <= Limits.query && longQuery.count > 100)
    check("OVF prose, headings, task lists and quotes wrap", lcBlocks.contains(where: isP) && lcBlocks.contains { if case .heading = $0 { return true }; return false } && lcBlocks.contains { if case .list = $0 { return true }; return false } && lcBlocks.contains { if case .quote = $0 { return true }; return false } && lcBlocks.allSatisfy { $0.overflow == .wrap })
    check("OVF a fenced code block scrolls inside its box", wideBlocks.filter(isC).count == 1 && wideBlocks.filter(isC).allSatisfy { $0.overflow == .scrollInside })
    check("OVF a table is one block that scrolls inside its box, its lines kept together in order", wideBlocks.filter(isT).count == 1 && wideBlocks.filter(isT).allSatisfy { $0.overflow == .scrollInside } && { if case .table(let t)? = wideBlocks.first(where: isT) { return t.components(separatedBy: "\n").count == 3 && t.hasPrefix("| Name") } else { return false } }())
    check("OVF the prose around them wraps", wideBlocks.filter(isP).count == 2 && wideBlocks.filter(isP).allSatisfy { $0.overflow == .wrap })
    check("OVF the table row and the code line are wider than a phone's measure (so they must scroll)", ScrollBox(text: "| nightly-integration | platform | 2026-11-30 02:00 | 41m12s | passed | none |").lineWidth > 330 && ScrollBox(text: "let result = try await client.send(request, retries: 3, timeout: .seconds(30), headers: [:])").lineWidth > 330)
    check("OVF a pipe inside a wiki link is not a table, and a table ends and starts around a paragraph", blocks(of: "[[a|b]] text").allSatisfy { !isT($0) } && blocks(of: "text\n| a | b |\n| - | - |\nmore").map { isP($0) ? "p" : isT($0) ? "t" : "?" } == ["p", "t", "p"])
    let chipRows = flowPlacement(widths: [400, 90, 70], container: 300)
    check("OVF a chip wider than its row is cut to the row", chipRows.cells[0].w == 300 && chipRows.cells.allSatisfy { $0.x + $0.w <= 300 } && chipRows.width <= 300)
    check("OVF chips wrap onto further rows (the cut chip takes a row; the next two share the second)", chipRows.rows == 2 && chipRows.cells.map(\.row) == [0, 1, 1] && flowPlacement(widths: [90, 70, 60], container: 300).rows == 1)
    check("OVF no chip row is ever wider than its container, at any width", [360, 330, 300, 200, 100].allSatisfy { w in let p = flowPlacement(widths: [400, 123, 77, 250, 41], container: CGFloat(w)); return p.cells.allSatisfy { $0.x + $0.w <= CGFloat(w) + 0.001 } && p.width <= CGFloat(w) + 0.001 })
    check("OVF longcontent opens the long note in a notebook with the long name", { let m = fresh("longcontent"); return m.selected == longTitle && m.book.name == longNotebook && m.notes.count == 14 && m.column == .detail && m.mode == .read }())
    check("OVF longcontent-code opens the wide note", { let m = fresh("longcontent-code"); return m.selected == wideTitle && m.mode == .read }())
    check("OVF the long tag stays whole in the sidebar's data (the row cuts it, the note keeps it)", fresh("longcontent").tagCounts.contains { $0.name == longTag && $0.count == 1 })
    check("OVF a long search finds nothing and keeps its whole query (the field cuts the start, the message wraps)", { let m = fresh("longcontent,longsearch"); return m.query == longQuery && m.visible.isEmpty && m.searching }())
    check("OVF the long-content note's wiki links resolve (the long label is only a label)", links(in: lcNote.text).count == 2 && links(in: lcNote.text).contains { $0.target == "Glossary" && ($0.shown?.count ?? 0) > 60 })
    print("INFO overflow: wrapping inside a box and cutting with an ellipsis are the platform's and are checked by image; the self-test asserts which blocks wrap or scroll, the chip placement at five widths and the fixtures")
    for (n, a) in [("light", NSAppearance.Name.aqua), ("dark", NSAppearance.Name.darkAqua)] {
        for (i, tile) in Tok.palette.enumerated() {
            let g = Tok.glyph(on: tile, a); let r = contrast(g, tile, a)
            check("NFR \(n) tile \(i) glyph >= 3 (graphic)", r >= 3)
        }
    }
    for (n, a) in [("light", NSAppearance.Name.aqua), ("dark", NSAppearance.Name.darkAqua)] {
        let hl = flat(Tok.highlight, over: Tok.bgGroupedElevated, a)
        let pairs: [(String, NSColor, NSColor)] = [
            ("label/grouped", Tok.label, Tok.bgGroupedElevated), ("label2/grouped", Tok.label2, Tok.bgGroupedElevated),
            ("label2/row", Tok.label2, Tok.bgGroupedElevated2), ("label2/elevated", Tok.label2, Tok.bgElevated),
            ("tint/grouped", Tok.tint, Tok.bgGroupedElevated), ("tint/row", Tok.tint, Tok.bgGroupedElevated2), ("tint/elevated", Tok.tint, Tok.bgElevated),
            ("red/row", Tok.red, Tok.bgGroupedElevated2), ("red/elevated", Tok.red, Tok.bgElevated), ("red/grouped", Tok.red, Tok.bgGroupedElevated),
            ("white/tint-fill", .white, Tok.tintFill),
            ("star/row", Tok.star, Tok.bgGroupedElevated2), ("star/grouped", Tok.star, Tok.bgGroupedElevated),
            ("label/highlight (30% amber over grouped)", Tok.label, hl),
            ("label2/missing link on grouped", Tok.label2, Tok.bgGroupedElevated),
            ("label2/graph dot outline on the graph card", Tok.label2, Tok.bgGroupedElevated2),
            ("label on menu surface (bgTertiary)", Tok.label, Tok.bgTertiary), ("red on menu surface", Tok.red, Tok.bgTertiary),
            ("label2/search field (fill4 over grouped)", Tok.label2, flat(Tok.fill4, over: Tok.bgGroupedElevated, a)),
            ("label/code chip (fill4 over elevated)", Tok.label, flat(Tok.fill4, over: Tok.bgElevated, a)),
            ("label/chip (fill3 over grouped)", Tok.label, flat(Tok.fill3, over: Tok.bgGroupedElevated, a)),
            ("label/chip in the note (fill3 over the primary ground)", Tok.label, flat(Tok.fill3, over: Tok.bgElevated, a)),
            ("label/highlight in the note (30% amber over the primary ground)", Tok.label, flat(Tok.highlight, over: Tok.bgElevated, a)),
            ("label2/missing link in the note (primary ground)", Tok.label2, Tok.bgElevated),
            ("label/note text on the primary ground", Tok.label, Tok.bgElevated),
            ("label2/Linked-from subtitle on the secondary card", Tok.label2, Tok.bgSecondary), ("label/Linked-from title on the secondary card", Tok.label, Tok.bgSecondary), ("tint/secondary card", Tok.tint, Tok.bgSecondary),
            ("label/switcher first row (fill4 over row)", Tok.label, flat(Tok.fill4, over: Tok.bgGroupedElevated2, a)),
        ]
        for (name, fg, bg) in pairs {
            let r = contrast(fg, bg, a); print(String(format: "INFO %@ %@ %.2f", n, name, r))
            check("NFR \(n) \(name) >= 4.5", r >= 4.5)
        }
        let g3 = contrast(Tok.label2, Tok.bgGroupedElevated2, a); check("NFR \(n) graph lines (label2) on the graph card >= 3 (graphic)", g3 >= 3)
        let star = contrast(Tok.star, Tok.bgGroupedElevated2, a); check("NFR \(n) star glyph >= 3 (graphic)", star >= 3)
        let mk = contrast(Tok.tint, flat(Tok.fill4, over: Tok.bgGroupedElevated2, a), a); print(String(format: "INFO %@ tint glyph on the marked switcher row %.2f", n, mk)); check("NFR \(n) tint glyph on the marked switcher row >= 3 (graphic)", mk >= 3)
    }
    // Standard controls are drawn as iPadOS draws them: no contrast-driven stroke or darker fill. Where Apple's own control
    // is under 3:1, the figure is MEASURED here and reported as a known limit; it is neither asserted nor counted as a pass.
    for (n, a) in [("light", NSAppearance.Name.aqua), ("dark", NSAppearance.Name.darkAqua)] {
        let well = flat(Tok.fill2, over: Tok.bgGroupedElevated, a)
        print(String(format: "MEASURED known limit %@ segmented selected thumb against its well on the primary ground (note pane) %.2f (standard control, 3:1 not met)", n, contrast(Tok.thumb, flat(Tok.fill2, over: Tok.bgElevated, a), a)))
        print(String(format: "MEASURED known limit %@ segmented selected thumb against its well %.2f (standard control, 3:1 not met)", n, contrast(Tok.thumb, well, a)))
        print(String(format: "MEASURED known limit %@ navigating chevron (label3) on the row %.2f (standard glyph, 3:1 not met)", n, contrast(Tok.label3, Tok.bgGroupedElevated2, a)))
        let tl = Tok.palette.map { contrast($0, Tok.tintFill, a) }
        print(String(format: "MEASURED known limit %@ note tile against the selected-row fill (no ring, selection is the row highlight alone): %.2f to %.2f over the ten tile colours, %d of 10 under 3:1", n, tl.min()!, tl.max()!, tl.filter { $0 < 3 }.count))
        print(String(format: "MEASURED known limit %@ navigating chevron (label3) on the grouped ground (sidebar and phone list) %.2f (standard glyph, 3:1 not met)", n, contrast(Tok.label3, Tok.bgGroupedElevated, a)))
    }
    print(ok ? "ALL PASS (\(count) checks)" : "SOME FAILED (\(count) checks)")
    return ok
}

// MARK: - Entry

func argument(_ name: String) -> String? {
    let a = CommandLine.arguments
    guard let i = a.firstIndex(of: name), i + 1 < a.count else { return nil }
    return a[i + 1]
}

@MainActor func renderGrab(to path: String) -> Bool {
    let parts = (argument("--size") ?? "1000x660").split(separator: "x").compactMap { Double($0) }
    guard parts.count == 2 else { return false }
    let view = NotebooksView(script: argument("--keys") ?? "select:Launch plan")
        .frame(width: parts[0], height: parts[1])
        .environment(\.colorScheme, argument("--appearance") == "dark" ? .dark : .light)
    let renderer = ImageRenderer(content: view)
    renderer.scale = 2
    guard let tiff = renderer.nsImage?.tiffRepresentation, let rep = NSBitmapImageRep(data: tiff),
          let png = rep.representation(using: .png, properties: [:]) else { return false }
    return (try? png.write(to: URL(fileURLWithPath: path))) != nil
}

@main
struct NotebooksApp: App {
    init() {
        if CommandLine.arguments.contains("--selftest") { exit(MainActor.assumeIsolated { selfTest() } ? 0 : 1) }
        if let out = argument("--render") { exit(MainActor.assumeIsolated { renderGrab(to: out) } ? 0 : 1) }
        NSApplication.shared.setActivationPolicy(.regular)
        DispatchQueue.main.async { NSApplication.shared.activate(ignoringOtherApps: true) }
    }
    var body: some Scene {
        WindowGroup("Notebooks") {
            NotebooksView(script: argument("--keys") ?? "select:Launch plan").frame(minWidth: 360, minHeight: 420)
        }
        .defaultSize(width: 1000, height: 660)
    }
}
