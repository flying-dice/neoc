// Notes: a single-file SwiftUI prototype of the Notes window (designs/002-notes-window.md).
//
// Build and run (macOS 14 or later):
//   swiftc -parse-as-library -swift-version 5 -O Notes.swift -o /tmp/Notes && /tmp/Notes
// Check the story criteria without a window:
//   /tmp/Notes --selftest
// Render a screen grab at an exact size, with no window (used by the swift-prototypes capture script):
//   /tmp/Notes --render out.png --size 980x640 --appearance dark --keys 'many,select:1'
//
// `--keys` is a comma-separated script of states, applied in order. Tokens:
//   many (the sample notes) | empty | loadfail | view:<all|deleted|folder name> | select:<note id>
//   | col:sidebar|content|detail (narrow windows) | search:<text> | sidebar (intermediate widths)
//   | newnote | failed (a save that failed) | menu:move|more | alert:deletefolder|forever
//   | newfolder | newfolder-error | newfolder-long (a name over the limit, one unbroken word)
//   | longcontent (a 60-character folder name and a note whose first line, link and token are longer than any screen; opens it)
//
// Built from the vault's stories, decisions and index, and the vos ui-styleguide (tokens, type ramp, rule ids in
// comments). Colours are the tokens in packages/ui/src/styles/tokens.css, written out here because SwiftUI cannot read
// CSS. Sizes are the type ramp in points. The vos font (Inter) is replaced by the system font. In --render, text
// fields, text editors and scroll views are static stand-ins (ImageRenderer cannot draw AppKit controls); the live
// window uses real TextField, TextEditor and ScrollView. The clock is fixed at Tuesday 9 June 2026, 10:30 so renders
// and the self-test are repeatable.

import SwiftUI
import AppKit

// MARK: - Engine (no UI, so --selftest can drive it)

struct Note: Equatable, Identifiable { var id: Int; var folder: Int; var body: String; var pinned = false; var edited: Date; var deleted: Date? = nil }
struct Folder: Equatable, Identifiable { var id: Int; var name: String }
enum Limits { static let body = 20_000, folder = 60, title = 120, search = 100, keepDays = 30 }

nonisolated(unsafe) var cal: Calendar = { var c = Calendar(identifier: .gregorian); c.timeZone = TimeZone(identifier: "UTC")!; c.locale = Locale(identifier: "en_GB"); return c }()
func at(_ y: Int, _ m: Int, _ d: Int, _ h: Int = 9, _ mi: Int = 0) -> Date { cal.date(from: DateComponents(year: y, month: m, day: d, hour: h, minute: mi))! }
let clock = at(2026, 6, 9, 10, 30)
func fmt(_ f: String, _ d: Date) -> String { let x = DateFormatter(); x.calendar = cal; x.locale = cal.locale; x.timeZone = cal.timeZone; x.dateFormat = f; return x.string(from: d) }
func dayGap(_ d: Date, now: Date = clock) -> Int { cal.dateComponents([.day], from: cal.startOfDay(for: d), to: cal.startOfDay(for: now)).day ?? 0 }

/// Non-blank lines of a body, trimmed (any kind of line break).
func lines(_ body: String) -> [String] { body.components(separatedBy: .newlines).map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty } }
/// Every search word must appear somewhere in the text, in any order, ignoring case.
func matchesWords(_ body: String, _ query: String) -> Bool {
    let words = query.lowercased().split(whereSeparator: \.isWhitespace); let b = body.lowercased()
    return !words.isEmpty && words.allSatisfy { b.contains($0) }
}
func limitNote(_ n: Int) -> String? {
    n >= Limits.body ? "The limit is 20,000 characters. Text beyond it is not kept." : n >= 19_000 ? "\(n.formatted()) of 20,000 characters" : nil
}
func noteTitle(of body: String) -> String { let t = lines(body).first ?? ""; return t.isEmpty ? "New Note" : String(t.prefix(Limits.title)) }
func notePreview(of body: String) -> String { let l = lines(body); return l.count > 1 ? l[1] : "No additional text" }
func isBlank(_ body: String) -> Bool { body.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }
func errorText<T>(_ r: Result<T, AgentError>) -> String? { if case .failure(let e) = r { return e.message }; return nil }
func byName(_ a: String, _ b: String) -> Bool { a.localizedStandardCompare(b) == .orderedAscending }

/// The list's row time: the time today, "Yesterday", the weekday this week, else dd/mm/yyyy.
func rowTime(_ d: Date, now: Date = clock) -> String {
    let g = dayGap(d, now: now)
    if g == 0 { return fmt("HH:mm", d) }
    if g == 1 { return "Yesterday" }
    if g > 1 && g < 7 { return fmt("EEEE", d) }
    return fmt("dd/MM/yyyy", d)
}
func editedLine(_ d: Date) -> String { "Edited " + fmt("d MMMM yyyy", d) + " at " + fmt("HH:mm", d) }
/// Group heading: Pinned, Today, Yesterday, Previous 7 Days, Previous 30 Days, then the month (this year) or the year.
func heading(_ n: Note, now: Date = clock) -> String {
    if n.pinned { return "Pinned" }
    let g = dayGap(n.edited, now: now)
    if g == 0 { return "Today" }; if g == 1 { return "Yesterday" }; if g <= 7 { return "Previous 7 Days" }; if g <= 30 { return "Previous 30 Days" }
    return cal.component(.year, from: n.edited) == cal.component(.year, from: now) ? fmt("MMMM", n.edited) : fmt("yyyy", n.edited)
}
func grouped(_ notes: [Note], now: Date = clock) -> [(heading: String, notes: [Note])] {
    let sorted = notes.sorted { $0.edited > $1.edited }
    var out: [(heading: String, notes: [Note])] = []
    for n in sorted.filter({ $0.pinned }) + sorted.filter({ !$0.pinned }) {
        let h = heading(n, now: now)
        if let i = out.firstIndex(where: { $0.heading == h }) { out[i].notes.append(n) } else { out.append((h, [n])) }
    }
    return out
}

/// One sentence, the first problem; nil when fine. Blank is not an error (it only gates the button).
func checkFolder(_ raw: String, others: [String]) -> String? {
    let n = raw.trimmingCharacters(in: .whitespaces)
    if n.isEmpty { return nil }
    if n.count > Limits.folder { return "Use \(Limits.folder) characters or fewer." }
    if ["all notes", "recently deleted"].contains(n.lowercased()) { return "“\(n)” is already a place in Notes. Choose another name." }
    if others.contains(where: { $0.lowercased() == n.lowercased() }) { return "There is already a folder called “\(n)”." }
    return nil
}

enum Where: Equatable { case all, folder(Int), deleted }
enum Col { case sidebar, content, detail }
enum Alert: Equatable { case deleteFolder(Int), deleteForever(Int) }
enum Menu: Equatable { case move }
struct AgentError: Error, Equatable { var message: String }
struct AgentNote: Equatable { var id: Int; var title: String; var preview: String; var folder: String; var pinned: Bool; var edited: Date }

let sampleFolders = [Folder(id: 1, name: "Notes"), Folder(id: 2, name: "Work"), Folder(id: 3, name: "Recipes")]
let sampleNotes: [Note] = [
    Note(id: 1, folder: 1, body: "Groceries\nOat milk, eggs, spinach, lemons\n\n- Sourdough from the market\n- Coffee beans (the dark roast)\n- Candles for Sunday", pinned: true, edited: at(2026, 6, 9, 9, 41)),
    Note(id: 2, folder: 1, body: "Trip to Lisbon\nFlights Thursday 18:40, hotel near Alfama\n\nPack: adapter, walking shoes, the good camera.\nBook the tram 28 early, it gets crowded after ten.", edited: at(2026, 6, 8, 20, 5)),
    Note(id: 3, folder: 2, body: "Standup notes\nBlocked on the API review until Wednesday\n\n- Ship the export fix\n- Ask Priya about the rollout window", pinned: true, edited: at(2026, 6, 9, 8, 15)),
    Note(id: 4, folder: 3, body: "Sourdough starter\nFeed twice a day at 1:1:1 until it doubles in four hours.\n\nDiscard half before each feed.", edited: at(2026, 6, 6, 18, 30)),
    Note(id: 5, folder: 2, body: "Quarterly goals\nFewer meetings, longer focus blocks\n\n1. Finish the migration\n2. Write the onboarding guide\n3. Mentor two people", edited: at(2026, 5, 28, 14, 0)),
    Note(id: 6, folder: 1, body: "Book list\nThe Overstory, Piranesi, The Dispossessed", edited: at(2026, 4, 2, 21, 10)),
    Note(id: 7, folder: 1, body: "Gift ideas for Sam\nA field notebook, good pencils, the print from the market", edited: at(2025, 12, 3, 19, 0)),
    Note(id: 8, folder: 3, body: "Pancakes\nOne cup flour, one egg, one cup milk, a pinch of salt.", edited: at(2026, 6, 9, 7, 50)),
    Note(id: 9, folder: 1, body: "Old shopping list\nBatteries, string, tape", edited: at(2026, 6, 3, 12, 0), deleted: at(2026, 6, 4, 9, 0)),
    Note(id: 10, folder: 2, body: "Draft email to the landlord\nHi, the boiler has been making a noise since Monday.", edited: at(2026, 5, 18, 16, 20), deleted: at(2026, 5, 20, 9, 0)),
]

/// The long-content fixture (decision 010 and the index's "No sideways overflow"): a folder name at the 60-character
/// limit, and a note whose first line (137 characters), second line (a 140-character link) and body hold strings no
/// screen can show on one line. None of it has a space to break at.
let longFolderName = "Quarterly-planning-roadmap-reviews-and-retrospectives-2026-1"
let longFirstLine = "ThisIsOneVeryLongFirstLineWithNoSpacesInItAtAllSoItRunsFarPastTheEdgeOfAnyPhoneScreenAndHasToBeCutShortInTheListRowButShownWholeInTheNote"
let longLink = "https://example.com/projects/quarterly-planning/roadmap/reviews?owner=sam&from=2026-04-01&to=2026-06-30&view=timeline&include=retrospectives"
let longToken = "a3f9c2e1b7d84056a3f9c2e1b7d84056a3f9c2e1b7d84056a3f9c2e1b7d84056a3f9c2e1b7d84056"
let longNewFolderName = String(repeating: "x", count: 70)
let longNotes: [Note] = [
    Note(id: 11, folder: 4, body: longFirstLine + "\n" + longLink + "\n\nThe plan is in the link above. Keep this token somewhere safe:\n" + longToken + "\n\nNothing else changes until the review.", edited: at(2026, 6, 9, 10, 5)),
    Note(id: 12, folder: 4, body: "Short note\nIn the folder with the long name", edited: at(2026, 6, 9, 9, 55)),
]

@MainActor final class Model: ObservableObject {
    @Published var folders: [Folder] = sampleFolders
    @Published var notes: [Note] = sampleNotes
    @Published var location: Where = .all
    @Published var query = ""
    @Published var selected: Int?
    @Published var draft: String?               // typed, not yet saved
    @Published var column: Col = .sidebar
    @Published var sheet: String?               // the New Folder name, when the sheet is open
    @Published var alert: Alert?
    @Published var menu: Menu?
    @Published var sidebarOverlay = false
    @Published var loadFailed = false
    @Published var banner: String?
    var failNextSave = false
    var undoNote: Note?
    @Published var toast: String?
    var nextId = 100
    var now: Date = clock

    var first: Folder? { folders.first }
    func folderName(_ id: Int) -> String { folders.first { $0.id == id }?.name ?? first?.name ?? "" }
    var live: [Note] { notes.filter { $0.deleted == nil } }
    var trashed: [Note] { notes.filter { $0.deleted != nil } }
    func count(_ w: Where) -> Int {
        switch w { case .all: live.count; case .folder(let f): live.filter { $0.folder == f }.count; case .deleted: trashed.count }
    }
    var searching: Bool { !query.trimmingCharacters(in: .whitespaces).isEmpty && location != .deleted }
    func matches(_ n: Note) -> Bool { matchesWords(n.body, query) }
    /// The notes the list shows: a search covers every folder; otherwise the chosen place.
    var visible: [Note] {
        if searching { return live.filter(matches) }
        switch location { case .all: return live; case .folder(let f): return live.filter { $0.folder == f }; case .deleted: return trashed }
    }
    var title: String {
        switch location { case .all: return "All Notes"; case .folder(let f): return folderName(f); case .deleted: return "Recently Deleted" }
    }
    var note: Note? { notes.first { $0.id == selected } }
    var shown: String { draft ?? note?.body ?? "" }
    var canDeleteShownFolder: Bool { if case .folder(let f) = location { return f != first?.id } else { return false } }

    // Leaving a note: a blank one is deleted for good, never kept in Recently Deleted.
    /// A save that fails keeps the note open with its text: leaving is refused until it saves or the person copes with it.
    @discardableResult func leave() -> Bool {
        guard let n = note else { selected = nil; draft = nil; return true }
        if n.deleted == nil, isBlank(shown) { notes.removeAll { $0.id == n.id } }
        else if draft != nil, !save() { return false }
        selected = nil; draft = nil; banner = nil; return true
    }
    func choose(_ id: Int) { if selected != id { guard leave() else { return } }; selected = id; column = .detail; sidebarOverlay = false }
    func show(_ w: Where) { guard leave() else { return }; location = w; query = ""; column = .content; sidebarOverlay = false; normalize() }
    func back(to c: Col) { if leave() { column = c } }
    func normalize() { if case .folder(let f) = location, !folders.contains(where: { $0.id == f }) { location = .all } }

    func newNote() {
        guard location != .deleted, leave() else { return }
        query = ""
        var f = first?.id ?? 1; if case .folder(let id) = location { f = id }
        nextId += 1; notes.append(Note(id: nextId, folder: f, body: "", edited: now)); selected = nextId; draft = nil; column = .detail
    }
    func type(_ text: String) { guard note?.deleted == nil else { return }; draft = String(text.prefix(Limits.body)) }
    /// The save: writes the draft, and moves the edited time only when the text changed. A failed save keeps the draft.
    @discardableResult func save() -> Bool {
        guard let d = draft, let i = notes.firstIndex(where: { $0.id == selected }) else { return true }
        if failNextSave { failNextSave = false; banner = "Your note couldn’t be saved. The text is still here."; return false }
        if d != notes[i].body { notes[i].body = d; notes[i].edited = now }
        draft = nil; banner = nil; return true
    }
    func togglePin() { guard let i = notes.firstIndex(where: { $0.id == selected }), notes[i].deleted == nil else { return }; notes[i].pinned.toggle() }
    func move(to f: Int) { guard let i = notes.firstIndex(where: { $0.id == selected }), notes[i].deleted == nil else { return }; notes[i].folder = f; menu = nil; toast = "Moved to \(folderName(f))" }
    func trash() {
        guard let n = note else { return }
        if isBlank(shown) { notes.removeAll { $0.id == n.id } }
        else {
            guard save() else { return }
            if let i = notes.firstIndex(where: { $0.id == n.id }) { undoNote = notes[i]; notes[i].deleted = now; notes[i].pinned = false; toast = "Note deleted" }
        }
        selected = nil; draft = nil; column = .content
    }
    func recover() {
        guard let i = notes.firstIndex(where: { $0.id == selected }), notes[i].deleted != nil else { return }
        notes[i].deleted = nil; if !folders.contains(where: { $0.id == notes[i].folder }), let f = first { notes[i].folder = f.id }
        toast = "Recovered to \(folderName(notes[i].folder))"; selected = nil; column = .content
    }
    /// Undo the last delete: the note returns as it was, pinned or not.
    func undo() { if let u = undoNote, let i = notes.firstIndex(where: { $0.id == u.id }) { notes[i] = u; undoNote = nil; toast = nil; location = .all; query = ""; selected = u.id; column = .detail } }
    /// A reload after an agent changed notes: what the person typed and has not saved is kept.
    func reload(_ fresh: [Note]) { notes = fresh }
    func purge(_ id: Int) { if let n = notes.first(where: { $0.id == id }), n.deleted != nil { notes.removeAll { $0.id == id } }; selected = nil; alert = nil; column = .content }
    func sweep() { notes.removeAll { n in n.deleted.map { dayGap($0, now: now) > Limits.keepDays } ?? false } }

    func addFolder(_ raw: String) -> Bool {
        let n = raw.trimmingCharacters(in: .whitespaces)
        guard !n.isEmpty, checkFolder(n, others: folders.map(\.name)) == nil else { return false }
        nextId += 1; folders.append(Folder(id: nextId, name: n)); sheet = nil; show(.folder(nextId)); return true
    }
    func deleteFolder(_ id: Int) {
        guard id != first?.id, folders.contains(where: { $0.id == id }), leave() else { return }
        for i in notes.indices where notes[i].folder == id && notes[i].deleted == nil { notes[i].deleted = now; notes[i].pinned = false }
        notes.removeAll { $0.folder == id && $0.deleted != nil && isBlank($0.body) }
        folders.removeAll { $0.id == id }; alert = nil; normalize(); column = .content
    }

    // The agent's four operations (designs/001-agent-notes.md)
    func folderId(_ name: String) -> Int? { folders.first { $0.name.lowercased() == name.trimmingCharacters(in: .whitespaces).lowercased() }?.id }
    func agentList(folder: String? = nil, search: String? = nil) -> Result<[AgentNote], AgentError> {
        var out = live
        if let f = folder { guard let id = folderId(f) else { return .failure(AgentError(message: "There is no folder called “\(f)”.")) }; out = out.filter { $0.folder == id } }
        if let s = search?.trimmingCharacters(in: .whitespaces), !s.isEmpty {
            if s.count > Limits.search { return .failure(AgentError(message: "Search for \(Limits.search) characters or fewer.")) }
            out = out.filter { matchesWords($0.body, s) }
        }
        return .success(out.sorted { $0.edited > $1.edited }.map { AgentNote(id: $0.id, title: noteTitle(of: $0.body), preview: notePreview(of: $0.body), folder: folderName($0.folder), pinned: $0.pinned, edited: $0.edited) })
    }
    func agentRead(_ id: Int) -> Result<Note, AgentError> {
        if let n = live.first(where: { $0.id == id }) { return .success(n) }
        return .failure(AgentError(message: "There is no such note."))
    }
    func agentCreate(body: String, folder: String? = nil) -> Result<(id: Int, folder: String), AgentError> {
        var f = first?.id ?? 1
        if let name = folder { guard let id = folderId(name) else { return .failure(AgentError(message: "There is no folder called “\(name)”.")) }; f = id }
        if isBlank(body) { return .failure(AgentError(message: "A note needs some text.")) }
        if body.count > Limits.body { return .failure(AgentError(message: "A note holds 20,000 characters at most.")) }
        nextId += 1; notes.append(Note(id: nextId, folder: f, body: body, edited: now)); return .success((nextId, folderName(f)))
    }
    func agentAppend(_ id: Int, text: String) -> Result<(id: Int, title: String), AgentError> {
        guard let i = notes.firstIndex(where: { $0.id == id }) else { return .failure(AgentError(message: "There is no such note.")) }
        if notes[i].deleted != nil { return .failure(AgentError(message: "A deleted note cannot be changed: recover it first.")) }
        if isBlank(text) { return .failure(AgentError(message: "There is nothing to add.")) }
        let b = notes[i].body, joined = b + (b.hasSuffix("\n") || b.isEmpty ? "" : "\n") + text
        if joined.count > Limits.body { return .failure(AgentError(message: "A note holds 20,000 characters at most.")) }
        notes[i].body = joined; notes[i].edited = now
        return .success((id, noteTitle(of: joined)))
    }

    /// The long-content fixture: the folder with the 60-character name and its two notes.
    func addLongContent() {
        guard !folders.contains(where: { $0.id == 4 }) else { return }
        folders.append(Folder(id: 4, name: longFolderName)); notes.append(contentsOf: longNotes)
    }

    func apply(script: String) {
        for t in script.split(separator: ",").map(String.init) {
            let k = t.split(separator: ":", maxSplits: 1).first.map(String.init) ?? t
            let v = t.contains(":") ? String(t[t.index(after: t.firstIndex(of: ":")!)...]) : ""
            switch k {
            case "empty": notes = []; selected = nil
            case "loadfail": loadFailed = true
            case "view": location = v == "all" ? .all : v == "deleted" ? .deleted : (folders.first { $0.name == v }.map { .folder($0.id) } ?? .all); column = .content
            case "select": selected = Int(v); column = .detail
            case "col": column = v == "sidebar" ? .sidebar : v == "content" ? .content : .detail
            case "search": query = v; column = .content
            case "sidebar": sidebarOverlay = true
            case "newnote": newNote()
            case "failed": if selected != nil { draft = shown + "\nAnd one more line I was typing"; failNextSave = true; _ = save() }
            case "menu": menu = .move
            case "toast": if v == "deleted" { choose(2); trash() }
            case "alert":
                if v == "deletefolder", case .folder(let f) = location { alert = .deleteFolder(f) }
                if v == "forever", let s = selected { alert = .deleteForever(s) }
            case "newfolder": sheet = ""
            case "newfolder-error": sheet = "recipes"
            case "newfolder-long": sheet = longNewFolderName
            case "longcontent": addLongContent(); selected = 11; column = .detail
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
    static let elevated = Color(nsColor: Tok.bgElevated), grouped = Color(nsColor: Tok.bgGroupedElevated), groupedRow = Color(nsColor: Tok.bgGroupedElevated2)
}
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
/// The shared component sizes (apps/*/requirements shared spec): sidebar and content columns, the alert.
enum Size {
    static let alert: CGFloat = 270
    static func columns(_ w: CGFloat) -> (sidebar: CGFloat, content: CGFloat) { (min(280, max(200, w * 0.286)), min(340, max(280, w * 0.34))) }
}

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
            .foregroundStyle(b.enabled ? (b.danger ? Color.red : Color.tint) : Color.label3).padding(.horizontal, b.title != nil ? 6 : 0).frame(minWidth: 44, minHeight: 44).contentShape(Rectangle())
        }.buttonStyle(.plain).disabled(!b.enabled).accessibilityLabel(b.label).help(b.label)
        return Group { if let sc = b.shortcut { button.keyboardShortcut(sc.0, modifiers: sc.1) } else { button } }
    }
    /// Space the title may use: the wider side's items plus a gap, so it never runs into them (TYPE-28).
    func width(_ items: [BarItem]) -> CGFloat { items.reduce(0) { $0 + ($1.title.map { CGFloat($0.count) * 9.5 + 20 } ?? 44) } }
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
        }.frame(height: 50).layoutPriority(1)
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
    var text: String; var retry: (() -> Void)? = nil
    var body: some View {
        HStack(alignment: .top, spacing: 10) {
            Image(systemName: "exclamationmark.triangle.fill").foregroundStyle(Color.red).accessibilityHidden(true).padding(.top, 2)
            VStack(alignment: .leading, spacing: 0) {
                Text(text).font(T.sub).foregroundStyle(Color.label).fixedSize(horizontal: false, vertical: true)
                if let r = retry { Button("Try Saving Again", action: r).buttonStyle(.plain).font(T.body).foregroundStyle(Color.tint).frame(minHeight: 44, alignment: .leading) }
            }
            Spacer(minLength: 0)
        }.padding(.horizontal, 14).padding(.top, 14).padding(.bottom, retry == nil ? 14 : 2).background(Color.fill4, in: RoundedRectangle(cornerRadius: 14))
        .accessibilityElement(children: .contain).accessibilityLabel("Error: \(text)")
    }
}

struct Toast: View {
    var text: String; var action: (String, () -> Void)? = nil
    var body: some View {
        HStack(spacing: 12) {
            Label(text, systemImage: "checkmark.circle.fill").font(T.sub).foregroundStyle(Color.label)
            if let a = action { Button(a.0, action: a.1).buttonStyle(.plain).font(T.bodyBold).foregroundStyle(Color.tint).frame(minHeight: 44).keyboardShortcut("z", modifiers: .command) }
        }
        .padding(.horizontal, 16).frame(height: 44)
        .background(Color.elevated, in: RoundedRectangle(cornerRadius: 14)).overlay(RoundedRectangle(cornerRadius: 14).stroke(Color.sep, lineWidth: 0.5)).compositingGroup()
        .shadow(color: .black.opacity(0.2), radius: 12, y: 4)
    }
}
struct MenuItem { var title: String; var symbol: String; var danger = false; var action: () -> Void }
struct PullDown: View {
    var items: [MenuItem]; var dismiss: () -> Void
    var body: some View {
        VStack(spacing: 0) {
            ForEach(Array(items.enumerated()), id: \.offset) { i, it in
                Button { dismiss(); it.action() } label: {
                    HStack(spacing: 8) { Text(it.title).font(T.body).lineLimit(1).truncationMode(.tail); Spacer(minLength: 4); Image(systemName: it.symbol).font(.system(size: 17)) }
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
            Text(title).font(T.headline).foregroundStyle(Color.label).multilineTextAlignment(.center).padding(.top, 20).padding(.horizontal, 20)
            Text(message).font(T.foot).foregroundStyle(Color.label2).multilineTextAlignment(.center).padding(.top, 4).padding(.bottom, 18).padding(.horizontal, 20)
            Rectangle().fill(Color.sep).frame(height: 0.5)
            HStack(spacing: 0) {
                Button(action: cancel) { Text("Cancel").font(T.body).foregroundStyle(Color.tint).frame(maxWidth: .infinity, minHeight: 44) }.buttonStyle(.plain).keyboardShortcut(.cancelAction)
                Rectangle().fill(Color.sep).frame(width: 0.5, height: 44)
                Button(action: perform) { Text(confirm).font(T.body).foregroundStyle(Color.red).frame(maxWidth: .infinity, minHeight: 44) }.buttonStyle(.plain)
            }
        }
        .frame(width: Size.alert).background(Color.elevated, in: RoundedRectangle(cornerRadius: 14)).shadow(color: .black.opacity(0.2), radius: 20, y: 10)
        .accessibilityElement(children: .contain).accessibilityAddTraits(.isModal)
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

extension Model {
    func menuItems(_ k: Menu) -> [MenuItem] {
        folders.map { f in MenuItem(title: f.name, symbol: note?.folder == f.id ? "checkmark" : "folder") { self.move(to: f.id) } }
    }
}

// MARK: - Columns

/// The sidebar: All Notes, the folders with counts, Recently Deleted, and New Folder at the foot (NAV-05, TYPE-13).
struct SidebarColumn: View {
    @ObservedObject var m: Model
    var collapsed: Bool
    func row(_ symbol: String, _ title: String, _ w: Where) -> some View {
        let on = !collapsed && m.location == w, n = m.count(w)
        return Button { m.show(w) } label: {
            HStack(spacing: 10) {
                Image(systemName: symbol).font(.system(size: 17)).frame(width: 24).foregroundStyle(on ? Color.white : Color.tint)
                Text(title).font(T.body).foregroundStyle(on ? Color.white : Color.label).lineLimit(1).truncationMode(.tail)
                Spacer(minLength: 4)
                Text("\(n)").font(T.body).monospacedDigit().foregroundStyle(on ? Color.white : Color.label2)
                if collapsed { Image(systemName: "chevron.right").font(.system(size: 13, weight: .semibold)).foregroundStyle(Color.label3) }
            }
            .padding(.horizontal, 12).frame(minHeight: 44).contentShape(Rectangle())
            .background(on ? Color.tintFill : Color.clear, in: RoundedRectangle(cornerRadius: 10))
        }.buttonStyle(.plain).accessibilityElement(children: .ignore).accessibilityLabel("\(title), \(n) note\(n == 1 ? "" : "s")")
        .accessibilityAddTraits(on ? [.isButton, .isSelected] : .isButton)
    }
    var body: some View {
        VStack(spacing: 0) {
            NavBar(title: "")
            Text("Folders").font(T.largeTitle).foregroundStyle(Color.label).frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, 24).padding(.bottom, 12).accessibilityAddTraits(.isHeader)
            if m.loadFailed {
                // Shown once: in this column when it is the only one on screen, otherwise in the list
                if collapsed { EmptyState(symbol: "exclamationmark.triangle", title: "Notes Didn’t Load", message: "Notes couldn’t be reached. Check your connection, then try again.", action: ("Try Again", { m.loadFailed = false })) }
                else { Color.clear.frame(maxHeight: .infinity) }
            } else {
                Scroller {
                    VStack(alignment: .leading, spacing: 14) {
                        VStack(spacing: 2) { row("note.text", "All Notes", .all) }
                        VStack(spacing: 2) { ForEach(m.folders) { f in row("folder", f.name, .folder(f.id)) } }
                        VStack(spacing: 2) { row("trash", "Recently Deleted", .deleted) }
                    }.padding(.horizontal, 12).padding(.bottom, 12)
                }
                Rectangle().fill(Color.sep).frame(height: 0.5)
                Button { m.sheet = "" } label: {
                    Label("New Folder", systemImage: "folder.badge.plus").font(T.body).foregroundStyle(Color.tint)
                        .padding(.horizontal, 24).frame(maxWidth: .infinity, minHeight: 50, alignment: .leading).contentShape(Rectangle())
                }.buttonStyle(.plain).accessibilityLabel("New Folder")
            }
        }.background(Color.grouped)
    }
}

/// The notes list: groups under headings, rich rows (title, time and preview, folder), the open note highlighted.
struct ContentColumn: View {
    @ObservedObject var m: Model
    var collapsed: Bool
    var sidebarButton = false
    func noteRow(_ n: Note, last: Bool) -> some View {
        let on = !collapsed && m.selected == n.id
        let t = noteTitle(of: n.body), p = notePreview(of: n.body), time = rowTime(n.edited)
        let showFolder = m.location == .all || m.searching
        let label = "\(t), \(time), \(p)" + (showFolder ? ", in \(m.folderName(n.folder))" : "") + (n.pinned ? ", pinned" : "")
        return VStack(spacing: 0) {
            Button { m.choose(n.id) } label: {
                HStack(alignment: .top, spacing: 8) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(t).font(T.bodyBold).foregroundStyle(on ? Color.white : Color.label).lineLimit(1).truncationMode(.tail)
                        HStack(spacing: 8) {
                            Text(time).font(T.sub).foregroundStyle(on ? Color.white : Color.label).lineLimit(1).fixedSize()
                            Text(p).font(T.sub).foregroundStyle(on ? Color.white : Color.label2).lineLimit(1).truncationMode(.tail)
                        }
                        if showFolder { Label(m.folderName(n.folder), systemImage: "folder").font(T.foot).foregroundStyle(on ? Color.white : Color.label2).lineLimit(1) }
                    }
                    Spacer(minLength: 4)
                    if n.pinned { Image(systemName: "pin.fill").font(.system(size: 13)).foregroundStyle(on ? Color.white : Color.tint).padding(.top, 4) }
                    if collapsed { Image(systemName: "chevron.right").font(.system(size: 13, weight: .semibold)).foregroundStyle(Color.label3).padding(.top, 4) }
                }
                .padding(.horizontal, 16).padding(.vertical, 10).frame(minHeight: 44, alignment: .top).contentShape(Rectangle())
                .background(on ? Color.tintFill : Color.clear)
            }.buttonStyle(.plain)
            if !last { Hairline() }
        }
        .accessibilityElement(children: .ignore).accessibilityLabel(label).accessibilityAddTraits(on ? [.isButton, .isSelected] : .isButton)
    }
    var emptyMessage: (String, String) {
        switch m.location {
        case .deleted: ("No Deleted Notes", "Notes you delete are kept here for \(Limits.keepDays) days.")
        case .folder: ("No Notes", "Start one with the pencil above.")
        case .all: ("No Notes", "Notes you write appear here.")
        }
    }
    var body: some View {
        VStack(spacing: 0) {
            NavBar(title: m.title,
                   leading: collapsed ? [BarItem(title: "‹ Folders", label: "Folders", action: { m.back(to: .sidebar) })] : sidebarButton ? [BarItem(symbol: "sidebar.leading", label: "Show Folders", action: { m.sidebarOverlay = true })] : [],
                   trailing: m.loadFailed ? [] : (m.canDeleteShownFolder ? [BarItem(symbol: "trash", label: "Delete folder", action: { if case .folder(let f) = m.location { m.alert = .deleteFolder(f) } })] : [])
                       + (m.location == .deleted ? [] : [BarItem(symbol: "square.and.pencil", label: "New Note", shortcut: ("n", .command), action: { m.sidebarOverlay = false; m.newNote() })]))
            if m.loadFailed {
                EmptyState(symbol: "exclamationmark.triangle", title: "Notes Didn’t Load", message: "Notes couldn’t be reached. Check your connection, then try again.", action: ("Try Again", { m.loadFailed = false }))
            } else if m.visible.isEmpty && !m.searching {
                let e = emptyMessage
                EmptyState(symbol: m.location == .deleted ? "trash" : "note.text", title: e.0, message: e.1, action: m.location == .deleted ? nil : ("New Note", { m.newNote() }))
            } else {
                if m.location != .deleted { SearchField(text: $m.query).padding(.horizontal, 16).padding(.bottom, 8) }
                if m.visible.isEmpty {
                    EmptyState(symbol: "magnifyingglass", title: "No Results", message: "No note says “\(m.query)”.")
                } else {
                    Scroller {
                        VStack(alignment: .leading, spacing: 20) {
                            if m.searching { Text("Results from all folders").font(T.foot).foregroundStyle(Color.label2).padding(.horizontal, 16).padding(.bottom, -8) }
                            ForEach(grouped(m.visible), id: \.heading) { g in
                                VStack(alignment: .leading, spacing: 8) {
                                    HStack(spacing: 6) {
                                        if g.heading == "Pinned" { Image(systemName: "pin.fill").font(.system(size: 13)).foregroundStyle(Color.label2).accessibilityHidden(true) }
                                        Text(g.heading).font(T.headline).foregroundStyle(Color.label).accessibilityAddTraits(.isHeader)
                                    }.padding(.horizontal, 16)
                                    VStack(spacing: 0) { ForEach(Array(g.notes.enumerated()), id: \.element.id) { i, n in noteRow(n, last: i == g.notes.count - 1) } }
                                        .background(Color.groupedRow).clipShape(RoundedRectangle(cornerRadius: 10))
                                }
                            }
                            Text("\(m.visible.count) Note\(m.visible.count == 1 ? "" : "s")").font(T.foot).foregroundStyle(Color.label2).frame(maxWidth: .infinity)
                            if m.location == .deleted { Text("Deleted notes are removed after \(Limits.keepDays) days.").font(T.foot).foregroundStyle(Color.label2).frame(maxWidth: .infinity) }
                        }.padding(.horizontal, 16).padding(.bottom, 24)
                    }
                }
            }
        }
        .background(Color.grouped)
    }
}

/// The note: an "Edited" line over the text, which is saved as it is typed. A deleted note is read-only.
struct DetailColumn: View {
    @ObservedObject var m: Model
    var collapsed: Bool
    @FocusState var typing: Bool
    var body: some View {
        VStack(spacing: 0) {
            if let n = m.note { content(n) }
            else {
                NavBar(title: "", leading: collapsed ? [BarItem(title: "‹ \(m.title)", label: "Back", action: { m.back(to: .content) })] : [])
                if m.loadFailed || m.notes.isEmpty { Color.clear.frame(maxHeight: .infinity) }
                else { EmptyState(symbol: "note.text", title: "No Note Selected", message: "Pick a note, or start one.") }
            }
        }
        .background(Color.elevated)
        .overlay(alignment: .topTrailing) { if let k = m.menu, k == .move { PullDown(items: m.menuItems(k), dismiss: { m.menu = nil }).padding(.top, 50).padding(.trailing, 12) } }
    }
    func content(_ n: Note) -> some View {
        let gone = n.deleted != nil
        let back = collapsed ? [BarItem(title: "‹ \(m.title)", label: "Back to \(m.title)", action: { m.back(to: .content) })] : []
        let actions: [BarItem] = gone
            ? [BarItem(title: "Recover", label: "Recover note", action: { m.recover() }), BarItem(title: "Delete", label: "Delete note forever", danger: true, action: { m.alert = .deleteForever(n.id) })]
            : [BarItem(symbol: "folder", label: "Move to folder", action: { m.menu = .move }),
               BarItem(symbol: n.pinned ? "pin.slash" : "pin", label: n.pinned ? "Unpin note" : "Pin note", action: { m.togglePin() }),
               BarItem(symbol: "trash", label: "Delete note", action: { m.trash() })]
        return VStack(spacing: 0) {
            NavBar(title: "", leading: back, trailing: actions)
            if let b = m.banner { Banner(text: b, retry: { m.save() }).padding(.horizontal, 16).padding(.bottom, 8) }
            Scroller {
                VStack(alignment: .leading, spacing: 12) {
                    VStack(spacing: 2) {
                        if let d = n.deleted { Text("Deleted " + fmt("d MMMM yyyy", d) + " at " + fmt("HH:mm", d)).font(T.foot).foregroundStyle(Color.label2) }
                        Text(editedLine(n.edited)).font(T.foot).foregroundStyle(Color.label2)
                    }.frame(maxWidth: .infinity)
                    if !gone, let l = limitNote(m.shown.count) { Text(l).font(T.foot).foregroundStyle(Color.label2).frame(maxWidth: 640, alignment: .leading) }
                    if gone { Text(n.body).font(T.body).foregroundStyle(Color.label).textSelection(.enabled).frame(maxWidth: 640, alignment: .leading) }
                    else if renderMode {
                        Text(m.shown.isEmpty ? "Start writing" : m.shown).font(T.body).foregroundStyle(m.shown.isEmpty ? Color.label2 : Color.label).frame(maxWidth: 640, alignment: .leading)
                    } else {
                        TextEditor(text: Binding(get: { m.shown }, set: { m.type($0) })).font(T.body).scrollContentBackground(.hidden).frame(minHeight: 400).frame(maxWidth: 640)
                            .accessibilityLabel("Note text").focused($typing).onAppear { if m.shown.isEmpty { typing = true } }
                            .overlay(alignment: .topLeading) { if m.shown.isEmpty { Text("Start writing").font(T.body).foregroundStyle(Color.label2).padding(.leading, 5).allowsHitTesting(false) } }
                            .task(id: m.draft) { if m.draft != nil, m.banner == nil { try? await Task.sleep(for: .milliseconds(600)); if !Task.isCancelled { m.save() } } }
                    }
                }.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 24).frame(maxWidth: .infinity, alignment: .leading)
            }
        }
    }
}

// MARK: - Overlays: the New Folder sheet and the alerts

struct SheetView: View {
    @ObservedObject var m: Model
    @State var name: String
    init(m: Model, name: String) { self.m = m; _name = State(initialValue: name) }
    var err: String? { checkFolder(name, others: m.folders.map(\.name)) }
    var canAdd: Bool { !name.trimmingCharacters(in: .whitespaces).isEmpty && err == nil }
    var body: some View {
        VStack(spacing: 0) {
            NavBar(title: "New Folder", leading: [BarItem(title: "Cancel", label: "Cancel", shortcut: (.escape, []), action: { m.sheet = nil })],
                   trailing: [BarItem(title: "Add", label: "Add", confirm: true, enabled: canAdd, shortcut: (.return, []), action: { _ = m.addFolder(name) })])
            Section_(footer: err ?? "Folders keep related notes together.", footerError: err != nil) {
                HStack(spacing: 12) {
                    Text("Name").font(T.body).foregroundStyle(Color.label).frame(width: 96, alignment: .leading)
                    if renderMode { Text(name.isEmpty ? "Recipes" : name).font(T.body).foregroundStyle(name.isEmpty ? Color.label2 : err != nil ? Color.red : Color.label).lineLimit(1).truncationMode(.head).frame(maxWidth: .infinity, alignment: .leading) }
                    else { TextField("Recipes", text: $name).textFieldStyle(.plain).font(T.body).accessibilityLabel("Folder name") }
                }.padding(.horizontal, 16).frame(minHeight: 44)
            }.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 20).frame(maxWidth: .infinity, alignment: .leading)
        }
        .background(Color.grouped, in: RoundedRectangle(cornerRadius: 14)).shadow(color: .black.opacity(0.2), radius: 20, y: 10)
        .onChange(of: name) { _, v in m.sheet = v }
    }
}

// MARK: - Root

struct NotesView: View {
    @StateObject var m: Model
    init(script: String) { let model = Model(); model.apply(script: script); _m = StateObject(wrappedValue: model) }

    var body: some View {
        GeometryReader { geo in
            let w = geo.size.width
            let collapsed = w < railWidth
            let (sw, cw) = Size.columns(w)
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
                        ContentColumn(m: m, collapsed: false, sidebarButton: true).frame(width: cw)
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
                .disabled(m.sheet != nil || m.alert != nil).accessibilityHidden(m.sheet != nil || m.alert != nil)
                overlays(compact: collapsed, geo: geo.size)
            }
            .onChange(of: collapsed || w >= 900) { _, hidden in if hidden { m.sidebarOverlay = false } }
        }
    }

    @ViewBuilder func overlays(compact: Bool, geo: CGSize) -> some View {
        if m.menu != nil { Color.clear.contentShape(Rectangle()).onTapGesture { m.menu = nil }.accessibilityHidden(true) }
        if m.menu != nil || m.sidebarOverlay { Button("") { m.menu = nil; m.sidebarOverlay = false }.keyboardShortcut(.cancelAction).opacity(0).frame(width: 0, height: 0) }
        if let t = m.toast {
            Toast(text: t, action: t == "Note deleted" ? ("Undo", { m.undo() }) : nil).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottom).padding(.bottom, 24)
                .task(id: t) { if !renderMode { AccessibilityNotification.Announcement(t).post(); try? await Task.sleep(for: .seconds(4)); m.toast = nil } }
        }
        if let name = m.sheet {
            Color.black.opacity(0.4).ignoresSafeArea()
            SheetView(m: m, name: name).frame(maxWidth: min(540, geo.width - 32))
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: compact ? .top : .center).padding(.top, compact ? 24 : 0)
        }
        if let a = m.alert {
            Color.black.opacity(0.4).ignoresSafeArea()
            switch a {
            case .deleteFolder(let f):
                let n = m.live.filter { $0.folder == f && !isBlank($0.body) }.count
                AlertView(title: "Delete “\(m.folderName(f))”?", message: n == 0 ? "The folder is empty." : "Its \(n) note\(n == 1 ? "" : "s") go to Recently Deleted for \(Limits.keepDays) days.", confirm: "Delete", cancel: { m.alert = nil }, perform: { m.deleteFolder(f) })
            case .deleteForever(let id):
                AlertView(title: "Delete This Note Forever?", message: "It cannot be brought back.", confirm: "Delete", cancel: { m.alert = nil }, perform: { m.purge(id) })
            }
        }
    }
}

// MARK: - Self-test

@MainActor func selfTest() -> Bool {
    var ok = true
    func check(_ name: String, _ c: Bool) { print((c ? "PASS " : "FAIL ") + name); if !c { ok = false } }
    func ids(_ ns: [Note]) -> [Int] { ns.map(\.id) }
    // 001 browse
    let m0 = Model()
    check("001 groups in order", grouped(m0.live).map(\.heading) == ["Pinned", "Today", "Yesterday", "Previous 7 Days", "Previous 30 Days", "April", "2025"])
    check("001 pinned first, newest edit first", ids(grouped(m0.live)[0].notes) == [1, 3])
    check("001 title is the first non-blank line", noteTitle(of: "\n\n  Hello  \nworld") == "Hello")
    check("001 empty title reads New Note", noteTitle(of: " \n ") == "New Note")
    check("001 title clipped to 120", noteTitle(of: String(repeating: "a", count: 300)).count == 120)
    check("001 preview is the second non-blank line", notePreview(of: "A\n\n\nB\nC") == "B")
    check("001 preview with one line", notePreview(of: "A") == "No additional text")
    check("001 time today", rowTime(at(2026, 6, 9, 9, 41)) == "09:41")
    check("001 time yesterday", rowTime(at(2026, 6, 8, 23, 0)) == "Yesterday")
    check("001 time weekday this week", rowTime(at(2026, 6, 6, 18, 30)) == "Saturday")
    check("001 time older is dd/mm/yyyy", rowTime(at(2026, 6, 2, 9, 0)) == "02/06/2026" && rowTime(at(2025, 12, 3)) == "03/12/2025")
    check("001 edited line", editedLine(sampleNotes[0].edited) == "Edited 9 June 2026 at 09:41")
    check("001 heading boundaries 7 and 30 days", heading(Note(id: 0, folder: 1, body: "", edited: at(2026, 6, 2))) == "Previous 7 Days" && heading(Note(id: 0, folder: 1, body: "", edited: at(2026, 6, 1))) == "Previous 30 Days" && heading(Note(id: 0, folder: 1, body: "", edited: at(2026, 5, 10))) == "Previous 30 Days" && heading(Note(id: 0, folder: 1, body: "", edited: at(2026, 5, 9))) == "May")
    check("001 counts: all, folder, deleted", m0.count(.all) == 8 && m0.count(.folder(1)) == 4 && m0.count(.deleted) == 2)
    m0.show(.folder(2)); check("001 a folder lists only its notes", ids(m0.visible.sorted { $0.id < $1.id }) == [3, 5])
    m0.show(.deleted); check("001 Recently Deleted lists deleted notes only", ids(m0.visible.sorted { $0.id < $1.id }) == [9, 10])
    // 002 write
    let m1 = Model(); m1.show(.folder(3)); m1.newNote()
    check("002 new note is blank, in the shown folder, and open", m1.note?.body == "" && m1.note?.folder == 3 && m1.selected == m1.note?.id && m1.column == .detail)
    let m2 = Model(); m2.newNote(); check("002 from All Notes it goes to the first folder", m2.note?.folder == 1)
    let m3 = Model(); m3.show(.deleted); m3.newNote(); check("002 no new note in Recently Deleted", m3.selected == nil && m3.notes.count == 10)
    let m4 = Model(); m4.choose(2); let e0 = m4.note!.edited; m4.now = at(2026, 6, 9, 11, 0)
    m4.type(m4.shown); _ = m4.save(); check("002 saving identical text keeps the edited time", m4.note!.edited == e0)
    m4.type("Trip to Lisbon\nNew plan"); check("002 typing does not write until saved", m4.note!.body.hasPrefix("Trip to Lisbon\nFlights") && m4.shown == "Trip to Lisbon\nNew plan")
    _ = m4.save(); check("002 saving writes the text and the edited time", m4.note!.body == "Trip to Lisbon\nNew plan" && m4.note!.edited == m4.now && m4.draft == nil)
    m4.togglePin(); m4.move(to: 2); check("002 pinning and moving leave the edited time alone", m4.note!.edited == m4.now)
    let m5 = Model(); m5.choose(2); m5.type("Changed"); m5.failNextSave = true
    check("002 a failed save reports", m5.save() == false && m5.banner != nil)
    check("002 a failed save keeps the typed text", m5.draft == "Changed" && m5.note!.body.hasPrefix("Trip") && m5.shown == "Changed")
    check("002 saving again works and clears the banner", m5.save() && m5.banner == nil && m5.note!.body == "Changed")
    let m6 = Model(); m6.choose(2); m6.type(String(repeating: "x", count: 30_000)); check("002 text is capped at 20,000", m6.shown.count == Limits.body)
    let m7 = Model(); m7.newNote(); let blank = m7.selected!; m7.choose(1)
    check("002 a blank note is deleted for good when left", !m7.notes.contains { $0.id == blank } && m7.count(.deleted) == 2)
    let m8 = Model(); m8.choose(2); m8.type("Edited then left"); m8.choose(1); check("002 leaving saves what was typed", m8.notes.first { $0.id == 2 }!.body == "Edited then left")
    let m9 = Model(); m9.choose(2); m9.type("   \n"); m9.show(.all); check("002 a note cleared to blanks is deleted when left", !m9.notes.contains { $0.id == 2 })
    // 003 find
    let ms = Model(); ms.query = "LISBON"; check("003 case-insensitive match in the body", ids(ms.visible) == [2])
    ms.query = "market"; check("003 body words, across folders", Set(ids(ms.visible)) == [1, 7])
    ms.show(.folder(2)); ms.query = "sourdough"; check("003 a search ignores the shown folder", Set(ids(ms.visible)) == [1, 4])
    ms.query = "batteries"; check("003 deleted notes are not searched", ms.visible.isEmpty)
    ms.query = "lisbon"; ms.show(.all); check("003 choosing a place clears the search", ms.query == "")
    ms.query = "lisbon"; ms.newNote(); check("003 starting a note clears the search", ms.query == "")
    ms.query = "  "; check("003 blank search shows the place", !ms.searching)
    // 004 pin
    let mp = Model(); mp.choose(2); mp.togglePin(); check("004 pin puts it under Pinned", grouped(mp.live)[0].notes.contains { $0.id == 2 })
    mp.togglePin(); check("004 unpin returns it to its date group", !grouped(mp.live)[0].notes.contains { $0.id == 2 })
    mp.choose(1); mp.trash(); check("004 deleting a note unpins it", mp.notes.first { $0.id == 1 }!.pinned == false)
    mp.choose(1); mp.togglePin(); check("004 a deleted note cannot be pinned", mp.notes.first { $0.id == 1 }!.pinned == false)
    // 005 folders
    let mf = Model()
    check("005 duplicate refused, ignoring case", checkFolder("work", others: mf.folders.map(\.name)) == "There is already a folder called “work”.")
    check("005 blank is not an error but cannot be added", checkFolder("  ", others: []) == nil && !mf.addFolder("  "))
    check("005 60 characters ok, 61 refused", checkFolder(String(repeating: "a", count: 60), others: []) == nil && checkFolder(String(repeating: "a", count: 61), others: []) != nil)
    check("005 the duplicate is not added", !mf.addFolder("Work") && mf.folders.count == 3)
    check("005 a new folder is added, trimmed, and shown", mf.addFolder("  Ideas ") && mf.folders.last!.name == "Ideas" && mf.location == .folder(mf.folders.last!.id))
    mf.show(.folder(2)); mf.newNote(); let b2 = mf.selected!; mf.leave()
    mf.show(.folder(2)); mf.deleteFolder(2)
    check("005 deleting a folder sends its notes to Recently Deleted", mf.notes.filter { $0.folder == 2 && $0.deleted != nil }.map(\.id).sorted() == [3, 5, 10] && !mf.notes.contains { $0.id == b2 })
    check("005 the folder is gone and the window falls back to All Notes", !mf.folders.contains { $0.id == 2 } && mf.location == .all)
    check("005 pins are cleared on deleted notes", mf.notes.first { $0.id == 3 }!.pinned == false)
    mf.deleteFolder(1); check("005 the first folder cannot be deleted", mf.folders.contains { $0.id == 1 })
    mf.choose(3); mf.recover()
    check("005 a recovered note from a deleted folder lands in the first folder", mf.notes.first { $0.id == 3 }!.folder == 1 && mf.notes.first { $0.id == 3 }!.deleted == nil)
    let mq = Model(); mq.show(.folder(1)); check("005 the first folder offers no Delete Folder", !mq.canDeleteShownFolder); mq.show(.folder(3)); check("005 other folders do", mq.canDeleteShownFolder)
    // 006 move
    let mv = Model(); mv.choose(2); mv.show(.folder(1)); mv.choose(2); mv.move(to: 3)
    check("006 move changes the folder and keeps the note open", mv.note!.folder == 3 && mv.selected == 2)
    check("006 it leaves the shown folder's list", !ids(mv.visible).contains(2))
    mv.show(.deleted); mv.choose(9); mv.move(to: 3); check("006 a deleted note cannot be moved", mv.note!.folder == 1)
    // 007 delete and recover
    let md = Model(); md.choose(2); md.trash()
    check("007 delete moves to Recently Deleted", md.notes.first { $0.id == 2 }!.deleted == md.now && md.selected == nil && md.count(.deleted) == 3)
    md.choose(2); check("007 a deleted note is read-only", { md.type("x"); return md.draft == nil }())
    md.recover(); check("007 recover returns it to its folder", md.notes.first { $0.id == 2 }!.deleted == nil && md.count(.deleted) == 2)
    let mb = Model(); mb.newNote(); mb.trash(); check("007 deleting a blank note removes it for good", mb.count(.deleted) == 2 && mb.notes.count == 10)
    let msw = Model(); msw.now = at(2026, 6, 20, 10, 0); msw.sweep(); check("007 a note deleted more than 30 days ago is removed", !msw.notes.contains { $0.id == 10 } && msw.notes.contains { $0.id == 9 })
    let msw2 = Model(); msw2.now = at(2026, 6, 19, 10, 0); msw2.notes[9].deleted = at(2026, 5, 20, 9, 0); msw2.sweep(); check("007 day 30 is kept, day 31 goes", msw2.notes.contains { $0.id == 10 })
    // 008 delete forever
    let mx = Model(); mx.choose(9); mx.alert = .deleteForever(9); mx.purge(9)
    check("008 delete forever removes a deleted note", !mx.notes.contains { $0.id == 9 } && mx.alert == nil)
    mx.purge(1); check("008 a live note cannot be purged", mx.notes.contains { $0.id == 1 })
    // 009 failure
    let ml = Model(); ml.apply(script: "loadfail"); check("009 load failure state set", ml.loadFailed)
    // 011 list as an agent
    let ma = Model()
    if case .success(let l) = ma.agentList() { check("011 newest edit first, deleted excluded", l.map(\.id) == [1, 3, 8, 2, 4, 5, 6, 7]) } else { check("011 list", false) }
    if case .success(let l) = ma.agentList(folder: "WORK") { check("011 folder by name, ignoring case", l.map(\.id) == [3, 5] && l[0].folder == "Work") } else { check("011 folder", false) }
    if case .success(let l) = ma.agentList(search: "market") { check("011 search words", Set(l.map(\.id)) == [1, 7]) } else { check("011 search", false) }
    check("011 unknown folder", errorText(ma.agentList(folder: "Nope")) == "There is no folder called “Nope”.")
    check("011 over-long search refused", errorText(ma.agentList(search: String(repeating: "a", count: 101))) == "Search for 100 characters or fewer.")
    if case .success(let l) = ma.agentList(folder: "Notes") { check("011 summary fields", l[0].title == "Groceries" && l[0].preview == "Oat milk, eggs, spinach, lemons" && l[0].pinned) } else { check("011 fields", false) }
    // 011 read as an agent
    if case .success(let n) = ma.agentRead(2) { check("012 read returns the whole body", n.body == sampleNotes[1].body) } else { check("012 read", false) }
    check("012 deleted note reads as missing", errorText(ma.agentRead(9)) == "There is no such note.")
    check("012 missing note", errorText(ma.agentRead(404)) == "There is no such note.")
    // 012 create as an agent
    let mc = Model()
    if case .success(let r) = mc.agentCreate(body: "Idea\nDo it") { check("013 create defaults to the first folder", r.folder == "Notes" && mc.notes.first { $0.id == r.id }!.folder == 1) } else { check("013 create", false) }
    if case .success(let r) = mc.agentCreate(body: "Pasta", folder: "recipes") { check("013 create in a named folder", r.folder == "Recipes") } else { check("013 named", false) }
    check("013 blank refused", errorText(mc.agentCreate(body: " \n ")) == "A note needs some text.")
    check("013 unknown folder refused", errorText(mc.agentCreate(body: "x", folder: "Nope")) == "There is no folder called “Nope”.")
    check("013 over 20,000 refused", errorText(mc.agentCreate(body: String(repeating: "x", count: 20_001))) == "A note holds 20,000 characters at most.")
    check("013 exactly 20,000 accepted", { if case .success = mc.agentCreate(body: String(repeating: "x", count: 20_000)) { return true } else { return false } }())
    // 013 append as an agent
    let mg = Model()
    if case .success(let r) = mg.agentAppend(6, text: "Dune") { check("014 append adds a new line", mg.notes.first { $0.id == 6 }!.body.hasSuffix("Dispossessed\nDune") && r.title == "Book list") } else { check("014 append", false) }
    check("014 append bumps the edited time", mg.notes.first { $0.id == 6 }!.edited == mg.now)
    mg.notes[5].body = "Line\n"; _ = mg.agentAppend(6, text: "Next"); check("014 no extra newline after a trailing one", mg.notes[5].body == "Line\nNext")
    check("014 deleted note refused", errorText(mg.agentAppend(9, text: "x")) == "A deleted note cannot be changed: recover it first.")
    check("014 missing note refused", errorText(mg.agentAppend(404, text: "x")) == "There is no such note.")
    mg.notes[5].body = String(repeating: "x", count: 19_995)
    check("014 append over the limit refused, note unchanged", errorText(mg.agentAppend(6, text: "123456")) == "A note holds 20,000 characters at most." && mg.notes[5].body.count == 19_995)
    let mh = Model(); mh.choose(2); mh.type("Typing now"); _ = mh.agentAppend(1, text: "More")
    check("014 an agent's change to another note leaves the typed draft", mh.draft == "Typing now")
    _ = mh.agentAppend(2, text: "Agent line"); _ = mh.save()
    check("014 saving over an agent's change on the same note: last save wins (open question)", mh.note!.body == "Typing now")
    // review round 1
    let rf = Model(); rf.choose(2); rf.type("Typed text"); rf.failNextSave = true
    rf.choose(1)
    check("009 a failed save keeps the note open and the text when choosing another note", rf.selected == 2 && rf.draft == "Typed text" && rf.banner != nil && rf.notes.first { $0.id == 2 }!.body.hasPrefix("Trip"))
    rf.failNextSave = true; rf.show(.deleted); check("009 a failed save refuses to change place", rf.location == .all && rf.draft == "Typed text")
    rf.failNextSave = true; rf.back(to: .content); check("009 a failed save refuses to go back", rf.column == .detail && rf.draft == "Typed text")
    rf.failNextSave = true; rf.trash(); check("009 a failed save refuses to delete, so the old text is not trashed", rf.notes.first { $0.id == 2 }!.deleted == nil && rf.draft == "Typed text")
    rf.failNextSave = true; rf.newNote(); check("009 a failed save refuses to start another note", rf.selected == 2 && rf.notes.count == 10)
    rf.choose(2); check("009 choosing the open note again keeps the draft and banner", rf.draft == "Typed text" && rf.banner != nil)
    rf.choose(1); check("009 once the save works, leaving is allowed and the text is stored", rf.selected == 1 && rf.notes.first { $0.id == 2 }!.body == "Typed text" && rf.banner == nil)
    let rr = Model(); rr.choose(2); rr.type("Half typed"); var fresh = rr.notes; fresh.append(Note(id: 77, folder: 1, body: "By an agent", edited: clock)); rr.reload(fresh)
    check("010 a reload shows the agent's note and keeps the typed draft", rr.notes.contains { $0.id == 77 } && rr.draft == "Half typed" && rr.shown == "Half typed")
    let rt = Model(); rt.choose(1); rt.trash()
    check("007 delete shows a toast with Undo available", rt.toast == "Note deleted" && rt.undoNote?.id == 1)
    rt.undo(); check("007 undo restores the note, still pinned", rt.notes.first { $0.id == 1 }!.deleted == nil && rt.notes.first { $0.id == 1 }!.pinned && rt.selected == 1)
    rt.choose(2); rt.move(to: 3); check("006 move shows a toast naming the folder", rt.toast == "Moved to Recipes")
    rt.show(.deleted); rt.choose(9); rt.recover(); check("007 recover shows a toast naming the folder", rt.toast == "Recovered to Notes")
    check("005 reserved names refused", checkFolder("all notes", others: []) != nil && checkFolder("Recently Deleted", others: []) != nil)
    let rw = Model(); rw.query = "market oat"; check("003 every word must match, in any order", ids(rw.visible) == [1])
    rw.query = "lemons oat"; check("003 words in another order", ids(rw.visible) == [1])
    rw.query = "oat zebra"; check("003 a missing word means no match", rw.visible.isEmpty)
    if case .success(let l) = rw.agentList(search: "lemons OAT") { check("011 agent search matches every word", l.map(\.id) == [1]) } else { check("011 agent words", false) }
    check("001 a CRLF body has a clean title", noteTitle(of: "Title\r\nSecond\r\nThird") == "Title" && notePreview(of: "Title\r\nSecond\r\nThird") == "Second")
    check("001 a very long first line does not hide the preview", notePreview(of: String(repeating: "a", count: 500) + "\nSecond") == "Second")
    check("001 many blank lines still find the title", noteTitle(of: String(repeating: "\n", count: 500) + "Late title") == "Late title")
    check("014 appending blank text is refused", errorText(Model().agentAppend(1, text: "  \n")) == "There is nothing to add.")
    check("002 the limit note appears from 19,000 and at the cap", limitNote(18_999) == nil && limitNote(19_000) == "19,000 of 20,000 characters" && limitNote(20_000)?.hasPrefix("The limit is") == true)
    let rd = Model(); rd.show(.folder(3)); rd.newNote(); rd.deleteFolder(3)
    check("005 delete folder with an open blank note leaves nothing behind", !rd.notes.contains { isBlank($0.body) && $0.deleted == nil } )
    // sizes (shared component spec)
    check("size alert is 270 wide", Size.alert == 270)
    check("size columns at 980: sidebar 280, content 333.2", Size.columns(980).sidebar == 280 && abs(Size.columns(980).content - 333.2) < 0.01)
    check("size columns at 700: sidebar 200.2, content 280", abs(Size.columns(700).sidebar - 200.2) < 0.01 && Size.columns(700).content == 280)
    check("size columns never exceed 280 and 340", Size.columns(2000).sidebar == 280 && Size.columns(2000).content == 340)
    // NFR: long content stays inside its box (decision 010). The engine rules are asserted here; wrapping, the ellipsis and the
    // absence of any sideways scroll are layout, which this self-test cannot measure: they are seen in the longcontent images.
    check("NFR overflow: the fixture folder name is exactly 60 characters and is accepted", longFolderName.count == Limits.folder && checkFolder(longFolderName, others: []) == nil)
    check("NFR overflow: a 70-character folder name is refused with the 60-character sentence", checkFolder(longNewFolderName, others: []) == "Use 60 characters or fewer.")
    check("NFR overflow: the fixture first line is over 120 characters with no space to break at", longFirstLine.count > Limits.title && !longFirstLine.contains(" "))
    check("NFR overflow: a row gets a title of at most 120 characters, the note keeps the whole line", noteTitle(of: longNotes[0].body).count == Limits.title && lines(longNotes[0].body).first == longFirstLine)
    check("NFR overflow: the preview is the whole second line; the row, not the engine, cuts it", notePreview(of: longNotes[0].body) == longLink && longLink.count > 120)
    check("NFR overflow: the long note is inside the 20,000-character limit", longNotes[0].body.count <= Limits.body)
    check("NFR overflow: a search for the unbroken first line finds the note", matchesWords(longNotes[0].body, longFirstLine))
    let mlong = Model(); mlong.apply(script: "longcontent")
    check("NFR overflow: longcontent adds the long-named folder with two notes and opens the long note", mlong.folderName(4) == longFolderName && mlong.count(.folder(4)) == 2 && mlong.selected == 11)
    if case .success(let n) = mlong.agentRead(11) { check("NFR overflow: an agent reads the whole long note unchanged", n.body == longNotes[0].body) } else { check("NFR overflow: an agent reads the long note", false) }
    print("INFO overflow: wrapping, the ellipsis and the absence of sideways scrolling are layout, checked in the images, not here")
    // contrast: text 4.5:1 on its real surface, both appearances
    for (n, a) in [("light", NSAppearance.Name.aqua), ("dark", NSAppearance.Name.darkAqua)] {
        let pairs: [(String, NSColor, NSColor)] = [
            ("label/grouped", Tok.label, Tok.bgGroupedElevated), ("label/row", Tok.label, Tok.bgGroupedElevated2), ("label/elevated (note text)", Tok.label, Tok.bgElevated),
            ("label2/grouped", Tok.label2, Tok.bgGroupedElevated), ("label2/row", Tok.label2, Tok.bgGroupedElevated2), ("label2/elevated", Tok.label2, Tok.bgElevated),
            ("tint/grouped", Tok.tint, Tok.bgGroupedElevated), ("tint/row", Tok.tint, Tok.bgGroupedElevated2), ("tint/elevated", Tok.tint, Tok.bgElevated),
            ("red/row", Tok.red, Tok.bgGroupedElevated2), ("red/elevated", Tok.red, Tok.bgElevated), ("red/grouped", Tok.red, Tok.bgGroupedElevated),
            ("white/tint-fill (selected row)", .white, Tok.tintFill),
            ("label/banner (fill4 over elevated)", Tok.label, flat(Tok.fill4, over: Tok.bgElevated, a)),
            ("tint/banner (fill4 over elevated)", Tok.tint, flat(Tok.fill4, over: Tok.bgElevated, a)),
            ("label2/search field (fill4 over grouped)", Tok.label2, flat(Tok.fill4, over: Tok.bgGroupedElevated, a)),
        ]
        for (name, fg, bg) in pairs {
            let r = contrast(fg, bg, a); print(String(format: "INFO %@ %@ %.2f", n, name, r))
            check("NFR \(n) \(name) >= 4.5", r >= 4.5)
        }
        // Known limit (D1): the chevron is Apple's standard label3 glyph, drawn as iPadOS draws it; its ratio is measured, not asserted.
        let gl = contrast(Tok.label3, Tok.bgGroupedElevated2, a); print(String(format: "MEASURED known limit %@ chevron (label3)/row %.2f (COLOR-16 asks 3:1 of a meaningful glyph; Apple draws it the same)", n, gl))
    }
    print(ok ? "ALL PASS" : "SOME FAILED")
    return ok
}

// MARK: - Entry

@MainActor func renderGrab(to path: String) -> Bool {
    let parts = (argument("--size") ?? "980x640").split(separator: "x").compactMap { Double($0) }
    guard parts.count == 2 else { return false }
    let view = NotesView(script: argument("--keys") ?? "many,select:1")
        .frame(width: parts[0], height: parts[1])
        .environment(\.colorScheme, argument("--appearance") == "dark" ? .dark : .light)
    let renderer = ImageRenderer(content: view)
    renderer.scale = 2
    guard let tiff = renderer.nsImage?.tiffRepresentation, let rep = NSBitmapImageRep(data: tiff),
          let png = rep.representation(using: .png, properties: [:]) else { return false }
    return (try? png.write(to: URL(fileURLWithPath: path))) != nil
}

@main
struct NotesApp: App {
    init() {
        if CommandLine.arguments.contains("--selftest") { exit(MainActor.assumeIsolated { selfTest() } ? 0 : 1) }
        if let out = argument("--render") { exit(MainActor.assumeIsolated { renderGrab(to: out) } ? 0 : 1) }
        NSApplication.shared.setActivationPolicy(.regular)
        DispatchQueue.main.async { NSApplication.shared.activate(ignoringOtherApps: true) }
    }
    var body: some Scene {
        WindowGroup("Notes") {
            NotesView(script: argument("--keys") ?? "many,select:1").frame(minWidth: 360, minHeight: 420)
        }
        .defaultSize(width: 980, height: 640)
    }
}
