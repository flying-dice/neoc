// Todos: a single-file SwiftUI prototype of the Todos window (designs/002-todos-window.md).
//
// Build and run (macOS 14 or later):
//   swiftc -parse-as-library -swift-version 5 -O Todos.swift -o /tmp/Todos && /tmp/Todos
// Check the story criteria without a window:
//   /tmp/Todos --selftest
// Render a screen grab at an exact size, with no window (used by the swift-prototypes capture script):
//   /tmp/Todos --render out.png --size 980x640 --appearance dark --keys 'smart:flagged,select:Call the dentist'
//
// `--keys` is a comma-separated script of states, applied in order. Tokens:
//   smart:today|scheduled|all|flagged|completed | list:<name> | select:<todo title> | col:sidebar|content|detail
//   | draft:<text> ("_" is a space in any value) | sidebar (intermediate widths) | menu | newlist | newlist-error | newlist-long | due | due-month:<yyyy-MM>
//   | delete-list | toasted (the Undo offer after a delete) | fail (banner with Retry) | loadfail | empty | nolists | busy
//   | title-long (a long title)
//
// Built from the vault's stories, decisions and index, and the vos ui-styleguide (tokens, type ramp, rule ids in
// comments). Colours are the tokens in packages/ui/src/styles/tokens.css, written out here because SwiftUI cannot read
// CSS. Sizes are the type ramp in points. The vos font (Inter) is replaced by the system font. "Today" is fixed at
// 2026-11-30 so renders are repeatable. In --render, text fields and scroll views are static stand-ins (ImageRenderer
// cannot draw AppKit controls); the live window uses real TextField and ScrollView.

import SwiftUI
import AppKit

// MARK: - Engine (no UI, so --selftest can drive it)

enum ListColor: Int, CaseIterable {   // new lists take these in turn
    case blue, red, orange, yellow, green, purple, brown
    var name: String { ["Blue", "Red", "Orange", "Yellow", "Green", "Purple", "Brown"][rawValue] }
}
struct TodoList: Equatable, Identifiable { var id: Int; var name: String; var color: ListColor }
struct TodoItem: Equatable, Identifiable {
    var id: Int; var title: String; var list: Int
    var notes = ""; var due = ""; var flagged = false; var done = false; var doneSeq = 0
}
enum Smart: CaseIterable, Equatable {
    case today, scheduled, all, flagged, completed
    var title: String { switch self { case .today: "Today"; case .scheduled: "Scheduled"; case .all: "All"; case .flagged: "Flagged"; case .completed: "Completed" } }
    var symbol: String { switch self { case .today: "calendar"; case .scheduled: "calendar.badge.clock"; case .all: "tray.fill"; case .flagged: "flag.fill"; case .completed: "checkmark" } }
}
enum Library: Equatable { case smart(Smart), list(Int) }
enum Limits { static let title = 500, notes = 2000, listName = 60 }

// Days are calendar days, not times (decision 003). "Today" is fixed for repeatable renders.
let today = "2026-11-30"
let utc: Calendar = { var c = Calendar(identifier: .gregorian); c.timeZone = TimeZone(identifier: "UTC")!; c.firstWeekday = 2; return c }()
let dayFormat: DateFormatter = {
    let f = DateFormatter(); f.calendar = utc; f.timeZone = utc.timeZone; f.locale = Locale(identifier: "en_US_POSIX"); f.dateFormat = "yyyy-MM-dd"; f.isLenient = true; return f
}()
let shortFormat: DateFormatter = {
    let f = DateFormatter(); f.calendar = utc; f.timeZone = utc.timeZone; f.locale = Locale(identifier: "en_GB"); f.dateFormat = "d MMM yyyy"; return f
}()
func parseDay(_ s: String) -> Date? {
    guard s.range(of: "^[0-9]{4}-[0-9]{2}-[0-9]{2}$", options: .regularExpression) != nil, let d = dayFormat.date(from: s), dayFormat.string(from: d) == s else { return nil }
    return d
}
func validDay(_ s: String) -> Bool { parseDay(s) != nil }
func addDays(_ s: String, _ n: Int) -> String { dayFormat.string(from: utc.date(byAdding: .day, value: n, to: parseDay(s)!)!) }
func dayLabel(_ s: String) -> String {
    guard let d = parseDay(s) else { return "" }
    switch s { case today: return "Today"; case addDays(today, 1): return "Tomorrow"; case addDays(today, -1): return "Yesterday"; default: return shortFormat.string(from: d) }
}
func isOverdue(_ t: TodoItem) -> Bool { !t.done && !t.due.isEmpty && t.due < today }

/// One sentence, the first problem; nil when fine. Blank is not an error, it only gates the button (FORM-16).
func checkTitle(_ raw: String) -> String? { raw.trimmingCharacters(in: .whitespacesAndNewlines).count > Limits.title ? "Use \(Limits.title) characters or fewer." : nil }
func checkNotes(_ raw: String) -> String? { raw.count > Limits.notes ? "Use \(Limits.notes.formatted()) characters or fewer for notes." : nil }
func checkListName(_ raw: String, others: [String]) -> String? {
    let n = raw.trimmingCharacters(in: .whitespaces)
    if n.isEmpty { return nil }
    if n.count > Limits.listName { return "Use \(Limits.listName) characters or fewer." }
    if let same = others.first(where: { $0.caseInsensitiveCompare(n) == .orderedSame }) { return "There is a list named “\(same)” already. Choose another name." }
    return nil
}
func plural(_ n: Int, _ one: String, _ many: String) -> String { "\(n) \(n == 1 ? one : many)" }

struct ListForm: Equatable { var name = ""; var color: ListColor = .blue }
struct DueDraft: Equatable { var todo: Int; var value: String; var month: String }   // month is "yyyy-MM-01"
enum Col { case sidebar, content, detail }
enum Alert: Equatable { case deleteList(Int) }

struct AgentTodo: Equatable { var id: Int; var title: String; var list: String; var notes: String; var due: String; var flagged: Bool; var done: Bool }

let sampleLists = [TodoList(id: 1, name: "Reminders", color: .blue), TodoList(id: 2, name: "Groceries", color: .green),
                   TodoList(id: 3, name: "Work", color: .orange), TodoList(id: 4, name: "Trip", color: .purple)]
let sampleTodos: [TodoItem] = [
    TodoItem(id: 1, title: "Call the dentist", list: 1, notes: "Ask about the Thursday slot", due: today, flagged: true),
    TodoItem(id: 2, title: "Renew passport", list: 1, notes: "The form is on the hall shelf", due: "2026-11-27"),
    TodoItem(id: 3, title: "Milk", list: 2, due: today),
    TodoItem(id: 4, title: "Oat flakes", list: 2),
    TodoItem(id: 5, title: "Bin bags", list: 2, due: "2026-12-01"),
    TodoItem(id: 6, title: "Send the Q4 report", list: 3, notes: "Include the churn chart and the revised forecast", due: "2026-12-03", flagged: true),
    TodoItem(id: 7, title: "Review Maya’s pull request", list: 3, due: today),
    TodoItem(id: 8, title: "Book the train to Leeds", list: 4, notes: "Off-peak, window seat", due: "2026-12-12"),
    TodoItem(id: 9, title: "Pack the camera charger", list: 4, flagged: true),
    TodoItem(id: 10, title: "Water the ferns", list: 1, done: true, doneSeq: 1),
    TodoItem(id: 11, title: "Pay the electricity bill", list: 1, done: true, doneSeq: 2),
    TodoItem(id: 12, title: "Plan Monday stand-up", list: 3),
]

@MainActor final class Model: ObservableObject {
    @Published var lists: [TodoList] = sampleLists
    @Published var todos: [TodoItem] = sampleTodos
    @Published var library: Library = .smart(.today)
    @Published var selected: Int?
    @Published var column: Col = .sidebar
    @Published var draft = ""
    @Published var listForm: ListForm?
    @Published var dueDraft: DueDraft?
    @Published var alert: Alert?
    @Published var menu = false
    @Published var sidebarOverlay = false
    @Published var loadFailed = false
    @Published var banner: String?
    @Published var undo: TodoItem?
    @Published var busy = false
    @Published var hostDown = false   // the host refuses changes until Retry (for --keys fail and the self-test)
    var nextId = 100, doneCounter = 10

    // MARK: Reading
    func list(_ id: Int) -> TodoList? { lists.first { $0.id == id } }
    func listName(_ t: TodoItem) -> String { list(t.list)?.name ?? "" }
    func items(_ l: Library) -> [TodoItem] {
        switch l {
        case .smart(.today): return todos.filter { !$0.done && !$0.due.isEmpty && $0.due <= today }.sorted { ($0.due, $0.id) < ($1.due, $1.id) }
        case .smart(.scheduled): return todos.filter { !$0.done && !$0.due.isEmpty }.sorted { ($0.due, $0.id) < ($1.due, $1.id) }
        case .smart(.all): return todos.filter { !$0.done }.sorted { $0.id < $1.id }
        case .smart(.flagged): return todos.filter { !$0.done && $0.flagged }.sorted { $0.id < $1.id }
        case .smart(.completed): return todos.filter(\.done).sorted { $0.doneSeq > $1.doneSeq }
        case .list(let id): return todos.filter { !$0.done && $0.list == id }.sorted { $0.id < $1.id }
        }
    }
    var visible: [TodoItem] { items(library) }
    func count(_ l: Library) -> Int { items(l).count }
    var title: String { switch library { case .smart(let s): s.title; case .list(let id): list(id)?.name ?? "" } }
    /// Smart lists mix lists, so each row says which list it is in; a list's own rows do not need to.
    var mixed: Bool { if case .list = library { return false }; return true }
    var canCompose: Bool { if case .smart(.completed) = library { return false }; return !lists.isEmpty }
    var todo: TodoItem? { todos.first { $0.id == selected } }
    var currentListID: Int? { if case .list(let id) = library { return id }; return nil }

    /// NAV-02: the open todo is always in the list; one that left it (completed, flagged off elsewhere) closes.
    func normalize() {
        if let s = selected, !visible.contains(where: { $0.id == s }) { selected = nil }
        if case .list(let id) = library, list(id) == nil { library = .smart(.all) }
    }
    func choose(_ l: Library) { library = l; column = .content; sidebarOverlay = false; selected = nil; draft = ""; banner = nil }
    func open(_ id: Int) { selected = id; column = .detail }

    // MARK: Adding (decision 006: the list you are in decides where it goes and what it starts with)
    var canAdd: Bool { canCompose && !draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && checkTitle(draft) == nil }
    /// Every change asks the host first; when it is down nothing changes, a banner says so and typed text stays.
    func hostOK() -> Bool { if hostDown { fail("The host didn’t answer, so your change wasn’t saved.") }; return !hostDown }
    var composerTarget: String { currentListID.flatMap { list($0)?.name } ?? lists.first?.name ?? "" }
    func emptyMessage(_ l: Library) -> String {
        if lists.isEmpty { return "Add a list to keep todos in." }
        if l == .smart(.completed) { return "Nothing has been completed yet." }
        if case .smart(let s) = l, s != .all { return "Nothing here yet. Add a todo in a list, or give one a day or a flag." }
        return "Type one below."
    }
    @discardableResult func add() -> Int? {
        guard canAdd, hostOK() else { return nil }
        let target = currentListID ?? lists[0].id
        var t = TodoItem(id: nextId, title: draft.trimmingCharacters(in: .whitespacesAndNewlines), list: target)
        if case .smart(let s) = library { if s == .today || s == .scheduled { t.due = today }; if s == .flagged { t.flagged = true } }
        nextId += 1; todos.append(t); draft = ""; banner = nil
        return t.id
    }

    // MARK: Changing a todo; each edit is saved at once (decision 004)
    func toggle(_ id: Int) {
        guard hostOK(), let i = todos.firstIndex(where: { $0.id == id }) else { return }
        todos[i].done.toggle()
        if todos[i].done { doneCounter += 1; todos[i].doneSeq = doneCounter } else { todos[i].doneSeq = 0 }
        normalize()
    }
    /// A blank title keeps the old one; too long is refused. Returns whether it saved.
    @discardableResult func setTitle(_ id: Int, _ raw: String) -> Bool {
        let t = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !t.isEmpty, checkTitle(t) == nil, hostOK(), let i = todos.firstIndex(where: { $0.id == id }) else { return false }
        todos[i].title = t; return true
    }
    @discardableResult func setNotes(_ id: Int, _ s: String) -> Bool {
        guard checkNotes(s) == nil, hostOK(), let i = todos.firstIndex(where: { $0.id == id }) else { return false }
        todos[i].notes = s; return true
    }
    func setDue(_ id: Int, _ day: String) {
        guard day.isEmpty || validDay(day), hostOK(), let i = todos.firstIndex(where: { $0.id == id }) else { return }
        todos[i].due = day; normalize()
    }
    func setFlag(_ id: Int, _ on: Bool) { if hostOK(), let i = todos.firstIndex(where: { $0.id == id }) { todos[i].flagged = on; normalize() } }
    /// Delete at once, no question; Undo is offered (decision 005).
    func delete(_ id: Int) {
        guard hostOK(), let t = todos.first(where: { $0.id == id }) else { return }
        todos.removeAll { $0.id == id }; undo = t; normalize(); column = .content
    }
    func undoDelete() {
        guard hostOK() else { return }
        guard let t = undo, list(t.list) != nil else { undo = nil; return }
        todos.append(t); undo = nil
    }

    // MARK: Lists
    var nextColor: ListColor { ListColor.allCases[lists.count % ListColor.allCases.count] }
    func listFormError(_ f: ListForm) -> String? { checkListName(f.name, others: lists.map(\.name)) }
    func listFormCanSave(_ f: ListForm) -> Bool { !f.name.trimmingCharacters(in: .whitespaces).isEmpty && listFormError(f) == nil }
    func commitList() {
        guard let f = listForm, listFormCanSave(f), hostOK() else { return }
        let id = (lists.map(\.id).max() ?? 0) + 1
        lists.append(TodoList(id: id, name: f.name.trimmingCharacters(in: .whitespaces), color: f.color))
        listForm = nil; choose(.list(id))
    }
    var canDeleteList: Bool { lists.count > 1 && currentListID != nil }
    func deleteList(_ id: Int) {
        guard lists.count > 1, hostOK() else { alert = nil; return }
        lists.removeAll { $0.id == id }; todos.removeAll { $0.list == id }; alert = nil; menu = false
        if undo?.list == id { undo = nil }
        if currentListID == id || list(currentListID ?? -1) == nil, case .list = library { library = .smart(.all) }
        selected = nil; column = .content; normalize()
    }

    // MARK: Failure (story 009)
    func fail(_ s: String) { banner = s }
    func retry() { banner = nil; loadFailed = false; hostDown = false }
    func saveDue() { if let d = dueDraft { setDue(d.todo, d.value) }; if !hostDown { dueDraft = nil } }
    func cancelDue() { dueDraft = nil }

    // MARK: Agent operations (design 001); read the same data, return plain sentences
    func agentList(list name: String? = nil, completed: Bool = false) -> (todos: [AgentTodo], error: String?) {
        var src = todos
        if let raw = name?.trimmingCharacters(in: .whitespaces), !raw.isEmpty {
            guard let l = lists.first(where: { $0.name.caseInsensitiveCompare(raw) == .orderedSame }) else { return ([], "There is no list called \(raw).") }
            src = src.filter { $0.list == l.id }
        }
        let rows = completed ? Array(src.filter(\.done).sorted { $0.doneSeq > $1.doneSeq }.prefix(500)) : src.filter { !$0.done }.sorted { $0.id < $1.id }
        return (rows.map { AgentTodo(id: $0.id, title: $0.title, list: listName($0), notes: $0.notes, due: $0.due, flagged: $0.flagged, done: $0.done) }, nil)
    }
    func agentAdd(title: String, list name: String? = nil, notes: String = "", due: String = "", flagged: Bool = false) -> (id: Int?, list: String?, error: String?) {
        let t = title.trimmingCharacters(in: .whitespacesAndNewlines)
        if t.isEmpty { return (nil, nil, "A todo needs a title.") }
        if t.count > Limits.title { return (nil, nil, "A title can have at most \(Limits.title) characters.") }
        if notes.count > Limits.notes { return (nil, nil, "Notes can have at most \(Limits.notes.formatted()) characters.") }
        if !due.isEmpty && !validDay(due) { return (nil, nil, "A day is written like 2026-06-09.") }
        var target = lists.first
        if let raw = name?.trimmingCharacters(in: .whitespaces), !raw.isEmpty {
            guard let l = lists.first(where: { $0.name.caseInsensitiveCompare(raw) == .orderedSame }) else { return (nil, nil, "There is no list called \(raw).") }
            target = l
        }
        guard let l = target else { return (nil, nil, "There are no lists yet.") }
        let id = nextId; nextId += 1
        todos.append(TodoItem(id: id, title: t, list: l.id, notes: notes, due: due, flagged: flagged)); normalize()
        return (id, l.name, nil)
    }
    func agentComplete(_ id: Int) -> (title: String?, error: String?) {
        guard let t = todos.first(where: { $0.id == id }) else { return (nil, "There is no such todo.") }
        if !t.done { toggle(id) }
        return (t.title, nil)
    }

    // MARK: Script (for --render and live start state)
    func apply(script: String) {
        for t in script.split(separator: ",").map(String.init) {
            let k = t.split(separator: ":", maxSplits: 1).first.map(String.init) ?? t
            let v = t.contains(":") ? String(t[t.index(after: t.firstIndex(of: ":")!)...]).replacingOccurrences(of: "_", with: " ") : ""   // "_" stands for a space so a script has none
            switch k {
            case "smart":
                let s = Smart.allCases.first { $0.title.lowercased() == v } ?? .today; library = .smart(s); column = .content; selected = nil
            case "list": if let l = lists.first(where: { $0.name == v }) { library = .list(l.id); column = .content; selected = nil }
            case "select": if let x = todos.first(where: { $0.title == v }) { selected = x.id; column = .detail }
            case "col": column = v == "sidebar" ? .sidebar : v == "content" ? .content : .detail
            case "draft": draft = v
            case "sidebar": sidebarOverlay = true
            case "menu": menu = true
            case "newlist": listForm = ListForm(color: nextColor)
            case "newlist-error": listForm = ListForm(name: "groceries", color: .red)
            case "newlist-long": listForm = ListForm(name: String(repeating: "Holiday plans ", count: 6), color: .purple)
            case "due": if let x = todo { dueDraft = DueDraft(todo: x.id, value: x.due, month: String((x.due.isEmpty ? today : x.due).prefix(7)) + "-01") }
            case "due-month": if var d = dueDraft { d.month = v + "-01"; dueDraft = d }
            case "delete-list": if let id = currentListID { alert = .deleteList(id) }
            case "toasted": delete(9)
            case "fail": hostDown = true; banner = "The host didn’t answer, so your change wasn’t saved."
            case "loadfail": loadFailed = true
            case "empty": todos = []; selected = nil
            case "nolists": todos = []; lists = []; selected = nil; library = .smart(.all)
            case "busy": busy = true
            case "title-long":
                if let i = todos.firstIndex(where: { $0.id == (selected ?? 1) }) { todos[i].title = "Draft the long-form proposal for the Leeds office move, including the budget, the timeline, the risks and a plan for telling the team before the holidays begin" }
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
    /// The system fill an off switch uses (plain grey, no outline) and the system green of an on switch (D1: the standard look).
    static let fill = dyn(NSColor(srgbRed: 120 / 255, green: 120 / 255, blue: 128 / 255, alpha: 0.2), NSColor(srgbRed: 120 / 255, green: 120 / 255, blue: 128 / 255, alpha: 0.36))
    static let systemGreen = dyn(rgb(0x34c759), rgb(0x30d158))
    static let fill2 = dyn(NSColor(srgbRed: 120 / 255, green: 120 / 255, blue: 128 / 255, alpha: 0.16), NSColor(srgbRed: 120 / 255, green: 120 / 255, blue: 128 / 255, alpha: 0.32))
    static let fill3 = dyn(NSColor(srgbRed: 118 / 255, green: 118 / 255, blue: 128 / 255, alpha: 0.12), NSColor(srgbRed: 118 / 255, green: 118 / 255, blue: 128 / 255, alpha: 0.24))
    static let fill4 = dyn(NSColor(srgbRed: 116 / 255, green: 116 / 255, blue: 128 / 255, alpha: 0.08), NSColor(srgbRed: 118 / 255, green: 118 / 255, blue: 128 / 255, alpha: 0.18))
    static let bgElevated = dyn(rgb(0xffffff), rgb(0x1c1c1e))
    static let bgGroupedElevated = dyn(rgb(0xf2f2f7), rgb(0x1c1c1e))
    static let bgGroupedElevated2 = dyn(rgb(0xffffff), rgb(0x2c2c2e))
    /// The --ios-* colours used for list tiles, in ListColor order, then the grey for All and Completed.
    static let palette: [NSColor] = [
        dyn(rgb(0x007aff), rgb(0x0a84ff)), dyn(rgb(0xff3b30), rgb(0xff453a)), dyn(rgb(0xff9500), rgb(0xff9f0a)), dyn(rgb(0xffcc00), rgb(0xffd60a)),
        dyn(rgb(0x34c759), rgb(0x30d158)), dyn(rgb(0xaf52de), rgb(0xbf5af2)), dyn(rgb(0xa2845e), rgb(0xac8e68)), dyn(rgb(0x8e8e93), rgb(0x8e8e93))]
    static let grey = 7
    /// Glyph on a tile: white or black, whichever holds the higher contrast (a glyph needs 3:1, COLOR-16).
    static func glyph(on tile: NSColor, _ a: NSAppearance.Name) -> NSColor { contrast(.white, tile, a) >= contrast(.black, tile, a) ? .white : .black }
}
extension Color {
    static let tint = Color(nsColor: Tok.tint), tintFill = Color(nsColor: Tok.tintFill), red = Color(nsColor: Tok.red)
    static let label = Color(nsColor: Tok.label), label2 = Color(nsColor: Tok.label2), label3 = Color(nsColor: Tok.label3)
    static let sep = Color(nsColor: Tok.separator), fill = Color(nsColor: Tok.fill), fill2 = Color(nsColor: Tok.fill2), fill3 = Color(nsColor: Tok.fill3), fill4 = Color(nsColor: Tok.fill4)
    static let elevated = Color(nsColor: Tok.bgElevated), grouped = Color(nsColor: Tok.bgGroupedElevated), groupedRow = Color(nsColor: Tok.bgGroupedElevated2)
}
enum T {   // the ramp: size / leading
    static let largeTitle = Font.system(size: 34, weight: .bold)
    static let title3 = Font.system(size: 20, weight: .semibold)
    static let headline = Font.system(size: 17, weight: .semibold)
    static let body = Font.system(size: 17)
    static let bodyBold = Font.system(size: 17, weight: .semibold)
    static let sub = Font.system(size: 15)
    static let subBold = Font.system(size: 15, weight: .semibold)
    static let foot = Font.system(size: 13)
}
let renderMode = CommandLine.arguments.contains("--render")
let railWidth: CGFloat = 700   // one column below this (LAYOUT-10)

@MainActor func tileIndex(_ l: Library, _ m: Model?) -> Int {
    switch l {
    case .smart(.today): return ListColor.blue.rawValue
    case .smart(.scheduled): return ListColor.red.rawValue
    case .smart(.all): return Tok.grey
    case .smart(.flagged): return ListColor.orange.rawValue
    case .smart(.completed): return Tok.grey
    case .list(let id): return m?.list(id)?.color.rawValue ?? 0
    }
}
func tileGlyphNS(_ i: Int) -> NSColor { dyn(Tok.glyph(on: Tok.palette[i], .aqua), Tok.glyph(on: Tok.palette[i], .darkAqua)) }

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
    var confirm = false; var enabled = true
    var shortcut: (KeyEquivalent, EventModifiers)? = nil
    var action: () -> Void = {}
}
/// A navigation bar: 50 pt, leading and trailing plain items, an inline Headline title (NAV-07/10/11, TYPE-08).
struct NavBar: View {
    var title: String; var leading: [BarItem] = []; var trailing: [BarItem] = []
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
            ZStack {
                Text(title).font(T.headline).foregroundStyle(Color.label).lineLimit(1).truncationMode(.tail)
                    .padding(.leading, 16 + width(lead) + 4).padding(.trailing, 16 + width(trailing) + 4).opacity(title.isEmpty ? 0 : 1).accessibilityAddTraits(title.isEmpty ? [] : .isHeader)
                HStack(spacing: 0) {
                    ForEach(Array(lead.enumerated()), id: \.offset) { item($0.element) }
                    Spacer(minLength: 0)
                    ForEach(Array(trailing.enumerated()), id: \.offset) { item($0.element) }
                }.padding(.horizontal, 16)
            }.frame(width: g.size.width, height: g.size.height)
        }.frame(height: 50)
    }
}
/// An inset-grouped section: Footnote caps header, rows on the grouped-row fill, Footnote footer (TYPE-12/14, LIST-10).
struct Section_<Content: View>: View {
    var header: String?; var footer: String?; var footerError = false
    @ViewBuilder var content: Content
    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            if let h = header { Text(h.uppercased()).font(T.foot).foregroundStyle(Color.label2).padding(.horizontal, 16).accessibilityAddTraits(.isHeader) }
            VStack(spacing: 0) { content }.background(Color.groupedRow).clipShape(RoundedRectangle(cornerRadius: 10))
            if let f = footer {
                Text(f).font(T.foot).foregroundStyle(footerError ? Color.red : Color.label2).padding(.horizontal, 16)
                    .fixedSize(horizontal: false, vertical: true).accessibilityLabel(footerError ? "Error: \(f)" : f)
            }
        }
    }
}
struct Hairline: View { var inset: CGFloat = 16; var body: some View { Rectangle().fill(Color.sep).frame(height: 0.5).padding(.leading, inset) } }

/// A coloured 29 pt icon tile (a --ios-* colour, glyph chosen by contrast, COLOR-16).
struct IconTile: View {
    var index: Int; var symbol: String; var size: CGFloat = 29
    var body: some View {
        RoundedRectangle(cornerRadius: size > 30 ? 8 : 6).fill(Color(nsColor: Tok.palette[index])).frame(width: size, height: size)
            .overlay(Image(systemName: symbol).font(.system(size: size * 0.48, weight: .semibold)).foregroundStyle(Color(nsColor: tileGlyphNS(index))))
            .accessibilityHidden(true)
    }
}
/// A switch drawn here so it renders (ImageRenderer cannot draw the AppKit one), as the iPadOS switch looks: 51 x 31, system
/// green when on, plain grey when off, no outline, a white thumb with its own shadow. The track alone does not reach 3:1 on a
/// row; that is the platform control's own contrast (see Known limits), and the thumb's side also carries Off and On. The hit
/// area is 51 x 44 and the control is centred in its row.
struct Switch: View {
    var on: Bool; var label: String; var action: () -> Void
    var body: some View {
        Button(action: action) {
            ZStack(alignment: on ? .trailing : .leading) {
                Capsule().fill(on ? Color(nsColor: Tok.systemGreen) : Color.fill).frame(width: 51, height: 31)
                Circle().fill(Color.white).frame(width: 27, height: 27).shadow(color: .black.opacity(0.25), radius: 2, y: 1).padding(2)
            }.frame(width: 51, height: 44).contentShape(Rectangle())
        }.buttonStyle(.plain).accessibilityLabel(label).accessibilityValue(on ? "On" : "Off").accessibilityAddTraits(.isToggle)
    }
}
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
struct FilledStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.font(T.bodyBold).foregroundStyle(Color.white).padding(.horizontal, 20).frame(minHeight: 50)
            .background(Color.tintFill.opacity(configuration.isPressed ? 0.8 : 1), in: RoundedRectangle(cornerRadius: 12))
    }
}
/// A banner for a failed call: one sentence and Retry (FEED rules).
struct Banner: View {
    var text: String; var retry: () -> Void
    var body: some View {
        HStack(alignment: .top, spacing: 10) {
            Image(systemName: "exclamationmark.triangle.fill").foregroundStyle(Color.red).accessibilityHidden(true)
            Text(text).font(T.sub).foregroundStyle(Color.label).fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 0)
            Button("Retry", action: retry).buttonStyle(.plain).font(T.bodyBold).foregroundStyle(Color.tint).frame(minWidth: 44, minHeight: 44).contentShape(Rectangle())
        }.padding(.leading, 14).padding(.vertical, 4).padding(.trailing, 4).background(Color.groupedRow, in: RoundedRectangle(cornerRadius: 14))
        .overlay(RoundedRectangle(cornerRadius: 14).stroke(Color.sep, lineWidth: 0.5)).accessibilityElement(children: .contain)
    }
}
struct Toast: View {
    var text: String; var action: (String, () -> Void)? = nil
    var body: some View {
        HStack(spacing: 12) {
            Text(text).font(T.sub).foregroundStyle(Color.label).lineLimit(1).truncationMode(.tail)
            if let a = action { Button(a.0, action: a.1).buttonStyle(.plain).keyboardShortcut("z", modifiers: .command).font(T.subBold).foregroundStyle(Color.tint).frame(minWidth: 44, minHeight: 44).contentShape(Rectangle()) }
        }.padding(.leading, 16).padding(.trailing, action == nil ? 16 : 4).frame(height: 44).frame(maxWidth: 420)
        .background(Color.elevated, in: RoundedRectangle(cornerRadius: 14)).overlay(RoundedRectangle(cornerRadius: 14).stroke(Color.sep, lineWidth: 0.5)).compositingGroup()
        .shadow(color: .black.opacity(0.2), radius: 12, y: 4).accessibilityElement(children: .contain)
    }
}

// MARK: - Columns

/// The sidebar: five smart lists as cards with counts, then My Lists, then New List (NAV-05).
struct SidebarColumn: View {
    @ObservedObject var m: Model
    var collapsed: Bool
    func card(_ s: Smart) -> some View {
        let l = Library.smart(s); let on = !collapsed && m.library == l; let n = m.count(l)
        return Button { m.choose(l) } label: {
            VStack(alignment: .leading, spacing: 6) {
                HStack(alignment: .top) {
                    IconTile(index: tileIndex(l, m), symbol: s.symbol, size: 32)
                    Spacer()
                    Text("\(n)").font(Font.system(size: 28, weight: .bold)).monospacedDigit().foregroundStyle(on ? Color.white : Color.label)
                }
                Text(s.title).font(T.bodyBold).foregroundStyle(on ? Color.white : Color.label2).lineLimit(1)
            }
            .padding(12).frame(maxWidth: .infinity, minHeight: 72, alignment: .leading).contentShape(Rectangle())
            .background(on ? Color.tintFill : Color.groupedRow, in: RoundedRectangle(cornerRadius: 10))
        }.buttonStyle(.plain).accessibilityElement(children: .ignore).accessibilityLabel("\(s.title), \(plural(n, "todo", "todos"))")
        .accessibilityAddTraits(on ? [.isButton, .isSelected] : .isButton)
    }
    func listRow(_ l: TodoList, last: Bool) -> some View {
        let lib = Library.list(l.id); let on = !collapsed && m.library == lib; let n = m.count(lib)
        return VStack(spacing: 0) {
            Button { m.choose(lib) } label: {
                HStack(spacing: 12) {
                    IconTile(index: l.color.rawValue, symbol: "list.bullet")
                    Text(l.name).font(T.body).foregroundStyle(on ? Color.white : Color.label).lineLimit(1).truncationMode(.tail)
                    Spacer(minLength: 4)
                    Text("\(n)").font(T.body).monospacedDigit().foregroundStyle(on ? Color.white : Color.label2)
                    if collapsed { Image(systemName: "chevron.right").font(.system(size: 13, weight: .semibold)).foregroundStyle(Color.label3) }
                }.padding(.horizontal, 16).frame(minHeight: 44).contentShape(Rectangle()).background(on ? Color.tintFill : Color.clear)
            }.buttonStyle(.plain)
            if !last { Hairline(inset: 57) }
        }.accessibilityElement(children: .ignore).accessibilityLabel("\(l.name), \(l.color.name), \(plural(n, "open todo", "open todos"))")
        .accessibilityAddTraits(on ? [.isButton, .isSelected] : .isButton)
    }
    var body: some View {
        VStack(spacing: 0) {
            NavBar(title: "")
            Text("Lists").font(T.largeTitle).foregroundStyle(Color.label).frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, 24).padding(.bottom, 8).accessibilityAddTraits(.isHeader)
            if m.loadFailed {
                EmptyState(symbol: "exclamationmark.triangle", title: "Todos Didn’t Load", message: "The host didn’t answer. Check that it is running, then try again.", action: ("Try Again", { m.retry() }))
            } else {
                Scroller {
                    VStack(alignment: .leading, spacing: 22) {
                        Grid(horizontalSpacing: 10, verticalSpacing: 10) {
                            GridRow { card(.today); card(.scheduled) }
                            GridRow { card(.all); card(.flagged) }
                            GridRow { card(.completed); Color.clear.frame(height: 0) }
                        }.padding(.horizontal, 16)
                        if m.lists.isEmpty {
                            Text("Add a list to keep todos in.").font(T.sub).foregroundStyle(Color.label2).padding(.horizontal, 24)
                        } else {
                            VStack(alignment: .leading, spacing: 8) {
                                Text("My Lists").font(T.headline).foregroundStyle(Color.label).padding(.horizontal, 24).accessibilityAddTraits(.isHeader)
                                VStack(spacing: 0) { ForEach(Array(m.lists.enumerated()), id: \.element.id) { i, l in listRow(l, last: i == m.lists.count - 1) } }
                                    .background(Color.groupedRow).clipShape(RoundedRectangle(cornerRadius: 10)).padding(.horizontal, 16)
                            }
                        }
                    }.padding(.top, 4).padding(.bottom, 12)
                }
                Divider()
                Button { m.sidebarOverlay = false; m.listForm = ListForm(color: m.nextColor) } label: {
                    Label("New List", systemImage: "plus.circle.fill").font(T.bodyBold).foregroundStyle(Color.tint).frame(maxWidth: .infinity, alignment: .leading)
                        .padding(.horizontal, 24).frame(minHeight: 50).contentShape(Rectangle())
                }.buttonStyle(.plain).keyboardShortcut("n", modifiers: [.command, .shift]).accessibilityLabel("New List")
            }
        }.background(Color.grouped)
    }
}

/// The failed-change banner sits over the foot of the column the person is editing in: the todos, and the details on a stack.
struct BannerOverlay: ViewModifier {
    @ObservedObject var m: Model; var lift: CGFloat; var enabled = true
    func body(content: Content) -> some View {
        content.overlay(alignment: .bottom) {
            if enabled, let b = m.banner, !m.loadFailed {
                Banner(text: b, retry: { m.retry() }).padding(.horizontal, 16).padding(.bottom, lift).accessibilityAddTraits(.updatesFrequently)
            }
        }
    }
}
/// The todos in the chosen list: Large Title and count, rows with a checkbox, the composer at the foot.
struct ContentColumn: View {
    @ObservedObject var m: Model
    var collapsed: Bool
    var sidebarButton = false
    func rowText(_ t: TodoItem) -> [(String, Bool)] {
        var parts: [(String, Bool)] = []
        if m.mixed { parts.append((m.listName(t), false)) }
        if t.flagged && !t.done { parts.append(("Flagged", false)) }
        if !t.due.isEmpty { parts.append((dayLabel(t.due), isOverdue(t))) }
        return parts
    }
    func todoRow(_ t: TodoItem, last: Bool) -> some View {
        let on = !collapsed && m.selected == t.id
        let parts = rowText(t)
        return VStack(spacing: 0) {
            HStack(alignment: .top, spacing: 0) {
                Button { m.toggle(t.id) } label: {
                    ZStack {
                        Circle().stroke(t.done ? Color.clear : (on ? Color.white : Color.label2), lineWidth: 1.5).frame(width: 24, height: 24)
                        if t.done { Circle().fill(on ? Color.white : Color.tintFill).frame(width: 24, height: 24).overlay(Image(systemName: "checkmark").font(.system(size: 12, weight: .bold)).foregroundStyle(on ? Color.tintFill : Color.white)) }
                    }.frame(width: 44, height: 44).contentShape(Rectangle())
                }.buttonStyle(.plain).accessibilityLabel(t.done ? "Mark \(t.title) not done" : "Mark \(t.title) done").accessibilityAddTraits(.isToggle)
                Button { m.open(t.id) } label: {
                    HStack(alignment: .top, spacing: 8) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(t.title).font(T.body).foregroundStyle(on ? Color.white : t.done ? Color.label2 : Color.label).lineLimit(2).multilineTextAlignment(.leading)
                            if !parts.isEmpty {
                                HStack(spacing: 4) {
                                    ForEach(Array(parts.enumerated()), id: \.offset) { i, p in
                                        if i > 0 { Text("·").foregroundStyle(on ? Color.white : Color.label2) }
                                        // A long line gives way in the list name only (single line, tail); Flagged and the day always show whole.
                                        let isList = m.mixed && i == 0
                                        Text(p.0).font(p.1 ? T.subBold : T.sub).foregroundStyle(on ? Color.white : p.1 ? Color.red : Color.label2)
                                            .lineLimit(1).truncationMode(.tail).fixedSize(horizontal: !isList, vertical: false).layoutPriority(isList ? 0 : 1)
                                    }
                                }.lineLimit(1)
                            }
                            if !t.notes.isEmpty { Text(t.notes).font(T.sub).foregroundStyle(on ? Color.white : Color.label2).lineLimit(1) }
                        }
                        Spacer(minLength: 4)
                        if collapsed { Image(systemName: "chevron.right").font(.system(size: 13, weight: .semibold)).foregroundStyle(Color.label3).padding(.top, 4) }
                    }.padding(.vertical, 10).padding(.trailing, 16).frame(minHeight: 44, alignment: .top).contentShape(Rectangle())
                }.buttonStyle(.plain)
            }
            .padding(.leading, 4).background(on ? Color.tintFill : Color.clear)
            if !last { Hairline(inset: 48) }
        }
        .accessibilityElement(children: .contain)
    }
    var composer: some View {
        HStack(spacing: 8) {
            Image(systemName: "plus.circle.fill").font(.system(size: 22)).foregroundStyle(m.canAdd ? Color.tint : Color.label3).accessibilityHidden(true)
            if renderMode { Text(m.draft.isEmpty ? "New Todo in \(m.composerTarget)" : m.draft).font(T.body).foregroundStyle(m.draft.isEmpty ? Color.label2 : Color.label).frame(maxWidth: .infinity, alignment: .leading) }
            else { TextField("New Todo in \(m.composerTarget)", text: $m.draft).textFieldStyle(.plain).font(T.body).onSubmit { m.add() }.accessibilityLabel("New todo title") }
            Button("Add") { m.add() }.buttonStyle(.plain).font(T.bodyBold).foregroundStyle(m.canAdd ? Color.tint : Color.label3).disabled(!m.canAdd)
                .frame(minWidth: 44, minHeight: 44).contentShape(Rectangle()).accessibilityLabel("Add todo")
        }.padding(.horizontal, 16).frame(minHeight: 50).background(Color.elevated)
    }
    var body: some View {
        VStack(spacing: 0) {
            NavBar(title: "",
                   leading: collapsed ? [BarItem(title: "‹ Lists", label: "Lists", action: { m.column = .sidebar })] : sidebarButton ? [BarItem(symbol: "sidebar.leading", label: "Show Lists", action: { m.sidebarOverlay = true })] : [],
                   trailing: m.canDeleteList ? [BarItem(symbol: "ellipsis.circle", label: "More for list", action: { m.menu = true })] : [])
            if m.loadFailed {
                EmptyState(symbol: "exclamationmark.triangle", title: "Todos Didn’t Load", message: "The host didn’t answer. Check that it is running, then try again.", action: ("Try Again", { m.retry() }))
            } else {
                VStack(alignment: .leading, spacing: 2) {
                    Text(m.title).font(T.largeTitle).foregroundStyle(Color.label).lineLimit(1).truncationMode(.tail).accessibilityAddTraits(.isHeader)
                    Text(plural(m.visible.count, "Todo", "Todos")).font(T.foot).foregroundStyle(Color.label2)
                }.frame(maxWidth: .infinity, alignment: .leading).padding(.horizontal, 24).padding(.bottom, 8)
                if m.visible.isEmpty {
                    EmptyState(symbol: m.lists.isEmpty ? "list.bullet" : "checkmark.circle", title: m.lists.isEmpty ? "No Lists" : "No Todos",
                               message: m.emptyMessage(m.library))
                } else {
                    Scroller {
                        VStack(spacing: 0) { ForEach(Array(m.visible.enumerated()), id: \.element.id) { i, t in todoRow(t, last: i == m.visible.count - 1) } }
                            .background(Color.groupedRow).clipShape(RoundedRectangle(cornerRadius: 10)).padding(.horizontal, 16).padding(.bottom, 16)
                    }
                }
                if m.canCompose { Divider(); composer }
            }
        }.background(Color.grouped)
        .modifier(BannerOverlay(m: m, lift: m.canCompose ? 66 : 16))
        .overlay(alignment: .bottom) {
            if let u = m.undo, m.banner == nil {
                Toast(text: "Deleted “\(u.title)”", action: ("Undo Delete", { m.undoDelete() }))
                    .padding(.bottom, 66).padding(.horizontal, 16)
                    .onAppear { if !renderMode { AccessibilityNotification.Announcement("Todo deleted. Undo available.").post() } }
            }
        }
        .overlay(alignment: .topTrailing) { if m.menu { PullDown(items: [MenuItem(title: "Delete List…", symbol: "trash", danger: true) { m.alert = .deleteList(m.currentListID ?? 0) }], dismiss: { m.menu = false }).padding(.top, 50).padding(.trailing, 12) } }
    }
}

/// The todo's details: title, notes, Due, Flagged, its list, Delete Todo. Every edit is kept at once.
struct DetailColumn: View {
    @ObservedObject var m: Model
    var collapsed: Bool
    var body: some View {
        VStack(spacing: 0) {
            if let t = m.todo { DetailBody(m: m, t: t, collapsed: collapsed).id(t.id) }
            else {
                NavBar(title: "", leading: collapsed ? [BarItem(title: "‹ \(m.title)", label: "Back", action: { m.column = .content })] : [])
                EmptyState(symbol: "checklist", title: "No Todo Selected", message: "Choose a todo to see its details.")
            }
        }.background(Color.grouped).modifier(BannerOverlay(m: m, lift: 16, enabled: collapsed))
    }
}
struct DetailBody: View {
    @ObservedObject var m: Model
    var t: TodoItem; var collapsed: Bool
    @State var title = ""; @State var notes = ""; @State var flagged = false
    init(m: Model, t: TodoItem, collapsed: Bool) {
        self.m = m; self.t = t; self.collapsed = collapsed
        _title = State(initialValue: t.title); _notes = State(initialValue: t.notes); _flagged = State(initialValue: t.flagged)
    }
    var body: some View {
        let titleErr = checkTitle(title), notesErr = checkNotes(notes)
        let _ = ()
        VStack(spacing: 0) {
            NavBar(title: "Details", leading: collapsed ? [BarItem(title: "‹ \(m.title)", label: "Back", action: { m.column = .content })] : [])
            Color.clear.frame(height: 0).onChange(of: title) { _, v in m.setTitle(t.id, v) }.onChange(of: notes) { _, v in m.setNotes(t.id, v) }   // saved as typed (decision 004)
            Scroller {
                VStack(alignment: .leading, spacing: 24) {
                    Section_(footer: titleErr ?? (title.trimmingCharacters(in: .whitespaces).isEmpty ? "A todo needs a title. The old one comes back if you leave this blank." : nil), footerError: titleErr != nil) {
                        field("Title", $title, "Title", multiline: true, invalid: titleErr != nil, commit: { if !m.setTitle(t.id, title) { title = t.title } })
                    }
                    Section_(header: "Notes", footer: notesErr, footerError: notesErr != nil) {
                        field("Notes", $notes, "Add notes", multiline: true, invalid: notesErr != nil, commit: { if notesErr == nil { m.setNotes(t.id, notes) } })
                    }
                    Section_(header: "Details") {
                        Button { m.dueDraft = DueDraft(todo: t.id, value: t.due, month: String((t.due.isEmpty ? today : t.due).prefix(7)) + "-01") } label: {
                            HStack(spacing: 12) {
                                IconTile(index: ListColor.red.rawValue, symbol: "calendar")
                                Text("Due").font(T.body).foregroundStyle(Color.label)
                                Spacer()
                                Text(t.due.isEmpty ? "None" : dayLabel(t.due)).font(isOverdue(t) ? T.bodyBold : T.body).foregroundStyle(isOverdue(t) ? Color.red : Color.label2)
                                Image(systemName: "chevron.right").font(.system(size: 13, weight: .semibold)).foregroundStyle(Color.label3)
                            }.padding(.horizontal, 16).frame(minHeight: 44).contentShape(Rectangle())
                        }.buttonStyle(.plain).accessibilityLabel("Due, \(t.due.isEmpty ? "none" : dayLabel(t.due))")
                        Hairline(inset: 57)
                        HStack(spacing: 12) {
                            IconTile(index: ListColor.orange.rawValue, symbol: "flag.fill")
                            Text("Flagged").font(T.body).foregroundStyle(Color.label); Spacer()
                            Switch(on: flagged, label: "Flagged") { flagged.toggle(); m.setFlag(t.id, flagged) }
                        }.padding(.horizontal, 16).frame(minHeight: 44)
                        Hairline(inset: 57)
                        HStack(spacing: 12) {
                            IconTile(index: m.list(t.list)?.color.rawValue ?? 0, symbol: "list.bullet")
                            Text("List").font(T.body).foregroundStyle(Color.label); Spacer()
                            Text(m.listName(t)).font(T.body).foregroundStyle(Color.label2).lineLimit(1)
                        }.padding(.horizontal, 16).frame(minHeight: 44).accessibilityElement(children: .combine)
                    }
                    Section_ {
                        Button { m.delete(t.id) } label: {
                            Text("Delete Todo").font(T.body).foregroundStyle(Color.red).frame(maxWidth: .infinity).frame(minHeight: 44).contentShape(Rectangle())
                        }.buttonStyle(.plain)
                    }
                }.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 24).frame(maxWidth: .infinity, alignment: .leading)
            }
        }
    }
    func field(_ label: String, _ text: Binding<String>, _ placeholder: String, multiline: Bool, invalid: Bool, commit: @escaping () -> Void) -> some View {
        Group {
            if renderMode { Text(text.wrappedValue.isEmpty ? placeholder : text.wrappedValue).font(T.body).foregroundStyle(text.wrappedValue.isEmpty ? Color.label2 : invalid ? Color.red : Color.label).frame(maxWidth: .infinity, alignment: .leading).fixedSize(horizontal: false, vertical: true) }
            else { TextField(placeholder, text: text, axis: .vertical).textFieldStyle(.plain).font(T.body).onSubmit(commit).accessibilityLabel(label) }
        }.padding(.horizontal, 16).padding(.vertical, 12).frame(minHeight: 44, alignment: .topLeading)
    }
}

// MARK: - Overlays: menu, sheets, alert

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
        .shadow(color: .black.opacity(0.2), radius: 20, y: 10).overlay(RoundedRectangle(cornerRadius: 14).stroke(Color.sep, lineWidth: 0.5))
    }
}

/// New List: a Name and a colour (the next in turn is chosen). Add stays unavailable until there is a name.
struct ListSheet: View {
    @ObservedObject var m: Model
    @State var form: ListForm
    init(m: Model, form: ListForm) { self.m = m; _form = State(initialValue: form) }
    var body: some View {
        let err = m.listFormError(form)
        VStack(spacing: 0) {
            NavBar(title: "New List", leading: [BarItem(title: "Cancel", label: "Cancel", shortcut: (.escape, []), action: { m.listForm = nil })],
                   trailing: [BarItem(title: "Add", label: "Add", confirm: true, enabled: m.listFormCanSave(form), shortcut: (.return, []), action: { m.listForm = form; m.commitList() })])
            VStack(alignment: .leading, spacing: 24) {
                Section_(footer: err, footerError: err != nil) {
                    HStack(spacing: 12) {
                        Text("Name").font(T.body).foregroundStyle(Color.label).frame(width: 96, alignment: .leading)
                        if renderMode { Text(form.name.isEmpty ? "Groceries" : form.name).font(T.body).foregroundStyle(form.name.isEmpty ? Color.label2 : err != nil ? Color.red : Color.label).lineLimit(1).frame(maxWidth: .infinity, alignment: .leading) }
                        else { TextField("Groceries", text: $form.name).textFieldStyle(.plain).font(T.body).accessibilityLabel("List name") }
                    }.padding(.horizontal, 16).frame(minHeight: 44)
                }
                Section_(header: "Colour") {
                    HStack(spacing: 0) {
                        ForEach(ListColor.allCases, id: \.rawValue) { c in
                            Button { form.color = c } label: {
                                ZStack {
                                    Circle().fill(Color(nsColor: Tok.palette[c.rawValue])).frame(width: 30, height: 30)
                                    if form.color == c { Circle().stroke(Color.label, lineWidth: 2).frame(width: 38, height: 38); Image(systemName: "checkmark").font(.system(size: 13, weight: .bold)).foregroundStyle(Color(nsColor: tileGlyphNS(c.rawValue))) }
                                }.frame(maxWidth: .infinity, minHeight: 48).contentShape(Rectangle())
                            }.buttonStyle(.plain).accessibilityLabel(c.name).accessibilityAddTraits(form.color == c ? [.isButton, .isSelected] : .isButton)
                        }
                    }.padding(.horizontal, 0)
                }
            }.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 20).frame(maxWidth: .infinity, alignment: .leading)
        }
        .background(Color.grouped, in: RoundedRectangle(cornerRadius: 14)).compositingGroup().shadow(color: .black.opacity(0.2), radius: 20, y: 10)
        .onChange(of: form) { _, f in m.listForm = f }
    }
}

/// Due: quick days, a month of days, Clear Date. Choosing a day changes the draft; Save keeps it.
struct DueSheet: View {
    @ObservedObject var m: Model
    @State var d: DueDraft
    var maxHeight: CGFloat = 700
    init(m: Model, d: DueDraft, maxHeight: CGFloat) { self.m = m; _d = State(initialValue: d); self.maxHeight = maxHeight }
    func quick(_ title: String, _ day: String) -> some View {
        Button { d.value = day; d.month = String(day.prefix(7)) + "-01" } label: {
            Text(title).font(T.sub).foregroundStyle(d.value == day ? Color.white : Color.label).frame(maxWidth: .infinity, minHeight: 44)
                .background(d.value == day ? Color.tintFill : Color.fill3, in: RoundedRectangle(cornerRadius: 10))
        }.buttonStyle(.plain).accessibilityLabel("\(title), \(dayLabel(day))")
    }
    func shiftMonth(_ n: Int) { d.month = addDays(d.month, n > 0 ? 31 : -1).prefix(7) + "-01" }
    var body: some View {
        VStack(spacing: 0) {
            NavBar(title: "Due", leading: [BarItem(title: "Cancel", label: "Cancel", shortcut: (.escape, []), action: { m.cancelDue() })],
                   trailing: [BarItem(title: "Save", label: "Save", confirm: true, shortcut: (.return, []), action: { m.dueDraft = d; m.saveDue() })])
            ViewThatFits(in: .vertical) {   // the sheet is the size of its content; it scrolls only when the window is shorter (MODAL-18)
                dueContent.fixedSize(horizontal: false, vertical: true)
                Scroller { dueContent }
            }
        }
        .frame(maxHeight: maxHeight).background(Color.grouped, in: RoundedRectangle(cornerRadius: 14)).compositingGroup().shadow(color: .black.opacity(0.2), radius: 20, y: 10)
        .onChange(of: d) { _, v in m.dueDraft = v }
    }
    var dueContent: some View {
        let first = parseDay(d.month)!; let n = utc.range(of: .day, in: .month, for: first)!.count; let lead = (utc.component(.weekday, from: first) + 5) % 7   // Monday first, as the en_GB dates
        let monthName: String = { let f = DateFormatter(); f.calendar = utc; f.timeZone = utc.timeZone; f.locale = Locale(identifier: "en_GB"); f.dateFormat = "MMMM yyyy"; return f.string(from: first) }()
        return VStack(alignment: .leading, spacing: 20) {
                HStack(spacing: 8) { quick("Today", today); quick("Tomorrow", addDays(today, 1)); quick("Next Week", addDays(today, 7)) }
                Section_ {
                    VStack(spacing: 4) {
                        HStack {
                            Text(monthName).font(T.headline).foregroundStyle(Color.label); Spacer()
                            Button { shiftMonth(-1) } label: { Image(systemName: "chevron.left").frame(width: 44, height: 44).contentShape(Rectangle()) }.buttonStyle(.plain).foregroundStyle(Color.tint).accessibilityLabel("Previous month")
                            Button { shiftMonth(1) } label: { Image(systemName: "chevron.right").frame(width: 44, height: 44).contentShape(Rectangle()) }.buttonStyle(.plain).foregroundStyle(Color.tint).accessibilityLabel("Next month")
                        }.padding(.leading, 16).padding(.trailing, 4)
                        Grid(horizontalSpacing: 0, verticalSpacing: 2) {
                            GridRow { ForEach(["M", "T", "W", "T", "F", "S", "S"].indices, id: \.self) { Text(["M", "T", "W", "T", "F", "S", "S"][$0]).font(T.foot).foregroundStyle(Color.label2).frame(maxWidth: .infinity) } }
                            ForEach(0..<((lead + n + 6) / 7), id: \.self) { row in
                                GridRow {
                                    ForEach(0..<7, id: \.self) { col in
                                        let day = row * 7 + col - lead + 1
                                        if day >= 1 && day <= n {
                                            let s = String(d.month.prefix(7)) + "-" + String(format: "%02d", day); let on = d.value == s
                                            Button { d.value = s } label: {
                                                Text("\(day)").font(T.body).monospacedDigit().foregroundStyle(on ? Color.white : s == today ? Color.tint : Color.label)
                                                    .frame(width: 40, height: 40).background(on ? Color.tintFill : Color.clear, in: Circle()).frame(maxWidth: .infinity, minHeight: 44).contentShape(Rectangle())
                                            }.buttonStyle(.plain).accessibilityLabel(dayLabel(s) == shortFormat.string(from: parseDay(s)!) ? dayLabel(s) : "\(dayLabel(s)), \(shortFormat.string(from: parseDay(s)!))")
                                            .accessibilityAddTraits(on ? [.isButton, .isSelected] : .isButton)
                                        } else { Color.clear.frame(height: 44) }
                                    }
                                }
                            }
                        }.padding(.horizontal, 0).padding(.bottom, 8)
                    }
                }
                Section_ {
                    Button { d.value = "" } label: {
                        Text("Clear Date").font(T.body).foregroundStyle(d.value.isEmpty ? Color.label3 : Color.red).frame(maxWidth: .infinity).frame(minHeight: 44).contentShape(Rectangle())
                    }.buttonStyle(.plain).disabled(d.value.isEmpty)
                }
            }.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 16).frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// An alert: Cancel leads, the destructive answer trails and is red (MODAL-10/11/12).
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
        .frame(width: 270).background(Color.elevated, in: RoundedRectangle(cornerRadius: 14)).compositingGroup().shadow(color: .black.opacity(0.2), radius: 20, y: 10)
        .accessibilityElement(children: .contain).accessibilityAddTraits(.isModal)
    }
}

// MARK: - Root

struct TodosView: View {
    @StateObject var m: Model
    init(script: String) { let model = Model(); model.apply(script: script); _m = StateObject(wrappedValue: model) }
    var blocked: Bool { m.listForm != nil || m.dueDraft != nil || m.alert != nil }
    var body: some View {
        GeometryReader { geo in
            let w = geo.size.width
            let collapsed = w < railWidth
            // The shared column widths: Lists min(280, max(200, w * 0.286)), the todos column min(340, max(280, w * 0.34)).
            let sw = min(280, max(200, w * 0.286)), cw = min(340, max(280, w * 0.34))
            ZStack {
                Color.grouped
                Group { if m.loadFailed && !collapsed {
                    EmptyState(symbol: "exclamationmark.triangle", title: "Todos Didn’t Load", message: "The host didn’t answer. Check that it is running, then try again.", action: ("Try Again", { m.retry() }))
                } else if collapsed {
                    switch m.column {
                    case .sidebar: SidebarColumn(m: m, collapsed: true)
                    case .content: ContentColumn(m: m, collapsed: true)
                    case .detail: DetailColumn(m: m, collapsed: true)
                    }
                } else if w < 900 {
                    // Intermediate: the sidebar is hidden, a button shows it over the content (HIG: split views at intermediate widths)
                    HStack(spacing: 0) {
                        ContentColumn(m: m, collapsed: false, sidebarButton: true).frame(width: 320)
                        Rectangle().fill(Color.sep).frame(width: 0.5)
                        DetailColumn(m: m, collapsed: false).frame(maxWidth: .infinity)
                    }
                    if m.sidebarOverlay {
                        Color.black.opacity(0.4).ignoresSafeArea().onTapGesture { m.sidebarOverlay = false }
                            .background { Button("", action: { m.sidebarOverlay = false }).keyboardShortcut(.cancelAction).opacity(0).frame(width: 0, height: 0) }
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
                .disabled(blocked).accessibilityHidden(blocked)
                overlays(compact: collapsed, geo: geo.size)
            }
            .onChange(of: collapsed || w >= 900) { _, hidden in if hidden { m.sidebarOverlay = false } }
        }
    }
    @ViewBuilder func overlays(compact: Bool, geo: CGSize) -> some View {
        if m.menu { Color.clear.contentShape(Rectangle()).onTapGesture { m.menu = false }.accessibilityHidden(true) }
        if let f = m.listForm {
            Color.black.opacity(0.4).ignoresSafeArea()
            ListSheet(m: m, form: f).frame(maxWidth: min(540, geo.width - 32))
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: compact ? .top : .center).padding(.top, compact ? 24 : 0)
        }
        if let d = m.dueDraft {
            Color.black.opacity(0.4).ignoresSafeArea()
            DueSheet(m: m, d: d, maxHeight: geo.height - 48).id(d.todo).frame(maxWidth: min(420, geo.width - 32))
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: compact ? .top : .center).padding(.top, compact ? 24 : 0)
        }
        if let a = m.alert {
            Color.black.opacity(0.4).ignoresSafeArea()
            switch a {
            case .deleteList(let id):
                let n = m.todos.filter { $0.list == id }.count
                AlertView(title: "Delete “\(m.list(id)?.name ?? "")”?", message: n == 0 ? "This list has no todos." : "Its \(plural(n, "todo", "todos")) will be deleted with it.", confirm: "Delete", cancel: { m.alert = nil }, perform: { m.deleteList(id) })
            }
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
    func titles(_ m: Model, _ l: Library) -> [String] { m.items(l).map(\.title) }
    // 001 browse: smart lists and own lists
    let m = Model()
    check("001 today: due today or overdue, by day then age", titles(m, .smart(.today)) == ["Renew passport", "Call the dentist", "Milk", "Review Maya’s pull request"])
    check("001 scheduled: every dated open todo, by day", titles(m, .smart(.scheduled)) == ["Renew passport", "Call the dentist", "Milk", "Review Maya’s pull request", "Bin bags", "Send the Q4 report", "Book the train to Leeds"])
    check("001 all: every open todo in the order added", titles(m, .smart(.all)).count == 10 && titles(m, .smart(.all)).first == "Call the dentist" && titles(m, .smart(.all)).last == "Plan Monday stand-up")
    check("001 flagged: open flagged todos", titles(m, .smart(.flagged)) == ["Call the dentist", "Send the Q4 report", "Pack the camera charger"])
    check("001 completed: most recent first", titles(m, .smart(.completed)) == ["Pay the electricity bill", "Water the ferns"])
    check("001 a list shows only its open todos", titles(m, .list(1)) == ["Call the dentist", "Renew passport"] && m.count(.list(1)) == 2)
    check("001 counts are 4 today, 7 scheduled, 10 all, 3 flagged, 2 completed; 2 open in Reminders", [m.count(.smart(.today)), m.count(.smart(.scheduled)), m.count(.smart(.all)), m.count(.smart(.flagged)), m.count(.smart(.completed)), m.count(.list(1))] == [4, 7, 10, 3, 2, 2])
    check("001 the window opens on Today", m.library == .smart(.today))
    check("001 smart lists mix lists so rows name them; a list does not", m.mixed && { let n = Model(); n.choose(.list(1)); return !n.mixed }())
    check("001 an empty list says what to do; Completed says nothing is done; no lists says to add one", { let n = Model(); n.todos = []; let a = n.emptyMessage(.list(1)) == "Type one below." && n.visible.isEmpty && n.canCompose; let b = n.emptyMessage(.smart(.completed)) == "Nothing has been completed yet."; n.lists = []; return a && b && n.emptyMessage(.smart(.all)) == "Add a list to keep todos in." }())
    check("001 Completed has no composer", { let n = Model(); n.choose(.smart(.completed)); return !n.canCompose }())
    check("001 no lists: no composer, nothing can be added", { let n = Model(); n.lists = []; n.todos = []; n.draft = "x"; return !n.canCompose && !n.canAdd && n.add() == nil && n.todos.isEmpty }())
    check("001 the field says where a todo will go", { let n = Model(); n.choose(.list(3)); let a = n.composerTarget == "Work"; n.choose(.smart(.today)); return a && n.composerTarget == "Reminders" }())
    check("001 choosing a list opens its todos on narrow", { let n = Model(); n.choose(.list(2)); return n.column == .content && n.selected == nil }())
    // day labels
    check("001 day labels", dayLabel(today) == "Today" && dayLabel("2026-12-01") == "Tomorrow" && dayLabel("2026-11-29") == "Yesterday" && dayLabel("2026-06-09") == "9 Jun 2026" && dayLabel("") == "")
    check("001 only open past-due todos are overdue", isOverdue(sampleTodos[1]) && !isOverdue(sampleTodos[0]) && !isOverdue(TodoItem(id: 0, title: "x", list: 1, due: "2020-01-01", done: true)))
    // 002 add
    let a = Model(); a.choose(.list(2)); a.draft = "  Eggs "
    check("002 add enabled with text", a.canAdd)
    let aid = a.add()
    check("002 goes into the open list, trimmed, draft cleared", aid != nil && a.todos.last?.title == "Eggs" && a.todos.last?.list == 2 && a.draft == "")
    a.draft = "   "; check("002 blank is not addable, not an error", !a.canAdd && a.add() == nil && checkTitle("   ") == nil)
    a.draft = String(repeating: "x", count: 501); check("002 over 500 refused", !a.canAdd && checkTitle(a.draft) != nil)
    a.draft = String(repeating: "x", count: 500); check("002 exactly 500 accepted", a.canAdd)
    a.draft = ""
    let b = Model(); b.choose(.smart(.today)); b.draft = "Stretch"; b.add()
    check("002 from Today: first list, due today", b.todos.last?.list == 1 && b.todos.last?.due == today && b.visible.contains { $0.title == "Stretch" })
    let b2 = Model(); b2.choose(.smart(.scheduled)); b2.draft = "Plan"; b2.add()
    check("002 from Scheduled: due today", b2.todos.last?.due == today)
    let b3 = Model(); b3.choose(.smart(.flagged)); b3.draft = "Urgent"; b3.add()
    check("002 from Flagged: flagged, first list", b3.todos.last?.flagged == true && b3.todos.last?.list == 1 && b3.todos.last?.due == "")
    let b4 = Model(); b4.choose(.smart(.all)); b4.draft = "Misc"; b4.add()
    check("002 from All: first list, no day", b4.todos.last?.list == 1 && b4.todos.last?.due == "")
    let b5 = Model(); b5.choose(.smart(.completed)); b5.draft = "x"; check("002 cannot add on Completed", !b5.canAdd)
    // 003 complete and restore
    let c = Model(); c.choose(.list(2)); c.open(3); c.toggle(3)
    check("003 completing removes it from open lists", !titles(c, .list(2)).contains("Milk") && c.items(.smart(.completed)).first?.title == "Milk")
    check("003 the open todo that left the list closes", c.selected == nil)
    c.toggle(3); check("003 restoring returns it to its list", titles(c, .list(2)).contains("Milk") && !titles(c, .smart(.completed)).contains("Milk"))
    check("003 restoring keeps its original place", titles(c, .list(2)) == ["Milk", "Oat flakes", "Bin bags"])
    c.toggle(3); c.toggle(4); check("003 completed is most recent first", titles(c, .smart(.completed)).prefix(2) == ["Oat flakes", "Milk"])
    // 004 edit title
    let e = Model()
    check("004 rename saves, trimmed", e.setTitle(1, "  Call Dr Patel ") && e.todos[0].title == "Call Dr Patel")
    check("004 blank keeps the old title", !e.setTitle(1, "   ") && e.todos[0].title == "Call Dr Patel")
    check("004 over 500 refused", !e.setTitle(1, String(repeating: "x", count: 501)) && e.todos[0].title == "Call Dr Patel")
    check("004 exactly 500 accepted", e.setTitle(1, String(repeating: "x", count: 500)))
    // 005 details
    let d = Model()
    check("005 notes saved", d.setNotes(3, "Semi-skimmed") && d.todos[2].notes == "Semi-skimmed")
    check("005 notes over 2,000 refused", !d.setNotes(3, String(repeating: "n", count: 2001)) && d.todos[2].notes == "Semi-skimmed" && checkNotes(String(repeating: "n", count: 2001)) != nil)
    check("005 notes exactly 2,000 accepted", d.setNotes(3, String(repeating: "n", count: 2000)))
    d.setDue(4, "2026-12-24"); check("005 due set", d.todos[3].due == "2026-12-24" && titles(d, .smart(.scheduled)).contains("Oat flakes"))
    d.setDue(4, "2026-02-31"); check("005 an impossible day is refused", d.todos[3].due == "2026-12-24")
    d.setDue(4, "12/24"); check("005 a badly written day is refused", d.todos[3].due == "2026-12-24")
    d.setDue(4, ""); check("005 clearing the date removes it from Scheduled", d.todos[3].due == "" && !titles(d, .smart(.scheduled)).contains("Oat flakes"))
    check("005 leap day valid, only in leap years", validDay("2028-02-29") && !validDay("2027-02-29") && !validDay("2026-13-01") && !validDay("2026-00-10"))
    d.setFlag(4, true); check("005 flagging adds it to Flagged", titles(d, .smart(.flagged)).contains("Oat flakes"))
    d.choose(.smart(.flagged)); d.open(4); d.setFlag(4, false); check("005 unflagging in Flagged closes the detail", d.selected == nil && !titles(d, .smart(.flagged)).contains("Oat flakes"))
    let dd = Model(); dd.choose(.smart(.today)); dd.open(1); dd.setDue(1, "2026-12-09")
    check("005 moving the day out of Today closes the detail", dd.selected == nil)
    check("005 a due-day draft keeps nothing on Cancel and the day on Save", { let n = Model(); n.open(3); n.dueDraft = DueDraft(todo: 3, value: "2026-12-25", month: "2026-12-01"); n.cancelDue(); let a = n.todos[2].due == today && n.dueDraft == nil; n.dueDraft = DueDraft(todo: 3, value: "2026-12-25", month: "2026-12-01"); n.saveDue(); return a && n.todos[2].due == "2026-12-25" && n.dueDraft == nil }())
    check("005 addDays crosses month and year", addDays("2026-12-31", 1) == "2027-01-01" && addDays("2026-03-01", -1) == "2026-02-28")
    // 006 delete a todo
    let x = Model(); x.choose(.list(2)); x.open(4); x.delete(4)
    check("006 delete is at once, no question, and closes the detail", !x.todos.contains { $0.id == 4 } && x.selected == nil && x.alert == nil && x.column == .content)
    check("006 an Undo offer holds the todo", x.undo?.title == "Oat flakes")
    x.undoDelete(); check("006 Undo restores it where it was", titles(x, .list(2)) == ["Milk", "Oat flakes", "Bin bags"] && x.undo == nil)
    let x2 = Model(); x2.delete(3); x2.deleteList(2); x2.undoDelete()
    check("006 Undo is dropped when its list is gone", !x2.todos.contains { $0.id == 3 } && x2.undo == nil)
    let x3 = Model(); x3.delete(3); x3.deleteList(4)
    check("006 deleting another list leaves the Undo offer", x3.undo?.title == "Milk")
    // 007 add a list
    let l = Model()
    check("007 the next colour is chosen in turn", l.nextColor == .green && Model().lists.count == 4)
    check("007 colours cycle after seven", { let n = Model(); n.lists = (1...7).map { TodoList(id: $0, name: "L\($0)", color: .blue) }; return n.nextColor == .blue }())
    l.listForm = ListForm(name: "", color: .green); check("007 Add unavailable while blank", !l.listFormCanSave(l.listForm!))
    l.listForm = ListForm(name: "Garden", color: .green); l.commitList()
    check("007 a new list is added, selected and shown", l.lists.last?.name == "Garden" && l.lists.last?.color == .green && l.library == .list(l.lists.last!.id) && l.column == .content)
    check("007 a duplicate name is refused in any case, naming the existing list", checkListName("groceries", others: ["Groceries"]) == "There is a list named “Groceries” already. Choose another name." && checkListName("Groceries ", others: ["Groceries"]) != nil)
    check("007 name over 60 refused, 60 accepted", checkListName(String(repeating: "a", count: 61), others: []) != nil && checkListName(String(repeating: "a", count: 60), others: []) == nil)
    check("007 the error is one sentence-level message, blank is none", checkListName("  ", others: []) == nil)
    // 008 delete a list
    let g = Model(); g.choose(.list(2)); g.open(3)
    check("008 Delete List is offered only inside a list, with more than one", g.canDeleteList && { let n = Model(); n.choose(.smart(.all)); return !n.canDeleteList }() && { let n = Model(); n.lists = [sampleLists[0]]; n.choose(.list(1)); return !n.canDeleteList }())
    let before = g.todos.count; g.deleteList(2)
    check("008 its todos go with it, others stay", g.todos.count == before - 3 && !g.todos.contains { $0.list == 2 } && g.lists.count == 3)
    check("008 the window goes to All, shows the todos, and the open todo closes", g.library == .smart(.all) && g.selected == nil && g.column == .content)
    let g2 = Model(); g2.lists = [sampleLists[0]]; g2.todos = [sampleTodos[0]]; g2.deleteList(1)
    check("008 the last list cannot be deleted", g2.lists.count == 1 && g2.todos.count == 1)
    check("008 a list deleted elsewhere returns to All", { let n = Model(); n.choose(.list(2)); n.lists.removeAll { $0.id == 2 }; n.normalize(); return n.library == .smart(.all) }())
    // 009 failure
    let f = Model(); f.fail("The host didn’t answer."); check("009 a failure shows a banner", f.banner != nil)
    f.retry(); check("009 Retry clears it", f.banner == nil && !f.loadFailed)
    f.loadFailed = true; f.retry(); check("009 Try Again leaves the load failure", !f.loadFailed)
    f.fail("x"); f.choose(.smart(.all)); check("009 moving on clears the banner", f.banner == nil)
    let f2 = Model(); f2.choose(.list(1)); f2.draft = "Keep me"; f2.hostDown = true; let n0 = f2.todos.count
    check("009 a refused add keeps the text and adds nothing, with a banner", f2.add() == nil && f2.draft == "Keep me" && f2.todos.count == n0 && f2.banner != nil)
    f2.toggle(1); f2.delete(2); f2.setFlag(1, false); f2.setDue(1, ""); f2.setTitle(1, "Changed")
    check("009 every refused change leaves the data alone", f2.todos == sampleTodos.map { $0 } + [] && f2.undo == nil)
    f2.retry(); check("009 after Retry the same add succeeds", f2.add() != nil && f2.draft == "" && f2.todos.count == n0 + 1)
    let f3 = Model(); f3.hostDown = true; f3.listForm = ListForm(name: "New", color: .blue); f3.commitList()
    check("009 a refused New List keeps the sheet open", f3.listForm != nil && f3.lists.count == 4)
    // 010 live updates: the board follows what an agent did
    let u = Model(); u.choose(.list(2)); u.open(3); _ = u.agentComplete(3)
    check("010 an agent completing the open todo closes it and updates the counts", u.selected == nil && u.count(.list(2)) == 2)
    // 011-013 agent
    let ag = Model()
    check("011 list_todos defaults to open todos in the order added", ag.agentList().todos.map(\.title) == titles(ag, .smart(.all)))
    check("011 each todo carries list name, notes, due, flag", ag.agentList().todos[0].list == "Reminders" && ag.agentList().todos[0].flagged && ag.agentList().todos[0].due == today)
    check("011 filter by list name, any case, trimmed", ag.agentList(list: "  gROCeries ").todos.map(\.title) == ["Milk", "Oat flakes", "Bin bags"])
    check("011 an unknown list is a plain sentence", ag.agentList(list: "Nope").error == "There is no list called Nope.")
    check("011 completed:true returns completed, most recent first", ag.agentList(completed: true).todos.map(\.title) == ["Pay the electricity bill", "Water the ferns"] && ag.agentList(completed: true).todos.allSatisfy(\.done))
    check("011 completed is capped at 500", { let n = Model(); n.todos = (1...600).map { TodoItem(id: $0, title: "t\($0)", list: 1, done: true, doneSeq: $0) }; return n.agentList(completed: true).todos.count == 500 && n.agentList(completed: true).todos[0].id == 600 }())
    check("011 listing changes nothing", { let n = Model(); let t = n.todos; _ = n.agentList(); _ = n.agentList(completed: true); return n.todos == t }())
    let ad = Model()
    let r1 = ad.agentAdd(title: "Ring Sam")
    check("012 add goes to the first list by default", r1.error == nil && r1.list == "Reminders" && ad.todo(r1.id!)?.list == 1)
    let r2 = ad.agentAdd(title: "Buy rice", list: "groceries", notes: "Basmati", due: "2026-12-05", flagged: true)
    check("012 add with list, notes, day and flag", r2.list == "Groceries" && ad.todo(r2.id!)?.notes == "Basmati" && ad.todo(r2.id!)?.due == "2026-12-05" && ad.todo(r2.id!)?.flagged == true)
    check("012 blank title refused in words", ad.agentAdd(title: "  ").error == "A todo needs a title.")
    check("012 unknown list refused", ad.agentAdd(title: "x", list: "Nope").error == "There is no list called Nope.")
    check("012 a badly written day refused", ad.agentAdd(title: "x", due: "5 Dec").error == "A day is written like 2026-06-09.")
    check("012 an impossible day refused", ad.agentAdd(title: "x", due: "2026-02-31").error == "A day is written like 2026-06-09.")
    check("012 over-long title and notes refused in words", ad.agentAdd(title: String(repeating: "x", count: 501)).error == "A title can have at most 500 characters." && ad.agentAdd(title: "x", notes: String(repeating: "n", count: 2001)).error == "Notes can have at most 2,000 characters.")
    check("012 a refused add changes nothing", { let n = Model(); let c0 = n.todos.count; _ = n.agentAdd(title: ""); _ = n.agentAdd(title: "x", list: "Nope"); return n.todos.count == c0 }())
    check("012 no lists: told to add one", { let n = Model(); n.lists = []; return n.agentAdd(title: "x").error == "There are no lists yet." }())
    let ac = Model()
    check("013 complete returns id and title", ac.agentComplete(3).title == "Milk" && ac.todo(3)?.done == true)
    check("013 completing twice is harmless", ac.agentComplete(3).error == nil && ac.todos.filter(\.done).count == 3)
    check("013 unknown id is a plain sentence", ac.agentComplete(9999).error == "There is no such todo.")
    // sorting stability across ties
    check("001 Today and Scheduled break ties by the order added", { let n = Model(); n.todos = [TodoItem(id: 2, title: "b", list: 1, due: today), TodoItem(id: 1, title: "a", list: 1, due: today)]; return n.items(.smart(.today)).map(\.title) == ["a", "b"] }())
    // contrast (text 4.5:1 on its real surface; graphics 3:1)
    for (n, ap) in [("light", NSAppearance.Name.aqua), ("dark", NSAppearance.Name.darkAqua)] {
        for i in 0..<Tok.palette.count {
            let r = contrast(Tok.glyph(on: Tok.palette[i], ap), Tok.palette[i], ap)
            check("NFR \(n) tile \(i) glyph >= 3 (graphic)", r >= 3)
        }
        let pairs: [(String, NSColor, NSColor)] = [
            ("label/grouped", Tok.label, Tok.bgGroupedElevated), ("label/row", Tok.label, Tok.bgGroupedElevated2),
            ("label2/grouped", Tok.label2, Tok.bgGroupedElevated), ("label2/row", Tok.label2, Tok.bgGroupedElevated2), ("label2/elevated (composer)", Tok.label2, Tok.bgElevated),
            ("tint/row", Tok.tint, Tok.bgGroupedElevated2), ("tint/grouped", Tok.tint, Tok.bgGroupedElevated), ("tint/elevated", Tok.tint, Tok.bgElevated),
            ("red/row (overdue)", Tok.red, Tok.bgGroupedElevated2), ("red/grouped", Tok.red, Tok.bgGroupedElevated), ("red/elevated", Tok.red, Tok.bgElevated),
            ("white/tint-fill (selected row, Add)", .white, Tok.tintFill),
            ("label2/composer placeholder", Tok.label2, Tok.bgElevated),
        ]
        for (name, fg, bg) in pairs {
            let r = contrast(fg, bg, ap); print(String(format: "INFO %@ %@ %.2f", n, name, r))
            check("NFR \(n) \(name) >= 4.5", r >= 4.5)
        }
        let ring = contrast(Tok.label2, Tok.bgGroupedElevated2, ap); print(String(format: "INFO %@ checkbox ring (label2)/row %.2f", n, ring))
        check("NFR \(n) checkbox ring >= 3 (graphic)", ring >= 3)
        let done = contrast(.white, Tok.tintFill, ap); check("NFR \(n) checked circle check >= 3", done >= 3)
        // With no ring, a selected row's icon tile (blue Today, any list colour) sits on the tint fill. Measured and reported, not asserted.
        let tl = (0..<Tok.palette.count).map { contrast(Tok.palette[$0], Tok.tintFill, ap) }
        print(String(format: "MEASURED %@ known limit: icon tile vs selected-row fill %.2f (blue, lowest) to %.2f (highest); the row highlight and its text carry the selection", n, tl.min()!, tl.max()!))
        let off = contrast(Tok.label3, Tok.bgGroupedElevated2, ap); print(String(format: "INFO %@ disabled label3/row %.2f (disabled controls are exempt)", n, off))
        // The switch is drawn as Apple draws it (system green on, plain grey off, no outline). Its ratios are measured and
        // reported as known limits of the platform control; they are neither asserted nor counted as failures (never tuned to pass).
        let swOn = contrast(Tok.systemGreen, Tok.bgGroupedElevated2, ap)
        let swOffFill = flat(Tok.fill, over: Tok.bgGroupedElevated2, ap), swOff = contrast(swOffFill, Tok.bgGroupedElevated2, ap)
        print(String(format: "MEASURED %@ %@: switch on-track (system green) vs row %.2f (3 is asked for a part that shows state, COLOR-16)", n, swOn < 3 ? "known limit" : "standard control", swOn))
        print(String(format: "MEASURED %@ %@: switch off-track vs row %.2f (the thumb's side also carries Off)", n, swOff < 3 ? "known limit" : "standard control", swOff))
    }
    print(ok ? "ALL PASS" : "SOME FAILED")
    return ok
}
extension Model { func todo(_ id: Int) -> TodoItem? { todos.first { $0.id == id } } }

// MARK: - Entry

func argument(_ name: String) -> String? {
    let a = CommandLine.arguments
    guard let i = a.firstIndex(of: name), i + 1 < a.count else { return nil }
    return a[i + 1]
}
@MainActor func renderGrab(to path: String) -> Bool {
    let parts = (argument("--size") ?? "980x640").split(separator: "x").compactMap { Double($0) }
    guard parts.count == 2 else { return false }
    let view = TodosView(script: argument("--keys") ?? "smart:today,select:Call the dentist")
        .frame(width: parts[0], height: parts[1])
        .environment(\.colorScheme, argument("--appearance") == "dark" ? .dark : .light)
    let renderer = ImageRenderer(content: view)
    renderer.scale = 2
    guard let tiff = renderer.nsImage?.tiffRepresentation, let rep = NSBitmapImageRep(data: tiff),
          let png = rep.representation(using: .png, properties: [:]) else { return false }
    return (try? png.write(to: URL(fileURLWithPath: path))) != nil
}

@main
struct TodosApp: App {
    init() {
        if CommandLine.arguments.contains("--selftest") { exit(MainActor.assumeIsolated { selfTest() } ? 0 : 1) }
        if let out = argument("--render") { exit(MainActor.assumeIsolated { renderGrab(to: out) } ? 0 : 1) }
        NSApplication.shared.setActivationPolicy(.regular)
        DispatchQueue.main.async { NSApplication.shared.activate(ignoringOtherApps: true) }
    }
    var body: some Scene {
        WindowGroup("Todos") {
            TodosView(script: argument("--keys") ?? "smart:today,select:Call the dentist").frame(minWidth: 360, minHeight: 420)
        }
        .defaultSize(width: 980, height: 640)
    }
}
