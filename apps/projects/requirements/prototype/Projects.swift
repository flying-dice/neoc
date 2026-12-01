// Projects: a single-file SwiftUI prototype of the Projects window (designs/002-projects-window.md).
//
// Build and run (macOS 14 or later):
//   swiftc -parse-as-library -swift-version 5 -O Projects.swift -o /tmp/Projects && /tmp/Projects
// Check the story criteria without a window:
//   /tmp/Projects --selftest
// Render a screen grab at an exact size, with no window (used by the swift-prototypes capture script):
//   /tmp/Projects --render out.png --size 980x640 --appearance dark --keys 'many,project:WEB,tab:board'
//
// `--keys` is a comma-separated script of states, applied in order. Tokens:
//   many (three sample projects) | empty (no projects) | project:<KEY> | tab:board|issues|pages
//   | issue:<WEB-3> | page:<title> | col:sidebar|content|detail (narrow windows) | sidebar (intermediate widths)
//   | adding:<text> | drag:<WEB-3>><todo|doing|done> | moved | menu:project|page|card:<WEB-3> | pick:status|type|priority
//   | edit | edit-dirty | edit-stale | newpage | discard | newproject | newproject-error | newproject-name-error
//   | delete-project | delete-issue | delete-page | banner | loadfail
//   | blank (adds an empty project, Garden Planner, and opens it)
//   | longcontent (adds a project whose names, titles, pages and code are wider than the screen, and opens its Board)
//   | longissue | longpage | longedit (open the long project's first issue, its long page, or that page in the editor)
//
// Built from the vault's stories, decisions and index, and the vos ui-styleguide (tokens, type ramp, rule ids in
// comments). Colours are the tokens in packages/ui/src/styles/tokens.css, written out here because SwiftUI cannot read
// CSS. Sizes are the type ramp in points. The vos font (Inter) is replaced by the system font. In --render, text
// fields, text editors, scroll views and drag gestures are static stand-ins (ImageRenderer cannot draw AppKit
// controls or run gestures); the live window uses real TextField, TextEditor, ScrollView, draggable and dropDestination.
// Drag between columns was NOT exercised: it needs a window and a pointer.

import SwiftUI
import AppKit

// MARK: - Engine (no UI, so --selftest can drive it)

struct Fail: Error, Equatable { var message: String }
typealias R<T> = Result<T, Fail>
extension Result where Failure == Fail { var message: String? { if case .failure(let f) = self { return f.message }; return nil } }

enum Status: String, CaseIterable {
    case todo, doing, done
    var title: String { switch self { case .todo: "To Do"; case .doing: "In Progress"; case .done: "Done" } }
    var symbol: String { switch self { case .todo: "circle"; case .doing: "circle.lefthalf.filled"; case .done: "checkmark.circle.fill" } }
}
enum IssueType: String, CaseIterable {
    case task, bug, story
    var title: String { rawValue.capitalized }
    var symbol: String { switch self { case .task: "checkmark.square"; case .bug: "ladybug"; case .story: "bookmark" } }
}
enum Priority: String, CaseIterable {
    case low, medium, high
    var title: String { rawValue.capitalized }
    var symbol: String { switch self { case .low: "arrow.down"; case .medium: "equal"; case .high: "arrow.up" } }
    var rank: Int { switch self { case .low: 0; case .medium: 1; case .high: 2 } }
}

struct Issue: Equatable {
    var n: Int; var title: String; var desc = ""; var type = IssueType.task; var priority = Priority.medium
    var status = Status.todo; var updated = 0
}
struct Page: Equatable { var id: Int; var parent: Int?; var title: String; var body: String; var updated: Int }
struct Project: Equatable {
    var key: String; var name: String; var colour: Int
    var issues: [Issue] = []; var pages: [Page] = []
    var nextIssue = 1; var nextPage = 1
    func issueKey(_ i: Issue) -> String { "\(key)-\(i.n)" }
}

enum Limits { static let name = 60, key = 5, issueTitle = 200, issueDesc = 5000, pageTitle = 120, pageBody = 20_000 }
let colourNames = ["Blue", "Purple", "Orange", "Green", "Pink", "Teal", "Indigo", "Red"]
let minute = 1   // the prototype's clock counts minutes
func ago(_ m: Int) -> String {
    switch m {
    case ..<1: return "just now"
    case 1: return "1 minute ago"
    case 2..<60: return "\(m) minutes ago"
    case 60..<120: return "1 hour ago"
    case 120..<1440: return "\(m / 60) hours ago"
    case 1440..<2880: return "yesterday"
    default: return "\(m / 1440) days ago"
    }
}

/// A key suggested from a name: initials of two or more words, else the first three letters or digits. Always valid or empty.
func suggestKey(_ name: String) -> String {
    let words = name.split(whereSeparator: { !$0.isLetter && !$0.isNumber }).map(String.init)
    var k = words.count >= 2 ? words.prefix(5).compactMap { $0.first.map(String.init) }.joined() : String((words.first ?? "").prefix(3))
    k = k.uppercased().filter { $0.isASCII && ($0.isLetter || $0.isNumber) }
    while let f = k.first, !f.isLetter { k.removeFirst() }
    return k.count >= 2 ? k : ""
}
/// The suggestion, or the first free variant of it (WEB, WEB2, WEB3) when the key is already taken.
func freeKey(_ base: String, taken: [String]) -> String {
    if base.isEmpty || !taken.contains(base) { return base }
    for i in 2...99 { let c = String(base.prefix(5 - String(i).count)) + String(i); if !taken.contains(c) { return c } }
    return base
}
func validKey(_ k: String) -> Bool { k.range(of: "^[A-Z][A-Z0-9]{1,4}$", options: .regularExpression) != nil }

func norm(_ s: String) -> String { s.trimmingCharacters(in: .whitespacesAndNewlines).lowercased() }
func trim(_ s: String) -> String { s.trimmingCharacters(in: .whitespacesAndNewlines) }

struct AgentIssue: Equatable { var key: String; var title: String; var description: String; var type: String; var priority: String; var status: String }

struct Store: Equatable {
    var projects: [Project] = []
    var created = 0          // projects ever made: the colour rotation never repeats because of a delete
    var now = 10_000         // minutes

    // MARK: lookups
    func index(ofProject ref: String) -> R<Int> {
        let r = norm(ref)
        let byKey = projects.indices.filter { norm(projects[$0].key) == r }
        if byKey.count == 1 { return .success(byKey[0]) }          // an exact key always wins over a name
        let hits = projects.indices.filter { norm(projects[$0].key) == r || norm(projects[$0].name) == r }
        if hits.count > 1 { return .failure(Fail(message: "More than one project is called \(trim(ref)). Use its key.")) }
        guard let h = hits.first else { return .failure(Fail(message: "There is no project called \(trim(ref)).")) }
        return .success(h)
    }
    func find(issue key: String) -> (Int, Int)? {
        let k = norm(key)
        for (pi, p) in projects.enumerated() { if let ii = p.issues.firstIndex(where: { norm(p.issueKey($0)) == k }) { return (pi, ii) } }
        return nil
    }
    func projectIndex(key: String) -> Int? { projects.firstIndex { $0.key == key } }

    // MARK: projects (person only)
    func checkName(_ raw: String) -> String? { trim(raw).count > Limits.name ? "A name is at most \(Limits.name) characters." : nil }
    func checkKey(_ raw: String) -> String? {
        let k = raw.uppercased()
        if k.isEmpty { return nil }
        if !validKey(k) { return "A key is two to five letters or digits, a letter first, like WEB." }
        if projects.contains(where: { $0.key == k }) { return "Another project has the key \(k)." }
        return nil
    }
    func canAddProject(name: String, key: String) -> Bool { !trim(name).isEmpty && checkName(name) == nil && !key.isEmpty && checkKey(key) == nil }
    @discardableResult mutating func addProject(name: String, key: String) -> R<String> {
        guard canAddProject(name: name, key: key) else { return .failure(Fail(message: checkName(name) ?? checkKey(key) ?? "A project needs a name and a key.")) }
        let k = key.uppercased()
        projects.append(Project(key: k, name: trim(name), colour: created % 8)); created += 1
        return .success(k)
    }
    mutating func deleteProject(_ key: String) { projects.removeAll { $0.key == key } }

    // MARK: issues
    func board(_ p: Project, _ s: Status) -> [Issue] {
        p.issues.filter { $0.status == s }.sorted { ($0.priority.rank, $1.n) > ($1.priority.rank, $0.n) }   // high to low, then creation order
    }
    func list(_ p: Project) -> [Issue] { p.issues.sorted { $0.n < $1.n } }
    func open(_ p: Project) -> Int { p.issues.filter { $0.status != .done }.count }

    func checkIssueTitle(_ raw: String) -> String? { trim(raw).count > Limits.issueTitle ? "A title is at most \(Limits.issueTitle) characters." : nil }
    /// The person's quick add: title only, a medium task in To Do.
    mutating func quickAdd(project pi: Int, title: String) -> R<String> {
        let t = trim(title)
        if t.isEmpty { return .failure(Fail(message: "An issue needs a title.")) }
        if let e = checkIssueTitle(t) { return .failure(Fail(message: e)) }
        let n = projects[pi].nextIssue; projects[pi].nextIssue += 1
        projects[pi].issues.append(Issue(n: n, title: t, updated: now))
        return .success("\(projects[pi].key)-\(n)")
    }
    /// Changes only the fields given; a blank title reverts (nothing is written).
    mutating func update(_ key: String, title: String? = nil, desc: String? = nil, type: IssueType? = nil, priority: Priority? = nil, status: Status? = nil) -> R<Void> {
        guard let (pi, ii) = find(issue: key) else { return .failure(Fail(message: "There is no issue called \(key).")) }
        var i = projects[pi].issues[ii]; let before = i
        if let t = title { let v = trim(t); if !v.isEmpty { if let e = checkIssueTitle(v) { return .failure(Fail(message: e)) }; i.title = v } }
        if let d = desc { if d.count > Limits.issueDesc { return .failure(Fail(message: "A description is at most \(Limits.issueDesc.formatted()) characters.")) }; i.desc = d }
        if let t = type { i.type = t }; if let p = priority { i.priority = p }; if let s = status { i.status = s }
        if i != before { i.updated = now; projects[pi].issues[ii] = i }
        return .success(())
    }
    mutating func deleteIssue(_ key: String) { if let (pi, ii) = find(issue: key) { projects[pi].issues.remove(at: ii) } }

    // MARK: pages
    func flat(_ p: Project) -> [(page: Page, depth: Int)] {
        func walk(_ parent: Int?, _ d: Int) -> [(Page, Int)] {
            p.pages.filter { $0.parent == parent }.sorted { $0.id < $1.id }.flatMap { [($0, d)] + walk($0.id, d + 1) }
        }
        return walk(nil, 0).map { (page: $0.0, depth: $0.1) }
    }
    func descendants(_ p: Project, of id: Int) -> [Int] { p.pages.filter { $0.parent == id }.flatMap { [$0.id] + descendants(p, of: $0.id) } }
    func checkPageTitle(_ raw: String) -> String? { trim(raw).count > Limits.pageTitle ? "A title is at most \(Limits.pageTitle) characters." : nil }
    @discardableResult mutating func addPage(project pi: Int, title: String, parent: Int? = nil, body: String = "") -> R<Int> {
        let t = trim(title)
        if t.isEmpty { return .failure(Fail(message: "A page needs a title.")) }
        if let e = checkPageTitle(t) { return .failure(Fail(message: e)) }
        let id = projects[pi].nextPage; projects[pi].nextPage += 1
        projects[pi].pages.append(Page(id: id, parent: parent, title: t, body: body, updated: now))
        return .success(id)
    }
    mutating func savePage(project pi: Int, id: Int, title: String, body: String) -> R<Void> {
        let t = trim(title)
        if t.isEmpty { return .failure(Fail(message: "A page needs a title.")) }
        if let e = checkPageTitle(t) { return .failure(Fail(message: e)) }
        if body.count > Limits.pageBody { return .failure(Fail(message: "A page is at most \(Limits.pageBody.formatted()) characters.")) }
        guard let j = projects[pi].pages.firstIndex(where: { $0.id == id }) else { return .failure(Fail(message: "This page was deleted elsewhere, so it can’t be saved. Copy your text, then discard.")) }
        projects[pi].pages[j].title = t; projects[pi].pages[j].body = body; projects[pi].pages[j].updated = now
        return .success(())
    }
    /// Deletes a page and everything under it; returns how many pages went.
    @discardableResult mutating func deletePage(project pi: Int, id: Int) -> Int {
        let gone = Set([id] + descendants(projects[pi], of: id)); projects[pi].pages.removeAll { gone.contains($0.id) }; return gone.count
    }

    // MARK: agent operations (proposals: by project name or key, case-insensitive; plain-sentence failures)
    func asAgent(_ p: Project, _ i: Issue) -> AgentIssue {
        AgentIssue(key: p.issueKey(i), title: i.title, description: i.desc, type: i.type.rawValue, priority: i.priority.rawValue, status: i.status.rawValue)
    }
    func listIssues(project: String? = nil, status: String? = nil) -> R<(issues: [AgentIssue], projects: [(key: String, name: String)])> {
        var picked = projects
        if let ref = project, !trim(ref).isEmpty { switch index(ofProject: ref) { case .success(let i): picked = [projects[i]]; case .failure(let f): return .failure(f) } }
        var st: Status? = nil
        if let s = status, !trim(s).isEmpty { guard let v = Status(rawValue: norm(s)) else { return .failure(Fail(message: "A status is todo, doing or done.")) }; st = v }
        let issues = picked.flatMap { p in list(p).filter { st == nil || $0.status == st }.map { asAgent(p, $0) } }
        return .success((issues, picked.map { ($0.key, $0.name) }))
    }
    mutating func agentAddIssue(project: String, title: String, description: String = "", type: String? = nil, priority: String? = nil) -> R<AgentIssue> {
        let pi: Int; switch index(ofProject: project) { case .success(let i): pi = i; case .failure(let f): return .failure(f) }
        let t = trim(title)
        if t.isEmpty { return .failure(Fail(message: "An issue needs a title.")) }
        var ty = IssueType.task, pr = Priority.medium
        if let v = type, !trim(v).isEmpty { guard let x = IssueType(rawValue: norm(v)) else { return .failure(Fail(message: "A type is task, bug or story.")) }; ty = x }
        if let v = priority, !trim(v).isEmpty { guard let x = Priority(rawValue: norm(v)) else { return .failure(Fail(message: "A priority is low, medium or high.")) }; pr = x }
        if let e = checkIssueTitle(t) { return .failure(Fail(message: e)) }
        if description.count > Limits.issueDesc { return .failure(Fail(message: "A description is at most \(Limits.issueDesc.formatted()) characters.")) }
        let n = projects[pi].nextIssue; projects[pi].nextIssue += 1
        let i = Issue(n: n, title: t, desc: description, type: ty, priority: pr, status: .todo, updated: now)   // always starts in To Do
        projects[pi].issues.append(i)
        return .success(asAgent(projects[pi], i))
    }
    mutating func agentMove(key: String, status: String) -> R<AgentIssue> {
        guard let (pi, ii) = find(issue: key) else { return .failure(Fail(message: "There is no issue called \(trim(key)).")) }
        guard let s = Status(rawValue: norm(status)) else { return .failure(Fail(message: "A status is todo, doing or done.")) }
        _ = update(projects[pi].issueKey(projects[pi].issues[ii]), status: s)
        return .success(asAgent(projects[pi], projects[pi].issues[ii]))
    }
    func pages(named title: String, in p: Project) -> [Page] { p.pages.filter { norm($0.title) == norm(title) } }
    func listPages(project: String) -> R<[(title: String, parent: String, updated: Int)]> {
        switch index(ofProject: project) {
        case .failure(let f): return .failure(f)
        case .success(let i):
            let p = projects[i]
            return .success(flat(p).map { r in (title: r.page.title, parent: p.pages.first { x in x.id == r.page.parent }?.title ?? "", updated: r.page.updated) })
        }
    }
    func readPage(project: String, title: String) -> R<Page> {
        switch index(ofProject: project) {
        case .failure(let f): return .failure(f)
        case .success(let i):
            let hits = pages(named: title, in: projects[i])
            if hits.count > 1 { return .failure(Fail(message: "More than one page is called \(trim(title)) in \(projects[i].name).")) }
            guard let h = hits.first else { return .failure(Fail(message: "There is no page called \(trim(title)) in \(projects[i].name).")) }
            return .success(h)
        }
    }
    /// Upsert by title: an existing page has its body replaced (and `created` is false); a new one is made under `under`.
    mutating func writePage(project: String, title: String, body: String, under: String? = nil) -> R<(project: String, title: String, created: Bool)> {
        let pi: Int; switch index(ofProject: project) { case .success(let i): pi = i; case .failure(let f): return .failure(f) }
        let t = trim(title)
        if t.isEmpty { return .failure(Fail(message: "A page needs a title.")) }
        if let e = checkPageTitle(t) { return .failure(Fail(message: e)) }
        if body.count > Limits.pageBody { return .failure(Fail(message: "A page is at most \(Limits.pageBody.formatted()) characters.")) }
        let hits = pages(named: t, in: projects[pi])
        if hits.count > 1 { return .failure(Fail(message: "More than one page is called \(t) in \(projects[pi].name).")) }
        if let h = hits.first {
            _ = savePage(project: pi, id: h.id, title: h.title, body: body)
            return .success((projects[pi].name, h.title, false))
        }
        var parent: Int? = nil
        if let u = under, !trim(u).isEmpty {
            let ps = pages(named: u, in: projects[pi])
            if ps.count > 1 { return .failure(Fail(message: "More than one page is called \(trim(u)) in \(projects[pi].name).")) }
            guard let p = ps.first else { return .failure(Fail(message: "There is no page called \(trim(u)) in \(projects[pi].name).")) }
            parent = p.id
        }
        _ = addPage(project: pi, title: t, parent: parent, body: body)
        return .success((projects[pi].name, t, true))
    }
}

/// Sample data. Times are minutes before `now`.
func sampleStore() -> Store {
    var s = Store()
    s.addProject(name: "Website", key: "WEB"); s.addProject(name: "Mobile App", key: "APP"); s.addProject(name: "Home Lab", key: "LAB")
    func add(_ k: String, _ title: String, _ st: Status, _ pr: Priority, _ ty: IssueType, _ d: String = "", ago m: Int = 30) {
        let pi = s.projectIndex(key: k)!; _ = s.quickAdd(project: pi, title: title)
        let key = "\(k)-\(s.projects[pi].nextIssue - 1)"
        _ = s.update(key, desc: d, type: ty, priority: pr, status: st)
        let ii = s.projects[pi].issues.count - 1; s.projects[pi].issues[ii].updated = s.now - m
    }
    add("WEB", "Fix the footer links", .todo, .high, .bug, "The Privacy and Terms links in the footer both open the home page.", ago: 12)
    add("WEB", "Write the pricing copy", .todo, .medium, .task, "Three tiers, one sentence each.", ago: 190)
    add("WEB", "Choose a hero image", .todo, .low, .story, "", ago: 2900)
    add("WEB", "Move the blog to the new template", .doing, .high, .story, "Keep old URLs working.", ago: 45)
    add("WEB", "Compress the team photos", .doing, .medium, .task, "", ago: 600)
    add("WEB", "Set up analytics", .done, .medium, .task, "", ago: 4400)
    add("WEB", "Register the domain", .done, .low, .task, "", ago: 9000)
    add("APP", "Crash when opening settings offline", .todo, .high, .bug, "", ago: 70)
    add("APP", "Dark mode for the onboarding screens", .doing, .medium, .story, "", ago: 300)
    add("APP", "Update the app icon", .done, .low, .task, "", ago: 1700)
    add("LAB", "Replace the failing disk in the NAS", .todo, .high, .task, "", ago: 5)
    func page(_ k: String, _ title: String, under: String? = nil, _ body: String, ago m: Int) {
        _ = s.writePage(project: k, title: title, body: body, under: under)
        let pi = s.projectIndex(key: k)!; let j = s.projects[pi].pages.firstIndex { $0.title == title }!; s.projects[pi].pages[j].updated = s.now - m
    }
    page("WEB", "Design", "The site should feel calm and quick. We use **two** typefaces and one accent colour.\n\n## Principles\n- Say less, and mean it\n- One action per screen\n- Keep the footer honest\n\nSee the pages under this one for details.", ago: 25)
    page("WEB", "Colours", under: "Design", "The accent is a deep blue. Body text is near black.\n\n- Accent: blue\n- Surface: white\n- Danger: red", ago: 130)
    page("WEB", "Typography", under: "Design", "Headlines are semibold. Body text is 17 points.", ago: 3000)
    page("WEB", "Launch plan", "Soft launch on a Tuesday, then tell the newsletter.\n\n## Steps\n- Freeze copy\n- Run the link checker\n- Switch DNS", ago: 800)
    page("WEB", "Notes", "Ideas to sort later.", ago: 7000)
    page("APP", "Release checklist", "# Release checklist\n- Bump the version\n- Archive\n- Upload", ago: 400)
    return s
}

/// A project whose content does not fit: a 60-character name (the limit), a key of five, a 180-character issue title with a URL in
/// it, a title that is one 120-character word, a 200-character-class title, a description with a long address and an unbroken run,
/// pages with 116- and 120-character titles, and a body with a very long unbroken line, a long URL and a wide code block.
/// Shown by `--keys longcontent`.
let longKey = "LONGK"
let longProjectName = "The Quarterly Website Redesign And Migration Programme 2027."
let longIssueTitle = "Intermittent failure when the checkout page loads https://example.com/shop/checkout/step-two/payment/confirm?session=abcdef0123456789abcdef0123456789 and the footer links disappear"
let longWordTitle = String(repeating: "Unbroken", count: 15) + " title with no spaces at all in the first word"
let longPlainTitle = "Rewrite the onboarding emails so that each one says what happens next, who to ask, and how long it will take, in plain words that a new customer can follow without a call"
let longUnbroken = String(repeating: "Unbroken", count: 14)
let longURL = "https://example.com/docs/a/very/long/path/without/any/break/in/it/at/all/and/more/and/more/and/more/please"
let longCode = "let result = try await client.send(request, retries: 3, timeout: .seconds(30), headers: [\"X-Trace\": traceID, \"X-Tenant\": tenantID])"
let longPageTitle = "Quarterly planning notes for the website redesign and the migration of the blog to the new template and hosting 2027"
let longSubpageTitle = "Decisions about the footer, the cookie banner, the pricing page and the redirect map for every address we published"
let longPageBody = "# A long unbroken line\n\(longUnbroken) ends here.\n\nRead \(longURL).\n\n## Steps\n- First, a bullet with an unbroken word: \(longUnbroken)\n- Then a plain bullet\n\n```\n\(longCode)\n```\n\nThe code above keeps its line and scrolls inside its box; this text wraps."
extension Store {
    /// Adds the long-content project to a store (names and sizes are within the limits: only the width is the problem).
    mutating func addLongProject() {
        guard case .success(let k) = addProject(name: longProjectName, key: longKey), let pi = projectIndex(key: k) else { return }
        func issue(_ title: String, _ st: Status, _ pr: Priority, _ ty: IssueType, _ d: String = "") {
            _ = quickAdd(project: pi, title: title)
            _ = update("\(k)-\(projects[pi].nextIssue - 1)", desc: d, type: ty, priority: pr, status: st)
        }
        issue(longIssueTitle, .todo, .high, .bug, "Steps: open the checkout, pick express shipping, then reload. The log shows \(longURL) and then nothing. \(longUnbroken)")
        issue("Short one", .todo, .medium, .task, "A short description.")
        issue(longWordTitle, .doing, .medium, .task, "")
        issue(longPlainTitle, .doing, .low, .story, "")
        issue("Done and dusted", .done, .low, .task, "")
        if case .success(let id) = addPage(project: pi, title: longPageTitle, body: longPageBody) {
            _ = addPage(project: pi, title: longSubpageTitle, parent: id, body: "Short body.")
        }
        _ = addPage(project: pi, title: "Notes", body: "Ideas to sort later.")
    }
}
enum Block: Equatable { case heading(Int, String), paragraph(String), bullets([String]), code(String) }
/// What each kind of content does when it is wider than its box (NFR "No sideways overflow", decision 011). The views take their
/// line limits from here, so the self-test asserts the rule the screens draw. Nothing ever widens the page.
enum Fit: Equatable {
    case wrap                      // prose: wraps wherever it must, inside a word or URL with no break
    case ellipsis(lines: Int)      // names, keys and titles in rows, cards and the bar: cut with an ellipsis after this many lines
    case scrollInside              // code, as rendered when a page is read: it keeps its lines and scrolls inside its own box
    var lines: Int? { if case .ellipsis(let n) = self { return n }; return nil }
    static let projectName = Fit.ellipsis(lines: 1)     // the sidebar row and the project header
    static let boardCardTitle = Fit.ellipsis(lines: 3)
    static let issueRowTitle = Fit.ellipsis(lines: 2)
    static let pageRowTitle = Fit.ellipsis(lines: 1)    // and its "In Parent › Child" line, cut in the middle so the child shows
    static let alertTitle = Fit.ellipsis(lines: 3)      // a long title in "Delete “…”?", cut in the middle
}
extension Block { var fit: Fit { if case .code = self { return .scrollInside }; return .wrap } }
/// A small Markdown block parser for the preview: headings, bullet lists, fenced code, paragraphs.
func blocks(of md: String) -> [Block] {
    var out: [Block] = [], para: [String] = [], items: [String] = [], code: [String] = [], inCode = false
    func flush() {
        if !para.isEmpty { out.append(.paragraph(para.joined(separator: " "))); para = [] }
        if !items.isEmpty { out.append(.bullets(items)); items = [] }
    }
    for line in md.components(separatedBy: "\n") {
        if line.hasPrefix("```") { if inCode { out.append(.code(code.joined(separator: "\n"))); code = [] } else { flush() }; inCode.toggle(); continue }
        if inCode { code.append(line); continue }
        let t = line.trimmingCharacters(in: .whitespaces)
        if t.isEmpty { flush(); continue }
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

// MARK: - Window state (still no views)

enum Col { case sidebar, content, detail }
enum Tab: Int { case board, issues, pages
    var title: String { switch self { case .board: "Board"; case .issues: "Issues"; case .pages: "Pages" } }
}
enum Detail: Equatable { case issue(String), page(Int) }
enum Overlay: Equatable { case project, page(Int), card(String), pick(PickKind) }
enum PickKind: Equatable { case status, type, priority }
enum Ask: Equatable { case deleteProject(String), deleteIssue(String), deletePage(Int) }

struct ProjectForm: Equatable {
    var name = ""; var key = ""; var keyTouched = false
    mutating func setName(_ n: String, taken: [String] = []) { name = n; if !keyTouched { key = freeKey(suggestKey(n), taken: taken) } }
    var dirty: Bool { !name.isEmpty || !key.isEmpty }
    mutating func setKey(_ k: String) { key = String(k.uppercased().filter { !$0.isWhitespace }.prefix(Limits.key)); keyTouched = true }
}
struct PageDraft: Equatable {
    var project: String; var id: Int; var title: String; var body: String; var origTitle: String; var origBody: String; var isNew = false
    var remoteChanged = false
    var dirty: Bool { title != origTitle || body != origBody }
    var canSave: Bool { dirty && !trim(title).isEmpty && trim(title).count <= Limits.pageTitle && body.count <= Limits.pageBody }
}
struct DragState: Equatable { var key: String; var over: Status? }

@MainActor final class Model: ObservableObject {
    @Published var store = sampleStore()
    @Published var selected: String?
    @Published var tab = Tab.board
    @Published var detail: Detail?
    @Published var cameFrom: Int?          // a page the detail was opened from (back button names it)
    @Published var column = Col.sidebar
    @Published var addText = ""            // the quick-add field of the Board and Issues tabs
    @Published var addError: String?
    @Published var subpageText = ""        // "New Page Under It"
    @Published var pageText = ""           // "New Page"
    @Published var form: ProjectForm?
    @Published var editor: PageDraft?
    @Published var ask: Ask?
    @Published var discard = false
    @Published var overlay: Overlay?
    @Published var banner: String?
    @Published var sidebarOverlay = false
    @Published var drag: DragState?
    @Published var undo: (key: String, from: Status, to: Status)?
    @Published var undoToken = 0
    @Published var loadFailed = false

    var project: Project? { selected.flatMap { k in store.projects.first { $0.key == k } } }
    var pi: Int? { selected.flatMap { store.projectIndex(key: $0) } }
    var issue: Issue? { if case .issue(let k) = detail, let (p, i) = store.find(issue: k) { return store.projects[p].issues[i] }; return nil }
    var page: Page? { if case .page(let id) = detail { return project?.pages.first { $0.id == id } }; return nil }

    func choose(_ key: String) { undo = nil; selected = key; tab = .board; detail = nil; cameFrom = nil; column = .content; sidebarOverlay = false; addText = ""; addError = nil }
    func show(_ t: Tab) { tab = t; detail = nil; cameFrom = nil; addText = ""; addError = nil }
    func openIssue(_ k: String) { detail = .issue(k); column = .detail }
    func openPage(_ id: Int, from: Int? = nil) { detail = .page(id); cameFrom = from; column = .detail }
    func back() {
        if case .page = detail, let c = cameFrom { openPage(c, from: project?.pages.first { $0.id == c }?.parent) ; return }
        detail = nil; cameFrom = nil; column = .content
    }
    func backTitle() -> String {
        if case .page = detail, let c = cameFrom, let t = project?.pages.first(where: { $0.id == c })?.title { return t }
        return tab.title
    }

    // Issues
    func submitIssue() {
        guard let pi, !trim(addText).isEmpty else { return }       // Return on an empty field does nothing
        switch store.quickAdd(project: pi, title: addText) {
        case .success: addText = ""; addError = nil; banner = nil
        case .failure(let f): addError = f.message       // the typed text stays (a failed add gives it back)
        }
    }
    func move(_ key: String, to s: Status) {
        guard let (p, i) = store.find(issue: key) else { return }
        let from = store.projects[p].issues[i].status
        guard from != s else { drag = nil; return }
        if case .success = store.update(key, status: s) { undo = (key, from, s); undoToken += 1; banner = nil } else { banner = "That issue couldn’t be moved." }
        drag = nil
    }
    /// Undo only while the card is still where the move put it: a change from elsewhere since then wins.
    func undoMove() {
        guard let u = undo else { return }
        if let (p, i) = store.find(issue: u.key), store.projects[p].issues[i].status == u.to { _ = store.update(u.key, status: u.from) }
        undo = nil
    }
    func updateIssue(_ key: String, title: String? = nil, desc: String? = nil, type: IssueType? = nil, priority: Priority? = nil, status: Status? = nil) {
        if case .failure(let f) = store.update(key, title: title, desc: desc, type: type, priority: priority, status: status) { banner = f.message } else { banner = nil }
    }
    func deleteIssue(_ k: String) { store.deleteIssue(k); ask = nil; detail = nil; column = .content }

    // Pages
    func submitPage(parent: Int? = nil) {
        guard let pi else { return }
        let text = parent == nil ? pageText : subpageText
        guard !trim(text).isEmpty else { return }
        switch store.addPage(project: pi, title: text, parent: parent) {
        case .success(let id):
            if parent == nil { pageText = "" } else { subpageText = "" }
            banner = nil; openPage(id, from: parent); startEdit(isNew: true)       // a new page opens straight into editing
        case .failure(let f): addError = f.message
        }
    }
    func startEdit(isNew: Bool = false) {
        guard let p = page else { return }
        editor = PageDraft(project: selected ?? "", id: p.id, title: p.title, body: p.body, origTitle: p.title, origBody: p.body, isNew: isNew)
    }
    func saveEditor() {
        guard let e = editor, e.canSave else { return }
        guard let pi = store.projectIndex(key: e.project) else { banner = "This project was deleted elsewhere, so the page can’t be saved. Copy your text, then discard."; return }
        switch store.savePage(project: pi, id: e.id, title: e.title, body: e.body) {
        case .success: editor = nil; banner = nil
        case .failure(let f): banner = f.message                 // the text stays
        }
    }
    func closeEditor() { editor = nil; discard = false; banner = nil }
    func cancelEditor() { if editor?.dirty == true { discard = true } else { closeEditor() } }
    func deletePage(_ id: Int) {
        guard let pi, let p = store.projects[pi].pages.first(where: { $0.id == id }) else { return }
        store.deletePage(project: pi, id: id); ask = nil
        if let par = p.parent, store.projects[pi].pages.contains(where: { $0.id == par }) { openPage(par, from: store.projects[pi].pages.first { $0.id == par }?.parent) }
        else { detail = nil; cameFrom = nil; column = .content }
    }
    func subpages(of id: Int) -> [Page] { (project?.pages ?? []).filter { $0.parent == id }.sorted { $0.id < $1.id } }

    // Projects
    func commitForm() {
        guard let f = form, store.canAddProject(name: f.name, key: f.key) else { return }
        if case .success(let k) = store.addProject(name: f.name, key: f.key) { form = nil; choose(k) }   // an invalid form stays open
    }
    func deleteProject(_ key: String) {
        store.deleteProject(key); ask = nil
        if selected == key { fallback() }
    }
    /// The open project vanished: show the first one, with a clean slate (no stale text, tab or undo from the old one).
    func fallback() {
        if let first = store.projects.first?.key { choose(first); column = .content } else { selected = nil; detail = nil; undo = nil; addText = ""; addError = nil; column = .sidebar }
    }
    /// What the host tells the window after an agent wrote, or a project vanished: keep the screen valid, never overwrite typing.
    func reconcile(remoteTouchedPage id: Int? = nil) {
        if let k = selected, store.projectIndex(key: k) == nil { fallback() }
        if let e = editor, let p = page, p.id == e.id, p.body != e.origBody || p.title != e.origTitle { editor?.remoteChanged = true }
        if detail != nil, issue == nil, page == nil { detail = nil; column = .content }
    }

    func apply(script: String) {
        for t in script.split(separator: ",").map(String.init) {
            let k = t.split(separator: ":", maxSplits: 1).first.map(String.init) ?? t
            let v = t.contains(":") ? String(t[t.index(after: t.firstIndex(of: ":")!)...]) : ""
            switch k {
            case "many": store = sampleStore(); if selected == nil { selected = "WEB" }
            case "blank": _ = store.addProject(name: "Garden Planner", key: "GDN"); choose("GDN"); column = .content
            case "empty": store = Store(); selected = nil; detail = nil
            case "project": choose(v); column = .content
            case "tab": show(v == "issues" ? .issues : v == "pages" ? .pages : .board); column = .content
            case "issue": openIssue(v)
            case "page": if let p = project?.pages.first(where: { $0.title == v }) { openPage(p.id, from: p.parent) }
            case "longcontent": store = sampleStore(); store.addLongProject(); choose(longKey); column = .content
            case "longissue": openIssue("\(longKey)-1")
            case "longpage": if let p = project?.pages.first(where: { $0.title == longPageTitle }) { openPage(p.id, from: p.parent) }
            case "longedit": if let p = project?.pages.first(where: { $0.title == longPageTitle }) { openPage(p.id, from: p.parent); startEdit() }
            case "col": column = v == "sidebar" ? .sidebar : v == "content" ? .content : .detail
            case "sidebar": sidebarOverlay = true
            case "adding": addText = v
            case "add-error": addText = String(repeating: "x", count: Limits.issueTitle + 1); submitIssue()
            case "drag": let p = v.split(separator: ">").map(String.init); drag = DragState(key: p[0], over: p.count > 1 ? Status(rawValue: p[1]) : nil)
            case "moved": undo = ("WEB-1", .todo, .doing)
            case "menu":
                if v == "project" { overlay = .project } else if v == "page", let pg = page { overlay = .page(pg.id) } else if v.hasPrefix("card") { overlay = .card(String(v.dropFirst(5))) }
            case "pick": overlay = .pick(v == "type" ? .type : v == "priority" ? .priority : .status)
            case "edit": startEdit()
            case "edit-dirty": startEdit(); editor?.body += "\n- Keep the footer honest"
            case "edit-stale": startEdit(); editor?.body += "\n- Mine"; _ = store.writePage(project: selected ?? "", title: page?.title ?? "", body: "Written by an agent."); reconcile()
            case "newpage": pageText = "Launch checklist"; submitPage()
            case "discard": discard = true
            case "newproject": form = ProjectForm()
            case "newproject-ok": var f = ProjectForm(); f.setName("Garden Planner", taken: store.projects.map(\.key)); form = f
            case "newproject-error": var f = ProjectForm(); f.setName("Web Redesign"); f.setKey("web"); form = f
            case "newproject-name-error": var f = ProjectForm(); f.setName(String(repeating: "Long name ", count: 7)); form = f
            case "delete-project": ask = .deleteProject(selected ?? "")
            case "delete-issue": if case .issue(let k) = detail { ask = .deleteIssue(k) }
            case "delete-page": if let p = page { ask = .deletePage(p.id) }
            case "banner": banner = "The host didn’t answer, so nothing was changed."
            case "loadfail": loadFailed = true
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
    static let bgTertiary = dyn(rgb(0xffffff), rgb(0x2c2c2e))
    /// secondarySystemBackground: the card fill on the primary (white) ground, where the grouped-row white would vanish.
    static let bgSecondary = dyn(rgb(0xf2f2f7), rgb(0x2c2c2e))
    /// A board card: the grouped row colour. The column behind it is darker than the page in dark mode, so cards read as surfaces.
    static let bgCard = dyn(rgb(0xffffff), rgb(0x2c2c2e))
    static let column = dyn(NSColor(srgbRed: 116 / 255, green: 116 / 255, blue: 128 / 255, alpha: 0.08), NSColor(white: 0, alpha: 0.30))
    /// The eight project colours, in rotation order (blue, purple, orange, green, pink, teal, indigo, red): the --ios-* tokens.
    static let palette: [NSColor] = [
        dyn(rgb(0x007aff), rgb(0x0a84ff)), dyn(rgb(0xaf52de), rgb(0xbf5af2)), dyn(rgb(0xff9500), rgb(0xff9f0a)),
        dyn(rgb(0x34c759), rgb(0x30d158)), dyn(rgb(0xff2d55), rgb(0xff375f)), dyn(rgb(0x30b0c7), rgb(0x40c8e0)),
        dyn(rgb(0x5856d6), rgb(0x5e5ce6)), dyn(rgb(0xff3b30), rgb(0xff453a))]
    /// Glyph on a tile: white when it reaches 3:1 (as on iOS tiles), else black (COLOR-16).
    static func glyph(on tile: NSColor, _ a: NSAppearance.Name) -> NSColor { contrast(.white, tile, a) >= 3 ? .white : .black }
}
extension Color {
    static let tint = Color(nsColor: Tok.tint), tintFill = Color(nsColor: Tok.tintFill), red = Color(nsColor: Tok.red)
    static let label = Color(nsColor: Tok.label), label2 = Color(nsColor: Tok.label2), label3 = Color(nsColor: Tok.label3)
    static let sep = Color(nsColor: Tok.separator), fill = Color(nsColor: Tok.fill), fill2 = Color(nsColor: Tok.fill2), fill3 = Color(nsColor: Tok.fill3), fill4 = Color(nsColor: Tok.fill4)
    static let card = Color(nsColor: Tok.bgCard), column = Color(nsColor: Tok.column), elevated = Color(nsColor: Tok.bgElevated), grouped = Color(nsColor: Tok.bgGroupedElevated), groupedRow = Color(nsColor: Tok.bgGroupedElevated2), secondaryBg = Color(nsColor: Tok.bgSecondary)
}
/// True inside the issue and page panes, which sit on the primary ground (white) instead of the grouped grey: cards there use the secondary fill.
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
    var header: String?; var footer: String?; var footerError = false; var framed = true
    @ViewBuilder var content: Content
    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            if let h = header { Text(h.uppercased()).font(T.foot).foregroundStyle(Color.label2).padding(.horizontal, 16).accessibilityAddTraits(.isHeader) }
            // framed: a card (grouped-row fill, or the secondary fill on the primary ground); unframed: long-form text on the ground itself
            if framed { VStack(spacing: 0) { content }.background(onPrimary ? Color.secondaryBg : Color.groupedRow).clipShape(RoundedRectangle(cornerRadius: 10)) }
            else { VStack(spacing: 0) { content } }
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
                }
            }
        }.frame(maxWidth: 640, alignment: .leading)   // a readable measure (TYPE-36)
    }
}
/// A code block: it keeps its lines and scrolls sideways inside its own box, so a wide line never widens the page (decision 011).
/// ImageRenderer cannot draw a ScrollView, so the render shows the box clipped at its edge with a scroll indicator whose length
/// is the share of the line that is visible.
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
                        // Drawn 32 pt (28 + the 2 pt well). Hit area 44 tall: 8 added above and below, then taken back out of the layout (A11Y-01, A11Y-02).
                        .padding(.vertical, 8).contentShape(Rectangle()).padding(.vertical, -8)
                }.buttonStyle(.plain).accessibilityAddTraits(i == selection ? [.isButton, .isSelected] : .isButton)
            }
        }.padding(2).background(Color.fill2, in: RoundedRectangle(cornerRadius: 8)).accessibilityElement(children: .contain).accessibilityLabel(label)
    }
}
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
/// An alert: Cancel leads, the destructive answer trails and is red; two buttons side by side (MODAL-10/11/12).
struct AlertView: View {
    var title: String; var message: String; var confirm: String; var cancel: () -> Void; var perform: () -> Void
    var body: some View {
        VStack(spacing: 0) {
            Text(title).font(T.headline).foregroundStyle(Color.label).multilineTextAlignment(.center).lineLimit(Fit.alertTitle.lines).truncationMode(.middle).padding(.top, 20).padding(.horizontal, 20)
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

// MARK: - Building blocks specific to Projects

func tileGlyphNS(_ i: Int) -> NSColor { dyn(Tok.glyph(on: Tok.palette[i], .aqua), Tok.glyph(on: Tok.palette[i], .darkAqua)) }
/// A 29 pt icon tile on the project's assigned colour (COLOR-16: the glyph is white or black, by contrast).
struct ProjectTile: View {
    var colour: Int; var size: CGFloat = 29
    var body: some View {
        RoundedRectangle(cornerRadius: size >= 56 ? 12 : size >= 44 ? 10 : 6).fill(Color(nsColor: Tok.palette[colour])).frame(width: size, height: size)
            .overlay(Image(systemName: "folder.fill").font(.system(size: size * 0.48, weight: .semibold)).foregroundStyle(Color(nsColor: tileGlyphNS(colour))))
            .accessibilityHidden(true)
    }
}
struct KeyChip: View {
    var text: String
    var body: some View { Text(text).font(T.monoSmall).foregroundStyle(Color.label).padding(.horizontal, 8).padding(.vertical, 4).background(Color.fill3, in: RoundedRectangle(cornerRadius: 6)) }
}
/// Priority by shape and word, never by colour alone (A11Y colour rule); High is also red.
struct PriorityMark: View {
    var p: Priority; var word = true
    var body: some View {
        HStack(spacing: 3) {
            Image(systemName: p.symbol).font(.system(size: 13, weight: .semibold))
            if word { Text(p.title).font(T.foot) }
        }.foregroundStyle(p == .high ? Color.red : Color.label2).accessibilityElement(children: .ignore).accessibilityLabel("\(p.title) priority")
    }
}
/// A text input: a real TextField in a window, a static stand-in in --render.
struct Field: View {
    var placeholder: String; @Binding var text: String; var a11y: String; var invalid = false; var font = T.body; var mono = false
    var onSubmit: () -> Void = {}
    var body: some View {
        if renderMode {
            Text(text.isEmpty ? placeholder : text).font(mono ? T.mono : font).lineLimit(1)
                .foregroundStyle(text.isEmpty ? Color.label2 : invalid ? Color.red : Color.label).frame(maxWidth: .infinity, alignment: .leading)
        } else {
            TextField(placeholder, text: $text).textFieldStyle(.plain).font(mono ? T.mono : font).onSubmit(onSubmit).accessibilityLabel(a11y)
        }
    }
}
/// The quick add of the Board and Issues tabs: title only (FORM-16: the button is gated, errors are a footer).
struct QuickAdd: View {
    @ObservedObject var m: Model
    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 12) {
                Image(systemName: "plus.circle.fill").font(.system(size: 20)).foregroundStyle(Color.tint).accessibilityHidden(true)
                Field(placeholder: "Fix the footer links", text: $m.addText, a11y: "New Issue", invalid: m.addError != nil, onSubmit: { m.submitIssue() })
                if !trim(m.addText).isEmpty {
                    Button("Add") { m.submitIssue() }.buttonStyle(.plain).font(T.bodyBold).foregroundStyle(Color.tint).frame(minWidth: 44, minHeight: 44)
                        .accessibilityLabel("Add Issue")
                }
            }.padding(.horizontal, 16).frame(minHeight: 44).background(Color.groupedRow, in: RoundedRectangle(cornerRadius: 10))
            if let e = m.addError { Text(e).font(T.foot).foregroundStyle(Color.red).padding(.horizontal, 16).accessibilityLabel("Error: \(e)") }
        }.onChange(of: m.addText) { _, _ in m.addError = nil }
    }
}

// MARK: - Sidebar: the projects

struct SidebarColumn: View {
    @ObservedObject var m: Model
    var collapsed: Bool
    func row(_ p: Project, last: Bool) -> some View {
        let on = !collapsed && m.selected == p.key
        let open = m.store.open(p)
        return VStack(spacing: 0) {
            Button { m.choose(p.key) } label: {
                HStack(spacing: 12) {
                    ProjectTile(colour: p.colour)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(p.name).font(T.body).foregroundStyle(on ? Color.white : Color.label).lineLimit(Fit.projectName.lines).truncationMode(.tail)
                        Text(p.key).font(T.monoSmall).foregroundStyle(on ? Color.white : Color.label2).lineLimit(1)
                    }
                    Spacer(minLength: 4)
                    Text("\(open)").font(T.body).monospacedDigit().foregroundStyle(on ? Color.white : Color.label2)
                    if collapsed { Image(systemName: "chevron.right").font(.system(size: 13, weight: .semibold)).foregroundStyle(Color.label3) }
                }
                .padding(.horizontal, 16).padding(.vertical, 10).frame(minHeight: 44).contentShape(Rectangle()).background(on ? Color.tintFill : Color.clear)
            }.buttonStyle(.plain)
            if !last { Hairline(inset: 57) }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("\(p.name), key \(p.key), \(open) open issue\(open == 1 ? "" : "s")")
        .accessibilityAddTraits(on ? [.isButton, .isSelected] : .isButton)
    }
    var body: some View {
        VStack(spacing: 0) {
            NavBar(title: "", trailing: m.loadFailed ? [] : [BarItem(symbol: "plus", label: "New Project", shortcut: ("n", .command), action: { m.form = ProjectForm() })])
            Text("Projects").font(T.largeTitle).foregroundStyle(Color.label).frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, 24).padding(.bottom, 8).accessibilityAddTraits(.isHeader)
            if m.loadFailed {
                EmptyState(symbol: "exclamationmark.triangle", title: "Projects Didn’t Load", message: "The host didn’t answer. Check that it is running, then try again.", action: ("Try Again", { m.loadFailed = false }))
            } else if m.store.projects.isEmpty {
                EmptyState(symbol: "folder", title: "No Projects", message: "A project keeps its issues and its pages together.", action: ("New Project", { m.form = ProjectForm() }))
            } else {
                Scroller {
                    VStack(alignment: .leading, spacing: 8) {
                        Text("\(m.store.projects.count) project\(m.store.projects.count == 1 ? "" : "s")").font(T.foot).foregroundStyle(Color.label2).padding(.horizontal, 16)
                        VStack(spacing: 0) { ForEach(Array(m.store.projects.enumerated()), id: \.element.key) { i, p in row(p, last: i == m.store.projects.count - 1) } }
                            .background(Color.groupedRow).clipShape(RoundedRectangle(cornerRadius: 10))
                    }.padding(.horizontal, 16).padding(.bottom, 24)
                }
            }
        }.background(Color.grouped)
    }
}

// MARK: - The project: Board, Issues, Pages

struct IssueCard: View {
    @ObservedObject var m: Model; var p: Project; var i: Issue; var lifted = false; var ghost = false
    var body: some View {
        let key = p.issueKey(i)
        let card = Button { m.openIssue(key) } label: {
            VStack(alignment: .leading, spacing: 6) {
                HStack { Text(key).font(T.monoSmall).foregroundStyle(Color.label2); Spacer(minLength: 4); PriorityMark(p: i.priority) }
                Text(i.title).font(T.body).foregroundStyle(Color.label).lineLimit(Fit.boardCardTitle.lines).truncationMode(.tail).multilineTextAlignment(.leading).fixedSize(horizontal: false, vertical: true)
                HStack(spacing: 4) { Image(systemName: i.type.symbol).font(.system(size: 13)); Text(i.type.title).font(T.foot) }.foregroundStyle(Color.label2)
            }
            .frame(maxWidth: .infinity, alignment: .leading).padding(12).frame(minHeight: 44).contentShape(Rectangle())
            .background(Color.card, in: RoundedRectangle(cornerRadius: 10))
        }.buttonStyle(.plain)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("\(key), \(i.title), \(i.priority.title) priority, \(i.type.title), \(i.status.title)")
        .accessibilityAddTraits(.isButton)
        .accessibilityHint("Opens the issue. Move it with the actions menu or by dragging.")
        let drag = m.drag?.key == key && !ghost
        let menuOpen = m.overlay == .card(key)
        let styled = card.opacity(drag ? 0.35 : 1)
            .overlay(alignment: .topTrailing) {
                if menuOpen {
                    PullDown(items: Status.allCases.filter { $0 != i.status }.map { s in MenuItem(title: "Move to \(s.title)", symbol: s.symbol) { m.move(key, to: s) } } + [MenuItem(title: "Delete Issue", symbol: "trash", danger: true) { m.ask = .deleteIssue(key) }], dismiss: { m.overlay = nil })
                        .offset(x: -8, y: 52)
                }
            }.zIndex(menuOpen ? 10 : 0)
            .scaleEffect(lifted ? 1.03 : 1).shadow(color: .black.opacity(lifted ? 0.28 : 0.10), radius: lifted ? 14 : 1.5, y: lifted ? 8 : 1)
        if renderMode { styled } else {
            styled.onDrag { m.drag = DragState(key: key, over: nil); return NSItemProvider(object: key as NSString) }
                .accessibilityAction(named: "Move to To Do") { m.move(key, to: .todo) }
                .accessibilityAction(named: "Move to In Progress") { m.move(key, to: .doing) }
                .accessibilityAction(named: "Move to Done") { m.move(key, to: .done) }
                .contextMenu {
                    ForEach(Status.allCases.filter { $0 != i.status }, id: \.self) { s in Button("Move to \(s.title)") { m.move(key, to: s) } }
                    Divider()
                    Button("Delete Issue", role: .destructive) { m.ask = .deleteIssue(key) }
                }
        }
    }
}

struct BoardColumn: View {
    @ObservedObject var m: Model; var p: Project; var s: Status; var width: CGFloat?
    var body: some View {
        let issues = m.store.board(p, s)
        let target = m.drag?.over == s
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 6) {
                Image(systemName: s.symbol).foregroundStyle(Color.tint).accessibilityHidden(true)
                Text(s.title).font(T.headline).foregroundStyle(Color.label).accessibilityAddTraits(.isHeader)
                Spacer()
                Text("\(issues.count)").font(T.sub).monospacedDigit().foregroundStyle(Color.label2)
            }.padding(.horizontal, 4).frame(minHeight: 32)
            if target, let d = m.drag, let (pp, ii) = m.store.find(issue: d.key), m.store.projects[pp].issues[ii].status != s {
                IssueCard(m: m, p: m.store.projects[pp], i: m.store.projects[pp].issues[ii], lifted: true, ghost: true)
            }
            ForEach(issues, id: \.n) { IssueCard(m: m, p: p, i: $0) }
            if issues.isEmpty && !target {
                Text("No Issues").font(T.sub).foregroundStyle(Color.label2).frame(maxWidth: .infinity, minHeight: 64)
                    .overlay(RoundedRectangle(cornerRadius: 10).stroke(Color.sep, style: StrokeStyle(lineWidth: 1, dash: [4, 3])))
            }
        }
        .padding(8).frame(width: width, alignment: .top).frame(maxHeight: .infinity, alignment: .top)
        
        .background(Color.column, in: RoundedRectangle(cornerRadius: 12))
        .overlay(RoundedRectangle(cornerRadius: 12).stroke(target ? Color.tint : Color.clear, lineWidth: 2))
        .accessibilityElement(children: .contain).accessibilityLabel("\(s.title), \(issues.count) issue\(issues.count == 1 ? "" : "s")")
        .dropTarget(enabled: !renderMode, status: s, m: m)
        .zIndex({ if case .card(let k) = m.overlay, issues.contains(where: { p.issueKey($0) == k }) { return 5.0 }; return 0.0 }())
    }
}
extension View {
    @ViewBuilder func dropTarget(enabled: Bool, status: Status, m: Model) -> some View {
        if enabled {
            self.dropDestination(for: String.self) { items, _ in if let k = items.first { m.move(k, to: status); return true }; return false }
                isTargeted: { on in if on { m.drag = DragState(key: m.drag?.key ?? "", over: status) } else if m.drag?.over == status { m.drag = nil } }
        } else { self }
    }
}

struct BoardView: View {
    @ObservedObject var m: Model; var p: Project; var width: CGFloat
    var body: some View {
        let three = width >= 640
        let colW: CGFloat = three ? (width - 32 - 24) / 3 : width * 0.78
        VStack(alignment: .leading, spacing: 12) {
            QuickAdd(m: m).padding(.horizontal, 16).frame(maxWidth: 520, alignment: .leading)
            if renderMode || three {
                HStack(alignment: .top, spacing: 12) { ForEach(Status.allCases, id: \.self) { BoardColumn(m: m, p: p, s: $0, width: colW) } }
                    .padding(.horizontal, 16).frame(width: width, alignment: .leading).clipped()
            } else {
                ScrollView(.horizontal) { HStack(alignment: .top, spacing: 12) { ForEach(Status.allCases, id: \.self) { BoardColumn(m: m, p: p, s: $0, width: colW) } }.padding(.horizontal, 16) }
            }
        }
    }
}

struct IssueListView: View {
    @ObservedObject var m: Model; var p: Project
    var body: some View {
        let issues = m.store.list(p)
        VStack(alignment: .leading, spacing: 12) {
            QuickAdd(m: m)
            if issues.isEmpty {
                EmptyState(symbol: "checklist", title: "No Issues", message: "Type one above.").frame(height: 220)
            } else {
                Text("\(issues.count) issue\(issues.count == 1 ? "" : "s"), oldest first").font(T.foot).foregroundStyle(Color.label2).padding(.horizontal, 16)
                VStack(spacing: 0) {
                    ForEach(Array(issues.enumerated()), id: \.element.n) { idx, i in
                        let key = p.issueKey(i)
                        VStack(spacing: 0) {
                            Button { m.openIssue(key) } label: {
                                HStack(alignment: .top, spacing: 12) {
                                    Image(systemName: i.type.symbol).font(.system(size: 17)).frame(width: 24).foregroundStyle(Color.tint).padding(.top, 2)
                                    VStack(alignment: .leading, spacing: 2) {
                                        Text(i.title).font(T.body).foregroundStyle(Color.label).lineLimit(Fit.issueRowTitle.lines).truncationMode(.tail).multilineTextAlignment(.leading)
                                        HStack(spacing: 6) {
                                            Text(key).font(T.monoSmall)
                                            Text("·").accessibilityHidden(true)
                                            Image(systemName: i.status.symbol).font(.system(size: 13)).accessibilityHidden(true)
                                            Text(i.status.title).font(T.foot)
                                        }.foregroundStyle(Color.label2)
                                    }
                                    Spacer(minLength: 4)
                                    PriorityMark(p: i.priority, word: false).padding(.top, 4)
                                    Image(systemName: "chevron.right").font(.system(size: 13, weight: .semibold)).foregroundStyle(Color.label3).padding(.top, 4)
                                }.padding(.horizontal, 16).padding(.vertical, 10).frame(minHeight: 44, alignment: .top).contentShape(Rectangle())
                            }.buttonStyle(.plain)
                            if idx < issues.count - 1 { Hairline(inset: 52) }
                        }
                        .accessibilityElement(children: .ignore)
                        .accessibilityLabel("\(key), \(i.title), \(i.status.title), \(i.priority.title) priority, \(i.type.title)").accessibilityAddTraits(.isButton)
                    }
                }.background(Color.groupedRow).clipShape(RoundedRectangle(cornerRadius: 10))
            }
        }.padding(.horizontal, 16)
    }
}

func snippet(_ body: String) -> String {
    for l in body.components(separatedBy: "\n") {
        let t = l.trimmingCharacters(in: CharacterSet(charactersIn: "#-* ").union(.whitespaces))
        if !t.isEmpty && !l.hasPrefix("#") { return t.replacingOccurrences(of: "*", with: "").replacingOccurrences(of: "`", with: "") }
    }
    return ""
}
struct PageListView: View {
    @ObservedObject var m: Model; var p: Project
    var body: some View {
        let rows = m.store.flat(p)
        VStack(alignment: .leading, spacing: 12) {
            HStack(spacing: 12) {
                Image(systemName: "plus.circle.fill").font(.system(size: 20)).foregroundStyle(Color.tint).accessibilityHidden(true)
                Field(placeholder: "Design", text: $m.pageText, a11y: "New Page", invalid: m.addError != nil, onSubmit: { m.submitPage() })
                if !trim(m.pageText).isEmpty { Button("Add") { m.submitPage() }.buttonStyle(.plain).font(T.bodyBold).foregroundStyle(Color.tint).frame(minWidth: 44, minHeight: 44).accessibilityLabel("Add Page") }
            }.padding(.horizontal, 16).frame(minHeight: 44).background(Color.groupedRow, in: RoundedRectangle(cornerRadius: 10))
            if let e = m.addError { Text(e).font(T.foot).foregroundStyle(Color.red).padding(.horizontal, 16).accessibilityLabel("Error: \(e)") }
            if rows.isEmpty {
                EmptyState(symbol: "doc.text", title: "No Pages", message: "Name one above, and write it.").frame(height: 220)
            } else {
                Text("\(rows.count) page\(rows.count == 1 ? "" : "s"), each followed by the pages under it").font(T.foot).foregroundStyle(Color.label2).padding(.horizontal, 16)
                VStack(spacing: 0) {
                    ForEach(Array(rows.enumerated()), id: \.element.page.id) { idx, r in
                        let parent = p.pages.first { $0.id == r.page.parent }
                        let sn = snippet(r.page.body)
                        let subs = p.pages.filter { $0.parent == r.page.id }.count
                        VStack(spacing: 0) {
                            Button { m.openPage(r.page.id) } label: {
                                HStack(alignment: .top, spacing: 12) {
                                    Image(systemName: r.depth == 0 ? "doc.text" : "arrow.turn.down.right").font(.system(size: 17)).frame(width: 24).foregroundStyle(Color.tint).padding(.top, 2)
                                    VStack(alignment: .leading, spacing: 2) {
                                        Text(r.page.title).font(T.body).foregroundStyle(Color.label).lineLimit(Fit.pageRowTitle.lines).truncationMode(.tail)
                                        if let par = parent { Text("In \(par.title) › \(r.page.title)").font(T.foot).foregroundStyle(Color.label2).lineLimit(1).truncationMode(.middle) }
                                        if !sn.isEmpty { Text(sn).font(T.sub).foregroundStyle(Color.label2).lineLimit(1) }
                                        Text("Updated \(ago(m.store.now - r.page.updated))\(subs > 0 ? " · \(subs) subpage\(subs == 1 ? "" : "s")" : "")").font(T.foot).foregroundStyle(Color.label2).lineLimit(1)
                                    }
                                    Spacer(minLength: 4)
                                    Image(systemName: "chevron.right").font(.system(size: 13, weight: .semibold)).foregroundStyle(Color.label3).padding(.top, 4)
                                }.padding(.leading, 16 + CGFloat(r.depth) * 20).padding(.trailing, 16).padding(.vertical, 10).frame(minHeight: 44, alignment: .top).contentShape(Rectangle())
                            }.buttonStyle(.plain)
                            if idx < rows.count - 1 { Hairline(inset: 52 + CGFloat(r.depth) * 20) }
                        }
                        .accessibilityElement(children: .ignore)
                        .accessibilityLabel("\(r.page.title)\(parent.map { ", under \($0.title)" } ?? ""), updated \(ago(m.store.now - r.page.updated))").accessibilityAddTraits(.isButton)
                    }
                }.background(Color.groupedRow).clipShape(RoundedRectangle(cornerRadius: 10))
            }
        }.padding(.horizontal, 16).onChange(of: m.pageText) { _, _ in m.addError = nil }
    }
}

struct ProjectScreen: View {
    @ObservedObject var m: Model; var p: Project; var collapsed: Bool; var sidebarButton: Bool; var width: CGFloat; var short = false
    var body: some View {
        VStack(spacing: 0) {
            NavBar(title: "",
                   leading: collapsed ? [BarItem(title: "‹ Projects", label: "Projects", action: { m.column = .sidebar })] : sidebarButton ? [BarItem(symbol: "sidebar.leading", label: "Show Projects", action: { m.sidebarOverlay = true })] : [],
                   trailing: [BarItem(symbol: "ellipsis.circle", label: "More for project", action: { m.overlay = .project })])
            HStack(spacing: 12) {
                ProjectTile(colour: p.colour, size: short ? 28 : 44)
                VStack(alignment: .leading, spacing: 2) {
                    Text(p.name).font(short ? T.headline : T.title3).foregroundStyle(Color.label).lineLimit(Fit.projectName.lines).truncationMode(.tail).accessibilityAddTraits(.isHeader)
                    HStack(spacing: 6) {
                        KeyChip(text: p.key)
                        Text("\(m.store.open(p)) open · \(p.issues.count - m.store.open(p)) done").font(T.foot).foregroundStyle(Color.label2).lineLimit(1)
                    }
                }
                Spacer(minLength: 0)
            }.padding(.horizontal, 16).padding(.bottom, short ? 6 : 12)
            Segmented(options: Tab.allCases2.map(\.title), selection: Binding(get: { m.tab.rawValue }, set: { m.show(Tab(rawValue: $0) ?? .board) }), label: "Board, issues or pages")
                .padding(.horizontal, 16).padding(.bottom, 8)
            if let b = m.banner { Banner(text: b).padding(.horizontal, 16).padding(.bottom, 8) }
            Scroller {
                VStack(alignment: .leading, spacing: 0) {
                    switch m.tab {
                    case .board: BoardView(m: m, p: p, width: width)
                    case .issues: IssueListView(m: m, p: p)
                    case .pages: PageListView(m: m, p: p)
                    }
                }.padding(.bottom, 32).frame(maxWidth: .infinity, alignment: .leading)
            }
        }
        .background(Color.grouped)
        .overlay(alignment: .bottom) { if let u = m.undo { UndoBar(m: m, text: "Moved to \(u.to.title)").padding(.horizontal, 16).padding(.bottom, 16) } }
        .overlay { if m.overlay == .project { Color.clear.contentShape(Rectangle()).onTapGesture { m.overlay = nil }.accessibilityHidden(true) } }
        .overlay(alignment: .topTrailing) { if m.overlay == .project { PullDown(items: [MenuItem(title: "Delete Project", symbol: "trash", danger: true) { m.ask = .deleteProject(p.key) }], dismiss: { m.overlay = nil }).padding(.top, 50).padding(.trailing, 12) } }
    }
}
extension Tab { static let allCases2: [Tab] = [.board, .issues, .pages] }

struct UndoBar: View {
    @ObservedObject var m: Model; var text: String
    var body: some View {
        HStack(spacing: 12) {
            Image(systemName: "arrow.right.circle.fill").foregroundStyle(Color.tint).accessibilityHidden(true)
            Text(text).font(T.sub).foregroundStyle(Color.label).lineLimit(1)
            Spacer(minLength: 8)
            Button("Undo") { m.undoMove() }.buttonStyle(.plain).font(T.bodyBold).foregroundStyle(Color.tint).frame(minWidth: 44, minHeight: 44)
        }
        .padding(.horizontal, 16).frame(height: 44).frame(maxWidth: 420)
        .background(Color.elevated, in: RoundedRectangle(cornerRadius: 14)).overlay(RoundedRectangle(cornerRadius: 14).stroke(Color.sep, lineWidth: 0.5)).compositingGroup()
        .shadow(color: .black.opacity(0.2), radius: 12, y: 4)
        .task(id: m.undoToken) {
            if renderMode { return }
            AccessibilityNotification.Announcement(text).post()
            try? await Task.sleep(nanoseconds: 10_000_000_000)      // long enough to find Undo with an assistive technology
            if !Task.isCancelled { m.undo = nil }
        }
    }
}

// MARK: - Details: an issue, a page

struct PickRow: View {
    var label: String; var value: String; var symbol: String; var last = false; var open: Bool; var items: [(String, String, Bool)]; var choose: (Int) -> Void; var tap: () -> Void
    var body: some View {
        VStack(spacing: 0) {
            Button(action: tap) {
                HStack(spacing: 12) {
                    Text(label).font(T.body).foregroundStyle(Color.label)
                    Spacer()
                    Image(systemName: symbol).font(.system(size: 15)).foregroundStyle(Color.label2).accessibilityHidden(true)
                    Text(value).font(T.body).foregroundStyle(Color.label2)
                    Image(systemName: "chevron.up.chevron.down").font(.system(size: 13, weight: .semibold)).foregroundStyle(Color.label3).accessibilityHidden(true)
                }.padding(.horizontal, 16).frame(minHeight: 44).contentShape(Rectangle())
            }.buttonStyle(.plain).accessibilityElement(children: .ignore).accessibilityLabel("\(label), \(value)").accessibilityHint("Opens a menu of choices").accessibilityAddTraits(.isButton)
            if !last { Hairline() }
        }
    }
}
struct PickerMenu: View {
    var items: [(String, String, Bool)]; var choose: (Int) -> Void
    var body: some View {
        VStack(spacing: 0) {
            ForEach(Array(items.enumerated()), id: \.offset) { i, it in
                Button { choose(i) } label: {
                    HStack(spacing: 10) {
                        Image(systemName: "checkmark").font(.system(size: 14, weight: .semibold)).opacity(it.2 ? 1 : 0).frame(width: 18).foregroundStyle(Color.tint)
                        Text(it.0).font(T.body).foregroundStyle(Color.label); Spacer(minLength: 12)
                        Image(systemName: it.1).font(.system(size: 15)).foregroundStyle(Color.label2)
                    }.padding(.horizontal, 16).frame(minHeight: 44).contentShape(Rectangle())
                }.buttonStyle(.plain).accessibilityAddTraits(it.2 ? [.isButton, .isSelected] : .isButton)
                if i < items.count - 1 { Rectangle().fill(Color.sep).frame(height: 0.5) }
            }
        }.frame(width: 250).background(Color.elevated, in: RoundedRectangle(cornerRadius: 14)).compositingGroup()
        .shadow(color: .black.opacity(0.2), radius: 20, y: 10).overlay(RoundedRectangle(cornerRadius: 14).stroke(Color.sep, lineWidth: 0.5))
    }
}

struct IssueDetail: View {
    @ObservedObject var m: Model; var key: String; var i: Issue; var p: Project; var collapsed: Bool
    @State var title = ""; @State var desc = ""
    @FocusState var focus: Bool
    func commitTitle() { let t = trim(title); if t.isEmpty { title = i.title } else if t != i.title { m.updateIssue(key, title: t) } }
    var body: some View {
        VStack(spacing: 0) {
            NavBar(title: key, leading: [BarItem(title: "‹ \(m.backTitle())", label: "Back to \(m.backTitle())", action: { m.back() })],
                   trailing: [BarItem(symbol: "trash", label: "Delete Issue", action: { m.ask = .deleteIssue(key) })])
            Scroller {
                VStack(alignment: .leading, spacing: 24) {
                    if let b = m.banner { Banner(text: b) }
                    Section_(header: "Title", footer: title.count > 180 ? "\(title.count) of \(Limits.issueTitle) characters" : nil) {
                        HStack {
                            if renderMode { Text(i.title).font(T.bodyBold).foregroundStyle(Color.label).frame(maxWidth: .infinity, alignment: .leading).fixedSize(horizontal: false, vertical: true) }
                            else { TextField("Title", text: $title, axis: .vertical).textFieldStyle(.plain).font(T.bodyBold).focused($focus).onSubmit { commitTitle() }.accessibilityLabel("Title") }
                        }.padding(.horizontal, 16).padding(.vertical, 10).frame(minHeight: 44)
                    }
                    Section_(header: "Details") {
                        PickRow(label: "Status", value: i.status.title, symbol: i.status.symbol, open: m.overlay == .pick(.status), items: Status.allCases.map { ($0.title, $0.symbol, $0 == i.status) }, choose: { m.updateIssue(key, status: Status.allCases[$0]); m.overlay = nil }, tap: { m.overlay = .pick(.status) })
                        PickRow(label: "Type", value: i.type.title, symbol: i.type.symbol, open: m.overlay == .pick(.type), items: IssueType.allCases.map { ($0.title, $0.symbol, $0 == i.type) }, choose: { m.updateIssue(key, type: IssueType.allCases[$0]); m.overlay = nil }, tap: { m.overlay = .pick(.type) })
                        PickRow(label: "Priority", value: i.priority.title, symbol: i.priority.symbol, last: true, open: m.overlay == .pick(.priority), items: Priority.allCases.reversed().map { ($0.title, $0.symbol, $0 == i.priority) }, choose: { m.updateIssue(key, priority: Array(Priority.allCases.reversed())[$0]); m.overlay = nil }, tap: { m.overlay = .pick(.priority) })
                    }
                    .overlay(alignment: .topTrailing) {
                        if case .pick(let k) = m.overlay {
                            let idx = k == .status ? 0 : k == .type ? 1 : 2
                            let its: [(String, String, Bool)] = k == .status ? Status.allCases.map { ($0.title, $0.symbol, $0 == i.status) } : k == .type ? IssueType.allCases.map { ($0.title, $0.symbol, $0 == i.type) } : Priority.allCases.reversed().map { ($0.title, $0.symbol, $0 == i.priority) }
                            PickerMenu(items: its, choose: { n in
                                if k == .status { m.move(key, to: Status.allCases[n]) } else if k == .type { m.updateIssue(key, type: IssueType.allCases[n]) } else { m.updateIssue(key, priority: Array(Priority.allCases.reversed())[n]) }
                                m.overlay = nil })
                                .offset(x: -12, y: idx == 2 ? 24 + 2 * 44 - 3 * 44.5 - 8 : 24 + CGFloat(idx + 1) * 44 + 4)
                        }
                    }.zIndex(m.overlay == nil ? 0 : 1)
                    Section_(header: "Description", footer: "Updated \(ago(m.store.now - i.updated)).", framed: false) {
                        Group {
                            if renderMode { Text(i.desc.isEmpty ? "Add a description" : i.desc).font(T.body).foregroundStyle(i.desc.isEmpty ? Color.label2 : Color.label).frame(maxWidth: .infinity, alignment: .leading).frame(minHeight: 96, alignment: .topLeading) }
                            else { TextEditor(text: $desc).font(T.body).scrollContentBackground(.hidden).frame(minHeight: 96).accessibilityLabel("Description").onChange(of: desc) { _, d in if d != i.desc { m.updateIssue(key, desc: d) } } }
                        }.padding(.horizontal, 16).padding(.vertical, 10)
                    }
                }.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 32).frame(maxWidth: 640, alignment: .leading).frame(maxWidth: .infinity, alignment: .leading)
            }
        }
        .environment(\.onPrimary, true)
        .background(Color.elevated)
        .onAppear { title = i.title; desc = i.desc }
        .onChange(of: focus) { _, f in if !f { commitTitle() } }
        .onChange(of: i.title) { _, t in if !focus { title = t } }
    }
}

struct PageDetail: View {
    @ObservedObject var m: Model; var pg: Page; var p: Project; var collapsed: Bool
    var body: some View {
        let subs = m.subpages(of: pg.id); let parent = p.pages.first { $0.id == pg.parent }
        VStack(spacing: 0) {
            NavBar(title: "", leading: [BarItem(title: "‹ \(m.backTitle())", label: "Back to \(m.backTitle())", action: { m.back() })],
                   trailing: [BarItem(title: "Edit", label: "Edit", shortcut: ("e", .command), action: { m.startEdit() }), BarItem(symbol: "ellipsis.circle", label: "More for page", action: { m.overlay = .page(pg.id) })], titleMiddleTruncated: true)
            Scroller {
                VStack(alignment: .leading, spacing: 24) {
                    VStack(alignment: .leading, spacing: 4) {
                        Text(pg.title).font(Font.system(size: 28, weight: .bold)).foregroundStyle(Color.label).fixedSize(horizontal: false, vertical: true).accessibilityAddTraits(.isHeader)
                        Text("\(parent.map { "In \($0.title) · " } ?? "")Updated \(ago(m.store.now - pg.updated))").font(T.foot).foregroundStyle(Color.label2)
                    }
                    if pg.body.isEmpty {
                        Text("This page is empty. Choose Edit to write it.").font(T.body).foregroundStyle(Color.label2)
                    } else { MarkdownView(text: pg.body) }
                    Section_(header: "Pages Under It") {
                        ForEach(subs, id: \.id) { s in Row(symbol: "doc.text", title: s.title, subtitle: snippet(s.body).isEmpty ? nil : snippet(s.body), chevron: true, last: false, action: { m.openPage(s.id, from: pg.id) }) }
                        HStack(spacing: 12) {
                            Image(systemName: "plus.circle.fill").font(.system(size: 20)).foregroundStyle(Color.tint).accessibilityHidden(true)
                            Field(placeholder: "New Page Under It", text: $m.subpageText, a11y: "New Page Under It", onSubmit: { m.submitPage(parent: pg.id) })
                            if !trim(m.subpageText).isEmpty { Button("Add") { m.submitPage(parent: pg.id) }.buttonStyle(.plain).font(T.bodyBold).foregroundStyle(Color.tint).frame(minWidth: 44, minHeight: 44).accessibilityLabel("Add Page Under It") }
                        }.padding(.horizontal, 16).frame(minHeight: 44)
                    }
                    if let e = m.addError { Text(e).font(T.foot).foregroundStyle(Color.red).padding(.horizontal, 16).accessibilityLabel("Error: \(e)") }
                }.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 32).frame(maxWidth: 640, alignment: .leading).frame(maxWidth: .infinity, alignment: .leading)
            }
        }
        .environment(\.onPrimary, true)
        .background(Color.elevated)
        .overlay { if case .page = m.overlay { Color.clear.contentShape(Rectangle()).onTapGesture { m.overlay = nil }.accessibilityHidden(true) } }
        .overlay(alignment: .topTrailing) {
            if case .page(let id) = m.overlay, id == pg.id {
                PullDown(items: [MenuItem(title: "Delete Page", symbol: "trash", danger: true) { m.ask = .deletePage(pg.id) }], dismiss: { m.overlay = nil }).padding(.top, 50).padding(.trailing, 12)
            }
        }
    }
}

/// The content column: the project, or the issue or page opened from it.
struct ContentColumn: View {
    @ObservedObject var m: Model; var collapsed: Bool; var sidebarButton = false; var width: CGFloat; var short = false
    var body: some View {
        Group {
            if let p = m.project {
                if m.detail != nil && (!collapsed || m.column == .detail) {
                    if let i = m.issue, case .issue(let k) = m.detail { IssueDetail(m: m, key: k, i: i, p: p, collapsed: collapsed).id(k) }
                    else if let pg = m.page { PageDetail(m: m, pg: pg, p: p, collapsed: collapsed) }
                    else { ProjectScreen(m: m, p: p, collapsed: collapsed, sidebarButton: sidebarButton, width: width, short: short) }
                } else { ProjectScreen(m: m, p: p, collapsed: collapsed, sidebarButton: sidebarButton, width: width, short: short) }
            } else {
                VStack(spacing: 0) {
                    NavBar(title: "", leading: collapsed ? [BarItem(title: "‹ Projects", label: "Projects", action: { m.column = .sidebar })] : sidebarButton ? [BarItem(symbol: "sidebar.leading", label: "Show Projects", action: { m.sidebarOverlay = true })] : [])
                    Color.clear.frame(maxHeight: .infinity)
                }.background(Color.grouped)
            }
        }
    }
}

// MARK: - The page editor (a full-window cover, MODAL-23) and the New Project sheet

struct PageEditor: View {
    @ObservedObject var m: Model
    @State var draft: PageDraft
    init(m: Model, draft: PageDraft) { self.m = m; _draft = State(initialValue: draft) }
    var body: some View {
        let over = draft.body.count > Limits.pageBody
        VStack(spacing: 0) {
            NavBar(title: draft.isNew ? "New Page" : "Edit Page",
                   leading: [BarItem(title: "Cancel", label: "Cancel", shortcut: (.escape, []), action: { m.editor = draft; m.cancelEditor() })],
                   trailing: [BarItem(title: "Save", label: "Save", confirm: true, enabled: draft.canSave, shortcut: ("s", .command), action: { m.editor = draft; m.saveEditor() })])
            if draft.remoteChanged { Banner(text: "An agent changed this page while you were editing. Saving replaces its version with yours.").padding(.horizontal, 16).padding(.bottom, 8) }
            if let b = m.banner { Banner(text: b).padding(.horizontal, 16).padding(.bottom, 8) }
            Divider()
            HStack {
                if renderMode { Text(draft.title.isEmpty ? "Title" : draft.title).font(Font.system(size: 28, weight: .bold)).foregroundStyle(draft.title.isEmpty ? Color.label2 : Color.label).frame(maxWidth: .infinity, alignment: .leading) }
                else { TextField("Title", text: $draft.title).textFieldStyle(.plain).font(Font.system(size: 28, weight: .bold)).accessibilityLabel("Page title") }
            }.padding(.horizontal, 16).frame(minHeight: 44)
            Divider().padding(.leading, 16)
            Group {
                if renderMode {
                    Text(draft.body.isEmpty ? "Start writing" : draft.body).font(T.body).foregroundStyle(draft.body.isEmpty ? Color.label2 : Color.label)
                        .frame(maxWidth: .infinity, alignment: .topLeading).padding(16)
                } else {
                    TextEditor(text: $draft.body).font(T.body).scrollContentBackground(.hidden).padding(.horizontal, 11).padding(.vertical, 4).accessibilityLabel("Page text")
                }
            }.frame(maxHeight: .infinity, alignment: .top).clipped()
            Divider()
            HStack {
                let reason: String = trim(draft.title).isEmpty && draft.dirty ? "A page needs a title." : trim(draft.title).count > Limits.pageTitle ? "A title is at most \(Limits.pageTitle) characters."
                    : over ? "\(draft.body.count.formatted()) of \(Limits.pageBody.formatted()) characters. Shorten this page to save it." : "\(draft.body.count.formatted()) of \(Limits.pageBody.formatted()) characters"
                Text(reason).font(T.foot).foregroundStyle(reason.hasPrefix("A ") || over ? Color.red : Color.label2).monospacedDigit()
                Spacer()
            }.padding(.horizontal, 16).frame(height: 36)
        }
        .environment(\.onPrimary, true)
        .background(Color.elevated)
        .onChange(of: draft) { _, d in m.editor = d }
        .onChange(of: m.editor?.remoteChanged) { _, r in if r == true { draft.remoteChanged = true } }
        .disabled(m.discard)
    }
}

struct ProjectSheet: View {
    @ObservedObject var m: Model
    @State var form: ProjectForm
    init(m: Model, form: ProjectForm) { self.m = m; _form = State(initialValue: form) }
    func field(_ label: String, _ text: Binding<String>, _ placeholder: String, mono: Bool = false, invalid: Bool = false) -> some View {
        HStack(spacing: 12) {
            Text(label).font(T.body).foregroundStyle(Color.label).frame(width: 96, alignment: .leading)
            Field(placeholder: placeholder, text: text, a11y: label, invalid: invalid, mono: mono)
        }.padding(.horizontal, 16).frame(minHeight: 44)
    }
    var body: some View {
        let nameErr = m.store.checkName(form.name), keyErr = nameErr == nil ? m.store.checkKey(form.key) : nil
        let colour = m.store.created % 8
        VStack(spacing: 0) {
            NavBar(title: "New Project", leading: [BarItem(title: "Cancel", label: "Cancel", shortcut: (.escape, []), action: { m.form = form; if !form.dirty { m.form = nil } else { m.discard = true } })],
                   trailing: [BarItem(title: "Add", label: "Add", confirm: true, enabled: m.store.canAddProject(name: form.name, key: form.key), shortcut: (.return, []), action: { m.form = form; m.commitForm() })])
            VStack(spacing: 24) {
                VStack(spacing: 6) {
                    ProjectTile(colour: colour, size: 56)
                    Text("\(colourNames[colour]), assigned").font(T.foot).foregroundStyle(Color.label2)
                }.accessibilityElement(children: .ignore).accessibilityLabel("Colour: \(colourNames[colour]), assigned")
                Section_(footer: nameErr ?? keyErr ?? "Issues are numbered from the key, like \(validKey(form.key) ? form.key : "WEB")-1.", footerError: nameErr != nil || keyErr != nil) {
                    field("Name", Binding(get: { form.name }, set: { form.setName($0, taken: m.store.projects.map(\.key)) }), "Website", invalid: nameErr != nil)
                    Hairline()
                    field("Key", Binding(get: { form.key }, set: { form.setKey($0) }), "WEB", mono: true, invalid: keyErr != nil)
                }
            }.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 20).frame(maxWidth: .infinity, alignment: .leading)
        }
        .background(Color.grouped, in: RoundedRectangle(cornerRadius: 14)).shadow(color: .black.opacity(0.2), radius: 20, y: 10)
        .onChange(of: form) { _, f in m.form = f }
    }
}

// MARK: - Root

struct ProjectsView: View {
    @StateObject var m: Model
    init(script: String) { let model = Model(); model.selected = "WEB"; model.apply(script: script); _m = StateObject(wrappedValue: model) }
    var body: some View {
        GeometryReader { geo in
            let w = geo.size.width
            let collapsed = w < railWidth
            let sw: CGFloat = 280                                    // the overlay sidebar
            let swCol = min(280, max(200, w * 0.286))                // the sidebar column (LAYOUT-10)
            let modal = m.editor != nil || m.form != nil || m.ask != nil
            ZStack {
                Color.grouped
                Group {
                    if collapsed {
                        if m.column == .sidebar { SidebarColumn(m: m, collapsed: true) } else { ContentColumn(m: m, collapsed: true, width: w, short: geo.size.height < 520) }
                    } else if w < 900 {
                        ContentColumn(m: m, collapsed: false, sidebarButton: true, width: w, short: geo.size.height < 520)
                        if m.sidebarOverlay {
                            Color.black.opacity(0.4).ignoresSafeArea().onTapGesture { m.sidebarOverlay = false }
                            SidebarColumn(m: m, collapsed: false).frame(width: sw).compositingGroup().shadow(color: .black.opacity(0.3), radius: 20).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
                        }
                    } else {
                        HStack(spacing: 0) {
                            SidebarColumn(m: m, collapsed: false).frame(width: swCol)
                            Rectangle().fill(Color.sep).frame(width: 0.5)
                            ContentColumn(m: m, collapsed: false, width: w - swCol - 0.5).frame(maxWidth: .infinity)
                        }
                    }
                }.disabled(modal).accessibilityHidden(modal)
                if let e = m.editor { PageEditor(m: m, draft: e).id("\(e.id)") }
                overlays(w: w, compact: collapsed, geo: geo.size)
            }
            .onChange(of: collapsed || w >= 900) { _, hidden in if hidden { m.sidebarOverlay = false } }
            .onExitCommand { m.overlay = nil; m.sidebarOverlay = false }
        }
    }
    @ViewBuilder func overlays(w: CGFloat, compact: Bool, geo: CGSize) -> some View {
        if let f = m.form {
            Color.black.opacity(0.4).ignoresSafeArea()
            ProjectSheet(m: m, form: f).frame(maxWidth: min(540, geo.width - 32))
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: compact ? .top : .center).padding(.top, compact ? 24 : 0)
        }
        if let a = m.ask {
            Color.black.opacity(0.4).ignoresSafeArea()
            switch a {
            case .deleteProject(let k):
                AlertView(title: "Delete “\(m.store.projects.first { $0.key == k }?.name ?? k)”?", message: "Its issues and its pages are deleted with it.", confirm: "Delete", cancel: { m.ask = nil }, perform: { m.deleteProject(k) })
            case .deleteIssue(let k):
                AlertView(title: "Delete “\(m.store.find(issue: k).map { m.store.projects[$0.0].issues[$0.1].title } ?? k)”?", message: "It cannot be brought back.", confirm: "Delete", cancel: { m.ask = nil }, perform: { m.deleteIssue(k) })
            case .deletePage(let id):
                let t = m.project?.pages.first { $0.id == id }?.title ?? ""; let has = !m.subpages(of: id).isEmpty
                AlertView(title: "Delete “\(t)”?", message: has ? "It cannot be brought back. The pages under it are deleted with it." : "It cannot be brought back.", confirm: "Delete", cancel: { m.ask = nil }, perform: { m.deletePage(id) })
            }
        }
        if m.discard {
            if compact || m.editor == nil { Color.black.opacity(0.4).ignoresSafeArea() } else { Color.clear.contentShape(Rectangle()).onTapGesture { m.discard = false }.accessibilityHidden(true) }
            ActionSheet(title: "You have unsaved changes", destructive: "Discard Changes", cancel: "Keep Editing", popover: !compact && m.editor != nil,
                        onDestructive: { if m.editor != nil { m.closeEditor() } else { m.form = nil; m.discard = false } }, onCancel: { m.discard = false })
                .compositingGroup().shadow(color: .black.opacity((compact || m.editor == nil) ? 0 : 0.25), radius: 20, y: 8)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: (compact || m.editor == nil) ? .bottom : .topLeading)
                .padding(.top, (compact || m.editor == nil) ? 0 : 48).padding(.leading, (compact || m.editor == nil) ? 0 : 12)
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
func argument(_ name: String) -> String? {
    let a = CommandLine.arguments
    guard let i = a.firstIndex(of: name), i + 1 < a.count else { return nil }
    return a[i + 1]
}

// MARK: - Self-test

@MainActor func selfTest() -> Bool {
    var ok = true
    var total = 0
    func check(_ name: String, _ c: Bool) { total += 1; print((c ? "PASS " : "FAIL ") + name); if !c { ok = false } }
    func fresh() -> Store { sampleStore() }
    func titles(_ s: Store, _ k: String, _ st: Status) -> [String] { s.board(s.projects[s.projectIndex(key: k)!], st).map(\.title) }

    // 001 browse projects
    let s0 = fresh()
    check("001 projects keep creation order", s0.projects.map(\.key) == ["WEB", "APP", "LAB"])
    check("001 count beside a project is issues not yet Done", s0.open(s0.projects[0]) == 5 && s0.open(s0.projects[1]) == 2 && s0.open(s0.projects[2]) == 1)
    check("001 colours follow the rotation", s0.projects.map(\.colour) == [0, 1, 2])
    let mc = Model(); mc.column = .sidebar; mc.choose("APP")
    check("001 choosing a project opens its Board on the content column", mc.selected == "APP" && mc.tab == .board && mc.column == .content && mc.detail == nil)
    let me = Model(); me.apply(script: "empty")
    check("001 no projects is an empty list and nothing selected", me.store.projects.isEmpty && me.project == nil)

    // 002 create a project
    check("002 key suggested from two words", suggestKey("Web Redesign") == "WR" && suggestKey("Home Lab Server") == "HLS")
    check("002 key suggested from one word", suggestKey("Website") == "WEB" && suggestKey("Go") == "GO" && suggestKey("A") == "")
    check("002 suggestion starts with a letter", suggestKey("9 Lives Cat") == "LC" && suggestKey("123") == "")
    var f = ProjectForm(); f.setName("Website")
    check("002 key follows the name until the person types one", f.key == "WEB" && !f.keyTouched)
    f.setKey("site"); f.setName("Website Two")
    check("002 a typed key is upper-cased and then kept", f.key == "SITE" && f.keyTouched)
    f.setKey("abcdefgh"); check("002 key stops at five characters", f.key == "ABCDE")
    f.setKey("a b"); check("002 key takes no spaces", f.key == "AB")
    let s2 = fresh()
    check("002 name at most 60", s2.checkName(String(repeating: "n", count: 60)) == nil && s2.checkName(String(repeating: "n", count: 61)) == "A name is at most 60 characters.")
    check("002 key rule message", s2.checkKey("1AB") == "A key is two to five letters or digits, a letter first, like WEB." && s2.checkKey("A") != nil && s2.checkKey("ABCDEF") != nil && s2.checkKey("AB") == nil && s2.checkKey("A1B2C") == nil)
    check("002 duplicate key names the key", s2.checkKey("web") == "Another project has the key WEB.")
    check("002 Add is gated until both are valid", !s2.canAddProject(name: "", key: "ZZ") && !s2.canAddProject(name: "x", key: "") && !s2.canAddProject(name: "x", key: "WEB") && s2.canAddProject(name: "x", key: "zz"))
    var s2b = fresh(); _ = s2b.addProject(name: "Garden", key: "gdn")
    check("002 new project gets the next colour and an upper-case key", s2b.projects.last?.key == "GDN" && s2b.projects.last?.colour == 3)
    s2b.deleteProject("GDN"); _ = s2b.addProject(name: "Next", key: "NXT")
    check("002 colours never repeat because of a delete", s2b.projects.last?.colour == 4)
    var cyc = Store(); for i in 0..<9 { _ = cyc.addProject(name: "p\(i)", key: "P\(i)X") }
    check("002 rotation wraps after eight", cyc.projects.map(\.colour) == [0, 1, 2, 3, 4, 5, 6, 7, 0])
    let mf = Model(); mf.form = ProjectForm(name: "Web Redesign", key: "WEB", keyTouched: true); mf.commitForm()
    check("002 an invalid form stays open", mf.form != nil && mf.store.projects.count == 3)
    mf.form = ProjectForm(name: "Garden", key: "GDN", keyTouched: true); mf.commitForm()
    check("002 a valid form closes and opens the new project", mf.form == nil && mf.selected == "GDN" && mf.tab == .board)

    // 003 delete a project
    var s3 = fresh(); s3.deleteProject("WEB")
    check("003 deleting removes its issues and pages with it", s3.projects.map(\.key) == ["APP", "LAB"] && s3.find(issue: "WEB-1") == nil)
    let md = Model(); md.choose("WEB"); md.deleteProject("WEB")
    check("003 the window falls back to the first project", md.selected == "APP" && md.column == .content)
    let md2 = Model(); md2.choose("LAB"); md2.deleteProject("APP")
    check("003 deleting another project keeps the one on screen", md2.selected == "LAB")
    var md3 = Model(); md3.choose("WEB"); md3.openIssue("WEB-1"); md3.store.deleteProject("WEB"); md3.reconcile()
    check("003 a project deleted elsewhere closes its detail and falls back", md3.selected == "APP" && md3.detail == nil)
    let md4 = Model(); md4.apply(script: "many"); for k in ["WEB", "APP", "LAB"] { md4.deleteProject(k) }
    check("003 deleting the last project shows the empty sidebar", md4.selected == nil && md4.column == .sidebar)

    // 004 board
    check("004 cards run high to low, then creation order", titles(s0, "WEB", .todo) == ["Fix the footer links", "Write the pricing copy", "Choose a hero image"])
    check("004 a column holds only its status", titles(s0, "WEB", .doing) == ["Move the blog to the new template", "Compress the team photos"] && titles(s0, "WEB", .done) == ["Set up analytics", "Register the domain"])
    var s4 = fresh(); _ = s4.update("WEB-3", priority: .high)
    check("004 equal priority keeps creation order", titles(s4, "WEB", .todo) == ["Fix the footer links", "Choose a hero image", "Write the pricing copy"])
    check("004 an empty column has no cards", titles(s0, "LAB", .doing).isEmpty && titles(s0, "LAB", .done).isEmpty)

    // 005 add an issue
    var s5 = fresh(); let wi = s5.projectIndex(key: "WEB")!
    check("005 quick add gives the next key", { if case .success(let k) = s5.quickAdd(project: wi, title: "  Fix 404  ") { return k == "WEB-8" } else { return false } }())
    let added = s5.projects[wi].issues.last!
    check("005 it is a medium task in To Do with the title trimmed", added.title == "Fix 404" && added.type == .task && added.priority == .medium && added.status == .todo)
    check("005 blank title refused", s5.quickAdd(project: wi, title: "   ").message == "An issue needs a title.")
    check("005 title 200 ok, 201 refused", { if case .success = s5.quickAdd(project: wi, title: String(repeating: "t", count: 200)) { return s5.quickAdd(project: wi, title: String(repeating: "t", count: 201)).message == "A title is at most 200 characters." } else { return false } }())
    s5.deleteIssue("WEB-8"); _ = s5.quickAdd(project: wi, title: "Again")
    check("005 a deleted number is never reused", s5.projects[wi].issues.last?.n == 10 && s5.find(issue: "WEB-8") == nil)
    let mq = Model(); mq.choose("WEB"); mq.addText = String(repeating: "t", count: 201); mq.submitIssue()
    check("005 a refused add gives the typed text back with the reason", mq.addText.count == 201 && mq.addError == "A title is at most 200 characters.")
    mq.addText = "Ok"; mq.submitIssue(); check("005 a good add clears the field and the error", mq.addText.isEmpty && mq.addError == nil)

    // 006 move
    let mm = Model(); mm.choose("WEB"); mm.move("WEB-1", to: .done)
    check("006 moving changes the status and shows an undo", mm.store.projects[0].issues[0].status == .done && mm.undo?.key == "WEB-1" && mm.undo?.from == .todo)
    mm.undoMove(); check("006 undo returns the card", mm.store.projects[0].issues[0].status == .todo && mm.undo == nil)
    mm.move("WEB-1", to: .todo); check("006 dropping on its own column does nothing", mm.undo == nil)
    mm.drag = DragState(key: "WEB-2", over: .doing); mm.move("WEB-2", to: .doing)
    check("006 a drop ends the drag state", mm.drag == nil && mm.store.projects[0].issues[1].status == .doing)
    check("006 a move stamps the update time", mm.store.projects[0].issues[1].updated == mm.store.now)
    check("006 every status can be reached without dragging (the menu, the picker and VoiceOver all call move)", Status.allCases.allSatisfy { s in let m = Model(); m.choose("WEB"); m.move("WEB-4", to: s); return m.store.projects[0].issues[3].status == s })

    // 007 issue list
    check("007 the list is creation order", s0.list(s0.projects[0]).map(\.n) == [1, 2, 3, 4, 5, 6, 7])
    check("007 the list shows the status of each issue", s0.list(s0.projects[0]).map(\.status.title).contains("Done"))

    // 008 edit an issue
    var s8 = fresh(); let before = s8.projects[0].issues[0]
    _ = s8.update("WEB-1", title: "  Fix footer  ")
    check("008 title commits trimmed", s8.projects[0].issues[0].title == "Fix footer" && s8.projects[0].issues[0].updated == s8.now)
    _ = s8.update("WEB-1", title: "   ")
    check("008 a blank title reverts", s8.projects[0].issues[0].title == "Fix footer")
    var s8b = fresh(); s8b.now += 100; _ = s8b.update("WEB-1", title: before.title)
    check("008 an unchanged value writes nothing", s8b.projects[0].issues[0].updated == before.updated)
    _ = s8b.update("WEB-1", type: .story, priority: .low, status: .doing)
    check("008 type, priority and status change one field each", s8b.projects[0].issues[0].type == .story && s8b.projects[0].issues[0].priority == .low && s8b.projects[0].issues[0].title == before.title)
    check("008 title over 200 refused", s8b.update("WEB-1", title: String(repeating: "t", count: 201)).message == "A title is at most 200 characters.")
    check("008 description 5000 ok, 5001 refused", s8b.update("WEB-1", desc: String(repeating: "d", count: 5000)).message == nil && s8b.update("WEB-1", desc: String(repeating: "d", count: 5001)).message != nil)
    check("008 last updated reads as a moment", ago(0) == "just now" && ago(1) == "1 minute ago" && ago(59) == "59 minutes ago" && ago(60) == "1 hour ago" && ago(300) == "5 hours ago" && ago(1500) == "yesterday" && ago(5000) == "3 days ago")

    // 009 delete an issue
    var s9 = fresh(); s9.deleteIssue("WEB-1")
    check("009 delete removes only that issue", s9.find(issue: "WEB-1") == nil && s9.projects[0].issues.count == 6)
    let mi = Model(); mi.choose("WEB"); mi.openIssue("WEB-2"); mi.deleteIssue("WEB-2")
    check("009 after a delete the person is back on the list", mi.detail == nil && mi.column == .content)
    let mb = Model(); mb.choose("WEB"); mb.tab = .issues; mb.openIssue("WEB-1")
    check("009 the back button names where the issue was opened from", mb.backTitle() == "Issues")

    // 010 pages
    let wp = s0.projects[0]; let flatRows = s0.flat(wp)
    check("010 each page is followed by its subpages", flatRows.map { $0.page.title } == ["Design", "Colours", "Typography", "Launch plan", "Notes"] && flatRows.map(\.depth) == [0, 1, 1, 0, 0])
    check("010 a deeper page sits one level in per step", { var s = fresh(); let pi = 0; let id = s.projects[pi].pages.first { $0.title == "Colours" }!.id; _ = s.addPage(project: pi, title: "Accent", parent: id); return s.flat(s.projects[pi]).first { $0.page.title == "Accent" }?.depth == 2 }())
    check("010 snippet skips headings and markup", snippet(wp.pages[0].body) == "The site should feel calm and quick. We use two typefaces and one accent colour." && snippet("# H\n- `x` item") == "x item")
    check("010 an empty project has no pages", s0.flat(s0.projects[2]).isEmpty)

    // 011 write a page
    let mp = Model(); mp.choose("WEB"); mp.tab = .pages; mp.pageText = "Launch checklist"; mp.submitPage()
    check("011 a new page opens straight into editing", mp.editor?.isNew == true && mp.editor?.title == "Launch checklist" && mp.detail != nil && mp.column == .detail)
    check("011 a new page cannot be saved until it differs", mp.editor?.canSave == false)
    mp.editor?.body = "- one"; check("011 typing makes it saveable", mp.editor?.canSave == true)
    mp.saveEditor(); check("011 save writes the page and leaves the editor", mp.editor == nil && mp.page?.body == "- one")
    mp.startEdit(); mp.editor?.title = "   "; check("011 a blank title cannot be saved", mp.editor?.canSave == false)
    mp.editor?.title = String(repeating: "t", count: 121); check("011 title over 120 cannot be saved", mp.editor?.canSave == false)
    mp.editor?.title = String(repeating: "t", count: 120); mp.editor?.body = String(repeating: "b", count: 20_000); check("011 title 120 and body 20000 can be saved", mp.editor?.canSave == true)
    mp.editor?.body += "b"; check("011 body over 20000 cannot be saved", mp.editor?.canSave == false)
    var s11 = fresh(); check("011 blank new page refused", s11.addPage(project: 0, title: " ").message == "A page needs a title.")
    check("011 saving into a deleted page reports it", { var s = fresh(); return s.savePage(project: 0, id: 999, title: "x", body: "").message == "This page was deleted elsewhere, so it can’t be saved. Copy your text, then discard." }())

    // 012 pages under a page
    let ms = Model(); ms.choose("WEB"); ms.tab = .pages; let design = ms.project!.pages.first { $0.title == "Design" }!; ms.openPage(design.id)
    ms.subpageText = "Spacing"; ms.submitPage(parent: design.id)
    check("012 a page under a page opens in editing and is a child", ms.page?.parent == design.id && ms.editor?.isNew == true)
    check("012 the parent lists it", ms.subpages(of: design.id).map(\.title) == ["Colours", "Typography", "Spacing"])
    ms.closeEditor(); check("012 its back button names the parent", ms.backTitle() == "Design")
    ms.back(); check("012 back returns to the parent page", ms.page?.title == "Design")
    ms.back(); check("012 back from the parent returns to the list", ms.detail == nil && ms.backTitle() == "Pages")

    // 013 delete a page
    var s13 = fresh(); let n13 = s13.deletePage(project: 0, id: wp.pages[0].id)
    check("013 deleting a page deletes the pages under it", n13 == 3 && s13.flat(s13.projects[0]).map { $0.page.title } == ["Launch plan", "Notes"])
    let m13 = Model(); m13.choose("WEB"); let col = m13.project!.pages.first { $0.title == "Colours" }!; m13.openPage(col.id, from: design.id); m13.deletePage(col.id)
    check("013 after deleting a subpage the person goes to its parent", m13.page?.title == "Design")
    m13.deletePage(design.id); check("013 after deleting a top page the person goes to the list", m13.detail == nil && m13.column == .content)

    // 014 keep or discard
    let mk = Model(); mk.choose("WEB"); mk.openPage(design.id); mk.startEdit(); mk.cancelEditor()
    check("014 an untouched cancel leaves at once", mk.editor == nil && !mk.discard)
    mk.startEdit(); mk.editor?.body += "x"; mk.cancelEditor()
    check("014 a changed cancel asks", mk.editor != nil && mk.discard)
    mk.discard = false; check("014 keep editing keeps the text", mk.editor?.body.hasSuffix("x") == true)
    mk.closeEditor(); check("014 discard leaves the page as saved", mk.editor == nil && mk.page?.body == design.body)
    check("014 a new-project form is dirty only once something is typed", !ProjectForm().dirty && { var f = ProjectForm(); f.setName("x"); return f.dirty }())

    // 015 failure
    let mg = Model(); mg.choose("WEB"); mg.openPage(design.id); mg.startEdit(); mg.editor?.body += "x"; mg.store.projects[0].pages.removeAll { $0.id == design.id }; mg.saveEditor()
    check("015 a refused page save keeps the text and says why", mg.banner != nil && mg.editor != nil && mg.editor?.body.hasSuffix("x") == true)
    mg.updateIssue("WEB-1", title: "ok"); check("015 the banner clears on the next success", mg.banner == nil)
    mg.updateIssue("WEB-1", title: String(repeating: "t", count: 201)); check("015 a refused issue edit shows its reason", mg.banner == "A title is at most 200 characters.")

    // 016 agent list_issues
    let a16 = fresh()
    if case .success(let r) = a16.listIssues() { check("016 all issues with the projects", r.issues.count == 11 && r.projects.map(\.key) == ["WEB", "APP", "LAB"] && r.issues[0].key == "WEB-1") } else { check("016 list", false) }
    if case .success(let r) = a16.listIssues(project: "  web ", status: "DOING") { check("016 project and status are trimmed and case-insensitive", r.issues.map(\.key) == ["WEB-4", "WEB-5"] && r.projects.map(\.key) == ["WEB"]) } else { check("016 filter", false) }
    if case .success(let r) = a16.listIssues(project: "mobile app") { check("016 a project is found by name", r.projects.map(\.key) == ["APP"]) } else { check("016 by name", false) }
    check("016 unknown project", { if case .failure(let e) = a16.listIssues(project: "X") { return e.message == "There is no project called X." }; return false }())
    check("016 unknown status", { if case .failure(let e) = a16.listIssues(status: "open") { return e.message == "A status is todo, doing or done." }; return false }())
    if case .success(let r) = a16.listIssues(project: "WEB", status: "todo") { check("016 issue carries type, priority, status and description", r.issues[0] == AgentIssue(key: "WEB-1", title: "Fix the footer links", description: "The Privacy and Terms links in the footer both open the home page.", type: "bug", priority: "high", status: "todo")) } else { check("016 fields", false) }
    var dup = fresh(); _ = dup.addProject(name: "website", key: "WS")
    check("016 a repeated name is reported, never guessed", { if case .failure(let e) = dup.listIssues(project: "Website") { return e.message == "More than one project is called Website. Use its key." }; return false }() )

    // 017 agent add_issue
    var a17 = fresh()
    if case .success(let i) = a17.agentAddIssue(project: "WEB", title: " Fix nav ", description: "d", type: "BUG", priority: "High") { check("017 add returns key, title and status To Do", i.key == "WEB-8" && i.title == "Fix nav" && i.status == "todo" && i.type == "bug" && i.priority == "high") } else { check("017 add", false) }
    if case .success(let i) = a17.agentAddIssue(project: "web", title: "Plain") { check("017 defaults are a medium task", i.type == "task" && i.priority == "medium") } else { check("017 defaults", false) }
    func msg<T>(_ r: R<T>) -> String { if case .failure(let e) = r { return e.message }; return "" }
    check("017 needs a title", msg(a17.agentAddIssue(project: "WEB", title: "  ")) == "An issue needs a title.")
    check("017 type refused", msg(a17.agentAddIssue(project: "WEB", title: "x", type: "epic")) == "A type is task, bug or story.")
    check("017 priority refused", msg(a17.agentAddIssue(project: "WEB", title: "x", priority: "urgent")) == "A priority is low, medium or high.")
    check("017 unknown project", msg(a17.agentAddIssue(project: "nope", title: "x")) == "There is no project called nope.")
    check("017 the limits that bind the window bind agents", msg(a17.agentAddIssue(project: "WEB", title: String(repeating: "t", count: 201))) == "A title is at most 200 characters." && msg(a17.agentAddIssue(project: "WEB", title: "x", description: String(repeating: "d", count: 5001))) == "A description is at most 5,000 characters.")
    check("017 a refused add changes nothing", a17.projects[0].issues.count == 9)

    // 018 agent move_issue
    var a18 = fresh()
    if case .success(let i) = a18.agentMove(key: " web-1 ", status: "Done") { check("018 move by key, case-insensitive, returns the issue", i.key == "WEB-1" && i.status == "done") } else { check("018 move", false) }
    check("018 unknown issue", msg(a18.agentMove(key: "WEB-99", status: "done")) == "There is no issue called WEB-99.")
    check("018 unknown status", msg(a18.agentMove(key: "WEB-1", status: "closed")) == "A status is todo, doing or done.")
    check("018 only status changes", a18.projects[0].issues[0].title == "Fix the footer links" && a18.projects[0].issues[0].priority == .high)

    // 019 agent list_pages / read_page
    let a19 = fresh()
    if case .success(let r) = a19.listPages(project: "web") { check("019 list_pages gives title, parent title or empty, and updated", r.map(\.title) == ["Design", "Colours", "Typography", "Launch plan", "Notes"] && r.map(\.parent) == ["", "Design", "Design", "", ""] && r[0].updated == a19.now - 25) } else { check("019 list", false) }
    check("019 list_pages unknown project", msg(a19.listPages(project: "zz")) == "There is no project called zz.")
    if case .success(let p) = a19.readPage(project: "WEB", title: " design ") { check("019 read_page is case-insensitive and returns the body", p.title == "Design" && p.body.hasPrefix("The site")) } else { check("019 read", false) }
    check("019 read_page unknown", msg(a19.readPage(project: "WEB", title: "Nope")) == "There is no page called Nope in Website.")
    var a19b = fresh(); _ = a19b.writePage(project: "WEB", title: "design", body: "x", under: nil)
    check("019 a repeated page title is reported, never guessed", { var s = fresh(); s.projects[0].pages.append(Page(id: 99, parent: nil, title: "DESIGN", body: "", updated: 0)); return msg(s.readPage(project: "WEB", title: "design")) == "More than one page is called design in Website." }())

    // 020 agent write_page
    var a20 = fresh()
    if case .success(let r) = a20.writePage(project: "web", title: "Roadmap", body: "Q1", under: "design") { check("020 a new page is created under the named parent", r.created && r.title == "Roadmap" && r.project == "Website" && a20.projects[0].pages.last?.parent == a20.projects[0].pages[0].id) } else { check("020 create", false) }
    if case .success(let r) = a20.writePage(project: "WEB", title: "ROADMAP", body: "Q2") { check("020 an existing title has its body replaced and says created false", !r.created && a20.projects[0].pages.filter { $0.title == "Roadmap" }.count == 1 && a20.projects[0].pages.last?.body == "Q2") } else { check("020 replace", false) }
    if case .success = a20.writePage(project: "WEB", title: "Design", body: "new", under: "Notes") { check("020 under is ignored for an existing page: it is not moved", a20.projects[0].pages[0].parent == nil) } else { check("020 existing under", false) }
    check("020 unknown project", msg(a20.writePage(project: "q", title: "t", body: "b")) == "There is no project called q.")
    check("020 unknown parent", msg(a20.writePage(project: "WEB", title: "t", body: "b", under: "Nope")) == "There is no page called Nope in Website.")
    check("020 blank title", msg(a20.writePage(project: "WEB", title: " ", body: "b")) == "A page needs a title.")
    check("020 the page limits bind agents", msg(a20.writePage(project: "WEB", title: String(repeating: "t", count: 121), body: "")) == "A title is at most 120 characters." && msg(a20.writePage(project: "WEB", title: "ok", body: String(repeating: "b", count: 20_001))) == "A page is at most 20,000 characters.")

    // 021 the window stays in step
    let m21 = Model(); m21.choose("WEB"); m21.openPage(design.id); m21.startEdit(); m21.editor?.body += "\nmine"
    _ = m21.store.writePage(project: "WEB", title: "Design", body: "agent text"); m21.reconcile()
    check("021 an agent write never overwrites what is being edited", m21.editor?.body.hasSuffix("mine") == true && m21.editor?.remoteChanged == true)
    check("021 the saved page shows the agent's text until the person saves", m21.page?.body == "agent text")
    m21.saveEditor(); check("021 saving then replaces it with the person's text", m21.page?.body.hasSuffix("mine") == true)
    let m21b = Model(); m21b.choose("WEB"); _ = m21b.store.agentAddIssue(project: "WEB", title: "From an agent"); m21b.reconcile()
    check("021 after reconcile a new agent issue is on the board", titles(m21b.store, "WEB", .todo).contains("From an agent"))
    let m21c = Model(); m21c.choose("WEB"); m21c.openIssue("WEB-1"); m21c.store.deleteIssue("WEB-1"); m21c.reconcile()
    check("021 an issue deleted elsewhere closes its detail", m21c.detail == nil)

    // review round 1: probes from the independent review, now checks
    let r1 = Model(); r1.choose("WEB"); r1.openPage(design.id); r1.startEdit(); r1.editor?.body += "x"
    r1.store.deleteProject("WEB"); r1.reconcile(); r1.saveEditor()
    check("021 an editor whose project was deleted elsewhere cannot write into another project", r1.selected == "APP" && r1.banner?.hasPrefix("This project was deleted elsewhere") == true && r1.store.projects[0].pages.allSatisfy { !$0.body.hasSuffix("x") })
    let r2 = Model(); r2.choose("WEB"); r2.tab = .pages; r2.addText = "half typed"; r2.move("WEB-1", to: .doing); r2.deleteProject("WEB")
    check("003 after a project is deleted the next one opens clean: its Board, no typed text, no undo", r2.selected == "APP" && r2.tab == .board && r2.addText.isEmpty && r2.undo == nil)
    let r3 = Model(); r3.choose("WEB"); r3.move("WEB-1", to: .doing); _ = r3.store.agentMove(key: "WEB-1", status: "done"); r3.undoMove()
    check("006 undo never overrides a newer change: the agent's Done stays", r3.store.projects[0].issues[0].status == .done && r3.undo == nil)
    let r3b = Model(); r3b.choose("WEB"); r3b.move("WEB-1", to: .doing); r3b.undoMove()
    check("006 undo returns the card when nothing changed since", r3b.store.projects[0].issues[0].status == .todo)
    var r4 = Store(); _ = r4.addProject(name: "Site", key: "WEB"); _ = r4.addProject(name: "WEB", key: "OTH")
    check("016 an exact key wins over a name", { if case .success(let r) = r4.listIssues(project: "web") { return r.projects.map(\.key) == ["WEB"] }; return false }())
    check("016 two projects with one name are still reported", { var s = Store(); _ = s.addProject(name: "A", key: "AA"); _ = s.addProject(name: "A", key: "BB"); return msg(s.listIssues(project: "a")) == "More than one project is called a. Use its key." }())
    var r5 = fresh(); r5.projects[0].pages.append(Page(id: 98, parent: nil, title: "DESIGN", body: "", updated: 0))
    check("020 an ambiguous parent is reported, never guessed", msg(r5.writePage(project: "WEB", title: "New", body: "b", under: "design")) == "More than one page is called design in Website.")
    check("020 a refused write creates nothing", r5.projects[0].pages.count == 6)
    check("002 a suggested key that is taken becomes the next free one", freeKey("WEB", taken: ["WEB"]) == "WEB2" && freeKey("WEB", taken: ["WEB", "WEB2"]) == "WEB3" && freeKey("ABCDE", taken: ["ABCDE"]) == "ABCD2" && freeKey("WEB", taken: []) == "WEB")
    var r6 = ProjectForm(); r6.setName("Webshop", taken: ["WEB"]); check("002 the form opens without an error", r6.key == "WEB2" && fresh().checkKey(r6.key) == nil)
    let r7 = Model(); r7.choose("WEB"); r7.addText = "   "; r7.submitIssue()
    check("005 Return on an empty field adds nothing and shows no error", r7.addError == nil && r7.store.projects[0].issues.count == 7)
    let r8 = Model(); r8.choose("WEB"); r8.pageText = ""; r8.submitPage()
    check("010 the same for an empty New Page field", r8.addError == nil && r8.editor == nil)
    let r9 = Model(); r9.choose("WEB"); r9.openIssue("WEB-1"); r9.move("WEB-1", to: .done)
    check("006 a status chosen in the issue's picker is a move with Undo", r9.undo?.to == .done)
    check("015 a refused subpage add shows its reason", { let m = Model(); m.choose("WEB"); m.openPage(design.id); m.subpageText = String(repeating: "t", count: 121); m.submitPage(parent: design.id); return m.addError == "A title is at most 120 characters." && m.subpageText.count == 121 }())
    // Overflow (NFR "No sideways overflow", decision 011): what the engine and the layout rules decide. Text wrapping inside a box is the
    // platform's; it is shown in the long-content images and cannot be measured here (no window, no layout pass).
    var lcs = fresh(); lcs.addLongProject()
    let lcp = lcs.projects[lcs.projectIndex(key: longKey)!]
    let lcBlocks = blocks(of: longPageBody)
    func isP(_ b: Block) -> Bool { if case .paragraph = b { return true }; return false }
    func isC(_ b: Block) -> Bool { if case .code = b { return true }; return false }
    check("011 the long project is within every limit and reaches the name limit", longProjectName.count == Limits.name && validKey(longKey) && lcp.name == longProjectName && lcp.key == longKey)
    check("011 the long titles are within their limits", [longIssueTitle, longWordTitle, longPlainTitle].allSatisfy { $0.count > 150 && $0.count <= Limits.issueTitle } && [longPageTitle, longSubpageTitle].allSatisfy { $0.count > 100 && $0.count <= Limits.pageTitle })
    check("011 the long project holds five issues over three columns and two titled-long pages in a tree", lcp.issues.count == 5 && lcs.board(lcp, .todo).count == 2 && lcs.board(lcp, .doing).count == 2 && lcs.flat(lcp).map { $0.depth } == [0, 1, 0])
    check("011 the long issue's description holds a long address and an unbroken run within the limit", lcp.issues[0].desc.contains(longURL) && lcp.issues[0].desc.contains(longUnbroken) && lcp.issues[0].desc.count <= Limits.issueDesc)
    check("011 the long page's body is within the limit and has an unbroken run longer than 100 characters", longPageBody.count <= Limits.pageBody && longPageBody.split(whereSeparator: { $0 == " " || $0 == "\n" }).map(\.count).max()! > 100)
    check("011 prose, headings and bullets wrap", lcBlocks.contains(where: isP) && lcBlocks.filter { !isC($0) }.allSatisfy { $0.fit == .wrap })
    check("011 a fenced code block scrolls inside its box", lcBlocks.filter(isC).count == 1 && lcBlocks.filter(isC).allSatisfy { $0.fit == .scrollInside })
    check("011 the code line is wider than a phone's measure (so it must scroll)", ScrollBox(text: longCode).lineWidth > 330)
    check("011 pages are a Markdown subset without tables: a table row is prose and wraps", blocks(of: "| a | b |\n| - | - |").allSatisfy { $0.fit == .wrap })
    check("011 names and titles are cut with an ellipsis: one line for a project name and a page row, three for a board card, two for an issue row, three for an alert title", Fit.projectName.lines == 1 && Fit.pageRowTitle.lines == 1 && Fit.boardCardTitle.lines == 3 && Fit.issueRowTitle.lines == 2 && Fit.alertTitle.lines == 3 && Fit.wrap.lines == nil && Fit.scrollInside.lines == nil)
    check("011 the long project's name is longer than one phone line, so the row and header must cut it", (longProjectName as NSString).size(withAttributes: [.font: NSFont.systemFont(ofSize: 17)]).width > 393 - 32 - 44 - 12 - 40)
    check("011 longcontent opens the long project's Board", { let m = Model(); m.apply(script: "longcontent"); return m.selected == longKey && m.tab == .board && m.detail == nil && m.column == .content && m.store.projects.last?.name == longProjectName }())
    check("011 longissue and longpage open the long issue and the long page; longedit opens its editor", {
        let a = Model(); a.apply(script: "longcontent,longissue"); let b = Model(); b.apply(script: "longcontent,longpage"); let c = Model(); c.apply(script: "longcontent,longedit")
        return a.issue?.title == longIssueTitle && b.page?.title == longPageTitle && c.editor?.title == longPageTitle && c.editor?.body == longPageBody }())
    check("011 the editor keeps the whole title and text (Write wraps every line, nothing is cut)", { let m = Model(); m.apply(script: "longcontent,longedit"); return m.editor?.body.count == longPageBody.count && m.editor?.canSave == false }())
    // contrast and geometry, both appearances, every state that carries text
    for (n, a) in [("light", NSAppearance.Name.aqua), ("dark", NSAppearance.Name.darkAqua)] {
        for (i, tile) in Tok.palette.enumerated() {
            let g = Tok.glyph(on: tile, a); let r = contrast(g, tile, a)
            check("NFR \(n) \(colourNames[i]) tile glyph >= 3 (graphic)", r >= 3)
            let ring = contrast(.white, tile, a); let fill = contrast(Tok.tintFill, tile, a)
            // Known limit, not asserted: the tile has no outline (standard iPadOS look), so on a selected row its edge is only as visible as its colour is against the row fill.
            print(String(format: "MEASURED known-limit %@ %@ tile vs selected row fill %.2f:1 (no outline; white vs tile %.2f:1)", n, colourNames[i], fill, ring))
        }
        let pairs: [(String, NSColor, NSColor)] = [
            ("label/grouped", Tok.label, Tok.bgGroupedElevated), ("label/row", Tok.label, Tok.bgGroupedElevated2),
            ("label2/grouped", Tok.label2, Tok.bgGroupedElevated), ("label2/row", Tok.label2, Tok.bgGroupedElevated2), ("label2/elevated", Tok.label2, Tok.bgElevated),
            ("label2/board column", Tok.label2, flat(Tok.column, over: Tok.bgGroupedElevated, a)),
            ("label/board column", Tok.label, flat(Tok.column, over: Tok.bgGroupedElevated, a)),
            ("label2/card on board column", Tok.label2, Tok.bgCard), ("label/card", Tok.label, Tok.bgCard), ("red/card (High)", Tok.red, Tok.bgCard), ("tint/card", Tok.tint, Tok.bgCard),
            ("tint/grouped", Tok.tint, Tok.bgGroupedElevated), ("tint/row", Tok.tint, Tok.bgGroupedElevated2), ("tint/elevated", Tok.tint, Tok.bgElevated),
            ("tint/board column", Tok.tint, flat(Tok.column, over: Tok.bgGroupedElevated, a)),
            ("red/row (High, errors)", Tok.red, Tok.bgGroupedElevated2), ("red/grouped", Tok.red, Tok.bgGroupedElevated), ("red/elevated", Tok.red, Tok.bgElevated),
            ("white/tint-fill (selected row)", .white, Tok.tintFill),
            ("label/key chip (fill3 over grouped)", Tok.label, flat(Tok.fill3, over: Tok.bgGroupedElevated, a)),
            ("label/code block (fill4 over grouped)", Tok.label, flat(Tok.fill4, over: Tok.bgGroupedElevated, a)),
            ("label/page body on the primary ground", Tok.label, Tok.bgElevated), ("label/issue description on the primary ground", Tok.label, Tok.bgElevated),
            ("label2/updated line and footers on the primary ground", Tok.label2, Tok.bgElevated), ("red/error footer on the primary ground", Tok.red, Tok.bgElevated),
            ("label/Title and Details on the secondary card", Tok.label, Tok.bgSecondary), ("label2/Details value on the secondary card", Tok.label2, Tok.bgSecondary),
            ("label2/Pages Under It subtitle on the secondary card", Tok.label2, Tok.bgSecondary), ("tint/New Page Under It on the secondary card", Tok.tint, Tok.bgSecondary),
            ("label/code block on the primary ground (fill4 over elevated)", Tok.label, flat(Tok.fill4, over: Tok.bgElevated, a)),
        ]
        for (name, fg, bg) in pairs {
            let r = contrast(fg, bg, a); print(String(format: "INFO %@ %@ %.2f", n, name, r))
            check("NFR \(n) \(name) >= 4.5", r >= 4.5)
        }
        // Known limit, not asserted: the standard segmented control draws no outline, so its selected thumb is told apart from the well by the thumb colour and shadow only.
        print(String(format: "MEASURED known-limit %@ segmented thumb vs well %.2f:1 (no outline, Apple's own control)", n, contrast(Tok.thumb, flat(Tok.fill2, over: Tok.bgGroupedElevated, a), a)))
        // chevrons and the dashed empty-column outline are graphics: 3:1 is the bar, label3 is decorative and is not asked to meet it
        check("NFR \(n) selected-column outline (tint) on column >= 3", contrast(Tok.tint, flat(Tok.column, over: Tok.bgGroupedElevated, a), a) >= 3)
    }
    // geometry the layout relies on
    for (n, a) in [("light", NSAppearance.Name.aqua), ("dark", NSAppearance.Name.darkAqua)] {
        let colBg = flat(Tok.column, over: Tok.bgGroupedElevated, a)
        let r = contrast(Tok.bgCard, colBg, a); print(String(format: "INFO %@ card vs column %.2f", n, r))
        check("NFR \(n) a card is told apart from its column (edge >= 1.1:1 plus its shadow; graphics are not asked for 3:1 here)", r >= 1.1)
    }
    print(ok ? "ALL PASS (\(total) checks)" : "SOME FAILED (\(total) checks)")
    return ok
}

// MARK: - Entry

@MainActor func renderGrab(to path: String) -> Bool {
    let parts = (argument("--size") ?? "980x640").split(separator: "x").compactMap { Double($0) }
    guard parts.count == 2 else { return false }
    let view = ProjectsView(script: argument("--keys") ?? "many,project:WEB")
        .frame(width: parts[0], height: parts[1])
        .environment(\.colorScheme, argument("--appearance") == "dark" ? .dark : .light)
    let renderer = ImageRenderer(content: view)
    renderer.scale = 2
    guard let tiff = renderer.nsImage?.tiffRepresentation, let rep = NSBitmapImageRep(data: tiff),
          let png = rep.representation(using: .png, properties: [:]) else { return false }
    return (try? png.write(to: URL(fileURLWithPath: path))) != nil
}

@main
struct ProjectsApp: App {
    init() {
        if CommandLine.arguments.contains("--selftest") { exit(MainActor.assumeIsolated { selfTest() } ? 0 : 1) }
        if let out = argument("--render") { exit(MainActor.assumeIsolated { renderGrab(to: out) } ? 0 : 1) }
        NSApplication.shared.setActivationPolicy(.regular)
        DispatchQueue.main.async { NSApplication.shared.activate(ignoringOtherApps: true) }
    }
    var body: some Scene {
        WindowGroup("Projects") {
            ProjectsView(script: argument("--keys") ?? "many,project:WEB").frame(minWidth: 360, minHeight: 420)
        }
        .defaultSize(width: 980, height: 640)
    }
}
