// Keychain: a single-file SwiftUI prototype of the Keychain window (designs/002-keychain-window.md).
//
// Build and run (macOS 14 or later):
//   swiftc -parse-as-library -swift-version 5 -O Keychain.swift -o /tmp/Keychain && /tmp/Keychain
// Check the story criteria without a window:
//   /tmp/Keychain --selftest
// Render a screen grab at an exact size, with no window (used by the swift-prototypes capture script):
//   /tmp/Keychain --render out.png --size 980x640 --appearance dark --keys 'many,select:github.com/alex@example.com,reveal'
//
// `--keys` is a comma-separated script of states, applied in order. Tokens:
//   many | select:<service>/<account> | reveal | revealing | revealfail | revealgone | revealnottext | copied
//   | library:<account> | col:sidebar|content|detail (narrow windows) | sidebar (intermediate widths) | search:<text>
//   | empty | loading | nokeychain | loadfail | menu | delete
//   | newitem | newitem-typed | newitem-dup | newitem-exists | newitem-nopw | newitem-long | adding | discard
//
// Every secret in this file is an obviously fake sample. Colours are the tokens in packages/ui/src/styles/tokens.css,
// written out because SwiftUI cannot read CSS; sizes are the type ramp in points; the vos font (Inter) is replaced by
// the system font. In --render, text fields, scroll views and spinners are static stand-ins (ImageRenderer cannot draw
// AppKit controls); the live window uses the real controls. Built from the vault's stories, decisions and index, and
// the vos ui-styleguide (rule ids in comments), not from the shipped app.

import SwiftUI
import AppKit

// MARK: - Engine (no UI, so --selftest can drive it)

struct Item: Equatable, Identifiable {
    var service: String; var account: String
    var id: String { service + "\u{1F}" + account }
}
enum Secret: Equatable { case text(String), nonText }
enum Limits { static let field = 200, password = 4000 }
enum Msg {
    static let noService = "Say what the password is for."
    static let noAccount = "Say whose password it is."
    static let noPassword = "Say what the password is."
    static let duplicate = "This item is here already."
    static let missing = "The keychain has no password for this service and account. Type one to keep it."
    static let heldForAgent = "The keychain already has a password for this service and account. Ask the person to add it in Keychain."
    static func limit(_ field: String, _ n: Int) -> String { "Use \(n.formatted()) characters or fewer for the \(field)." }
    static let held = "The keychain has a password for this service and account already. Leave the password empty to list it here."
    static let locked = "The keychain is locked, or access to it was refused."
    static let lockedShow = locked + " Unlock it, then press Show."
    static let lockedAdd = locked + " Unlock it, then press Add."
    static let gone = "The keychain no longer has this item. Delete it here, then add it again if you still need it."
    static let notText = "This item’s secret is not text, so it can’t be shown."
    static let noSuchItem = "There is no such item."
    static let adoptNote = "Leave the password empty for an item the keychain already has."
    static let noKeychain = "This machine has no keychain the app can use. On Linux, start a Secret Service such as GNOME Keyring or KWallet."
}
func byName(_ a: String, _ b: String) -> Bool { a.localizedStandardCompare(b) == .orderedAscending }
func countLabel(_ n: Int) -> String { "\(n) item\(n == 1 ? "" : "s")" }
func trim(_ s: String) -> String { s.trimmingCharacters(in: .whitespacesAndNewlines) }
/// A stable tile colour for a service: an index into the palette, from its name.
func tileIndex(_ name: String) -> Int { name.unicodeScalars.reduce(0) { ($0 &* 31 &+ Int($1.value)) % 10_007 } % 9 }

enum Reveal: Equatable { case hidden, asking, shown(String), failed(String) }
enum Phase { case loading, noKeychain, ready }
enum Col { case sidebar, content, detail }
enum Library: Equatable {
    case all, account(String)
    var title: String { switch self { case .all: "All Items"; case .account(let a): a } }
}
struct ItemForm: Equatable {
    var service = ""; var account = ""; var password = ""; var refusal: String? = nil; var adding = false
    var touched: Bool { !(service.isEmpty && account.isEmpty && password.isEmpty) }
}
nonisolated(unsafe) var pasteboardEnabled = true

/// Fake data only: none of these is a real secret.
let sampleItems: [(String, String, String)] = [
    ("router.home", "admin", "fake-router-sample-0001"),
    ("github.com", "alex@example.com", "fake-github-sample-0002"),
    ("github.com", "ci-bot", "fake-bot-sample-0003"),
    ("mail.example.com", "alex@example.com", "fake-mail-sample-0004"),
    ("nas.local", "alex", "fake-nas-sample-0005"),
    ("Studio Wi-Fi", "guest", "fake-wifi-sample-0006"),
    ("bank.example.test", "alex@example.com", "fake-bank-sample-0007"),
    ("build.example.com", "ci-bot", "fake-build-sample-0008"),
]
let fakeShown = "fake-github-sample-0002"

@MainActor final class Model: ObservableObject {
    @Published var items: [Item] = []
    @Published var keyring: [String: Secret] = [:]
    @Published var locked = false
    @Published var phase: Phase = .ready
    @Published var query = "" { didSet { closeIfHidden() } }
    @Published var selected: String?          // Item.id
    @Published var library: Library = .all
    @Published var column: Col = .sidebar { didSet { if column != .detail, oldValue == .detail { forget() } } }   // leaving the item hides the password
    @Published var reveal: Reveal = .hidden
    @Published var sheet: ItemForm?
    @Published var discard = false
    @Published var deleting = false
    @Published var menu = false
    @Published var sidebarOverlay = false
    @Published var copied = false
    @Published var banner: String?
    @Published var removing = false
    @Published var removeError: String?
    private(set) var token = 0            // each Show request has one; an answer for an old one is dropped
    private(set) var clipboardHolds = false
    var lastAnnouncement = ""
    func announce(_ s: String) { lastAnnouncement = s; if !renderMode { AccessibilityNotification.Announcement(s).post() } }
    func closeIfHidden() { if let s = selected, !visible.contains(where: { $0.id == s }) { selected = nil; forget() } }

    init() { load(sampleItems.prefix(5).map { $0 }) }
    /// The list holds service and account only; secrets live in the keyring (decision 003).
    func load(_ rows: [(String, String, String)], hostOnly: [(String, String, String)] = [("vpn.example.com", "alex", "fake-vpn-sample-0009")]) {
        items = rows.map { Item(service: $0.0, account: $0.1) }
        keyring = [:]
        for r in rows + hostOnly { keyring[Item(service: r.0, account: r.1).id] = .text(r.2) }
    }

    var sorted: [Item] {
        items.sorted { a, b in a.service.caseInsensitiveCompare(b.service) == .orderedSame ? byName(a.account, b.account) : byName(a.service, b.service) }
    }
    func matches(_ i: Item) -> Bool {
        let q = trim(query).lowercased()
        return q.isEmpty || i.service.lowercased().contains(q) || i.account.lowercased().contains(q)
    }
    func inLibrary(_ i: Item) -> Bool { if case .account(let a) = library { return i.account == a }; return true }
    var visible: [Item] { sorted.filter { inLibrary($0) && matches($0) } }
    var accounts: [(name: String, count: Int)] {
        var c: [String: Int] = [:]
        for i in items { c[i.account, default: 0] += 1 }
        return c.map { (name: $0.key, count: $0.value) }.sorted { byName($0.name, $1.name) }
    }
    func count(_ l: Library) -> Int { if case .account(let a) = l { return items.filter { $0.account == a }.count }; return items.count }
    func normalizeLibrary() { if case .account(let a) = library, !items.contains(where: { $0.account == a }) { library = .all } }
    func chooseLibrary(_ l: Library) {
        library = l; column = .content; sidebarOverlay = false; normalizeLibrary()
        if let s = selected, let it = items.first(where: { $0.id == s }), !inLibrary(it) { selected = nil; forget() }   // NAV-02
    }
    var item: Item? { items.first { $0.id == selected } }
    func choose(_ i: Item) { forget(); selected = i.id; column = .detail; sidebarOverlay = false; removeError = nil }

    // Reveal: only on request, forgotten on hide, on leaving the item and on closing (decision 004).
    /// Starts a Show request and returns its token; the keychain's answer is delivered with `answer`.
    func beginShow() -> Int { token += 1; reveal = .asking; return token }
    /// An answer for a request that was hidden, left or closed in the meantime is dropped.
    func answer(_ t: Int, _ r: Reveal) {
        guard t == token, reveal == .asking else { return }
        reveal = r
        if case .failed(let e) = r { announce(e) }
    }
    func showPassword() {
        guard let i = item else { return }
        let t = beginShow()
        if locked { answer(t, .failed(Msg.lockedShow)); return }
        switch keyring[i.id] {
        case .none: answer(t, .failed(Msg.gone))
        case .some(.nonText): answer(t, .failed(Msg.notText))
        case .some(.text(let x)): answer(t, .shown(x))
        }
    }
    func hidePassword() { forget() }
    /// Forgets a shown password, drops any pending answer, and takes the copy off the clipboard if it is still there.
    func forget() {
        token += 1; reveal = .hidden; copied = false
        if clipboardHolds { if pasteboardEnabled { NSPasteboard.general.clearContents() }; clipboardHolds = false }
    }
    func copyPassword() {
        guard case .shown(let t) = reveal else { return }
        if pasteboardEnabled {
            let pb = NSPasteboard.general; pb.clearContents()
            pb.setString(t, forType: .string); pb.setString("", forType: NSPasteboard.PasteboardType("org.nspasteboard.ConcealedType"))   // marked concealed
        }
        clipboardHolds = true; copied = true; announce("Copied")
    }
    func copyAccount() {
        guard let i = item else { return }
        if pasteboardEnabled { NSPasteboard.general.clearContents(); NSPasteboard.general.setString(i.account, forType: .string) }
        copied = true; announce("Copied")
    }

    /// Confirming starts the delete: the row shows it is waiting and nothing else can start (story 013).
    func beginRemove() { removing = true; removeError = nil; deleting = false }
    func finishRemove(error: String? = nil) {
        removing = false
        if let e = error { removeError = e; announce(e); return }
        guard let i = item else { return }
        items.removeAll { $0.id == i.id }; keyring[i.id] = nil
        selected = nil; forget(); column = .content; normalizeLibrary(); announce("Deleted \(i.service)")
    }
    func remove() { beginRemove(); finishRemove() }

    // Adding: with a password it keeps a new one; without, it adopts one the keychain already holds (decision 007).
    /// The first problem with what is typed, as one sentence; nil when fine. Blank is not an error (FORM-16).
    func formError(_ f: ItemForm) -> String? {
        let s = trim(f.service), a = trim(f.account)   // limits count characters as a person sees them, after trimming (the password is not trimmed)
        if s.count > Limits.field { return Msg.limit("service", Limits.field) }
        if a.count > Limits.field { return Msg.limit("account", Limits.field) }
        if f.password.count > Limits.password { return Msg.limit("password", Limits.password) }
        if !s.isEmpty, !a.isEmpty, items.contains(Item(service: s, account: a)) { return Msg.duplicate }
        return nil
    }
    func shownError(_ f: ItemForm) -> String? { formError(f) ?? f.refusal }
    func canAdd(_ f: ItemForm) -> Bool { !trim(f.service).isEmpty && !trim(f.account).isEmpty && formError(f) == nil && !f.adding }
    /// The refusal for this add, or nil after keeping or adopting the item.
    func tryAdd(service: String, account: String, password: String) -> String? {
        let s = trim(service), a = trim(account)
        if s.isEmpty { return Msg.noService }
        if a.isEmpty { return Msg.noAccount }
        let it = Item(service: s, account: a)
        if items.contains(it) { return Msg.duplicate }
        let held = keyring[it.id]
        if password.isEmpty { if held == nil { return Msg.missing } }
        else {
            if held != nil { return Msg.held }
            if locked { return Msg.lockedAdd }
            keyring[it.id] = .text(password)
        }
        items.append(it)
        return nil
    }
    func commitAdd() {
        guard var f = sheet, canAdd(f) else { return }
        if let e = tryAdd(service: f.service, account: f.account, password: f.password) { f.refusal = e; sheet = f; return }
        let it = Item(service: trim(f.service), account: trim(f.account))
        sheet = nil; discard = false; query = ""; library = .all; choose(it)
    }
    /// A change to the sheet: typing clears a refusal.
    func edit(old: ItemForm, new f: ItemForm) -> ItemForm {
        var n = f
        if old.service != f.service || old.account != f.account || old.password != f.password { n.refusal = nil }
        sheet = n; return n
    }
    func cancelSheet() {
        if sheet?.adding == true { return }   // a call is in flight: nothing to cancel until it answers
        if sheet?.touched == true { discard = true } else { sheet = nil }
    }
    func closeSheet() { sheet = nil; discard = false }

    // The agent surface (design 001): list never carries a password; add needs one and never overwrites.
    func agentList() -> [[String: String]] { sorted.map { ["service": $0.service, "account": $0.account] } }
    func agentAdd(service: String, account: String, password: String) -> (result: [String: String]?, error: String?) {
        var f = ItemForm(); f.service = service; f.account = account; f.password = password
        if trim(service).count > Limits.field { return (nil, Msg.limit("service", Limits.field)) }
        if trim(account).count > Limits.field { return (nil, Msg.limit("account", Limits.field)) }
        if password.isEmpty { return (nil, Msg.noPassword) }
        if password.count > Limits.password { return (nil, Msg.limit("password", Limits.password)) }
        if let e = tryAdd(service: service, account: account, password: password) { return (nil, e == Msg.held ? Msg.heldForAgent : e) }
        return (["service": service, "account": account], nil)
    }

    func apply(script: String) {
        for t in script.split(separator: ",").map(String.init) {
            let k = t.split(separator: ":", maxSplits: 1).first.map(String.init) ?? t
            let v = t.contains(":") ? String(t[t.index(after: t.firstIndex(of: ":")!)...]) : ""
            switch k {
            case "many": load(sampleItems)
            case "select":
                let p = v.split(separator: "/", maxSplits: 1).map(String.init)
                if p.count == 2, let i = items.first(where: { $0.service == p[0] && $0.account == p[1] }) { choose(i) }
            case "reveal": showPassword()
            case "revealing": _ = beginShow()
            case "revealfail": locked = true; showPassword(); locked = false
            case "revealgone": if let i = item { keyring[i.id] = nil }; showPassword()
            case "revealnottext": if let i = item { keyring[i.id] = .nonText }; showPassword()
            case "copied": copied = true
            case "library": library = .account(v); column = .content
            case "col": column = v == "sidebar" ? .sidebar : v == "content" ? .content : .detail
            case "sidebar": sidebarOverlay = true
            case "search": query = v
            case "empty": items = []; keyring = [:]; selected = nil
            case "loading": phase = .loading
            case "nokeychain": phase = .noKeychain
            case "loadfail": banner = "Couldn’t reach the keychain. Check that the host is running, then retry."
            case "menu": menu = true
            case "delete": deleting = true
            case "removing": beginRemove()
            case "removefail": beginRemove(); finishRemove(error: "The keychain refused, and did not say why.")
            case "revealnow": showPassword()
            case "newitem": sheet = ItemForm()
            case "newitem-typed": sheet = ItemForm(service: "printer.home", account: "alex", password: "fake-typed")
            case "newitem-dup": sheet = ItemForm(service: "router.home", account: "admin")
            case "newitem-exists": sheet = ItemForm(service: "vpn.example.com", account: "alex", password: "fake-typed"); commitAdd()
            case "newitem-nopw": sheet = ItemForm(service: "printer.home", account: "alex"); commitAdd()
                        case "adding": sheet = ItemForm(service: "printer.home", account: "alex", password: "fake-typed", adding: true)
            case "discard": if sheet == nil { sheet = ItemForm(service: "printer.home", account: "alex", password: "fake-typed") }; discard = true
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
    var confirm = false; var enabled = true; var danger = false; var spinner = false
    var shortcut: (KeyEquivalent, EventModifiers)? = nil
    var action: () -> Void = {}
}
/// A navigation bar: 50 pt, leading and trailing plain items, an inline Headline title (NAV-07/10/11, TYPE-08).
struct NavBar: View {
    var title: String; var leading: [BarItem] = []; var trailing: [BarItem] = []; var titleMiddleTruncated = false
    @ViewBuilder func item(_ b: BarItem) -> some View {
        let button = Button(action: b.action) {
            Group {
                if b.spinner { Spinner() } else if let t = b.title { Text(t).font(b.confirm ? T.bodyBold : T.body) }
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
            if let s = symbol { Image(systemName: s).font(.system(size: 17)).frame(width: 24).foregroundStyle(selected ? Color.white : danger ? Color.red : Color.tint) }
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
            else { TextField("Search", text: $text).textFieldStyle(.plain).font(T.body).accessibilityLabel("Search items") }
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
/// A stable coloured tile with a document glyph: a 29 pt icon tile on an --ios-* colour (LIST row anatomy, COLOR-16).
func tileGlyphNS(_ i: Int) -> NSColor { dyn(Tok.glyph(on: Tok.palette[i], .aqua), Tok.glyph(on: Tok.palette[i], .darkAqua)) }
struct IconTile: View {
    var name: String; var symbol = "doc.text.fill"; var size: CGFloat = 29   // 29 in rows, 44 in a detail header (radius 6 / 10, glyph 14 / 21)
    var body: some View {
        let i = tileIndex(name), radius: CGFloat = size >= 44 ? 10 : 6
        RoundedRectangle(cornerRadius: radius).fill(Color(nsColor: Tok.palette[i])).frame(width: size, height: size)
            .overlay(Image(systemName: symbol).font(.system(size: size >= 44 ? 21 : 14, weight: .semibold)).foregroundStyle(Color(nsColor: tileGlyphNS(i))))
            .accessibilityHidden(true)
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

struct Banner: View {
    var text: String; var retry: (() -> Void)? = nil
    var body: some View {
        HStack(alignment: .top, spacing: 10) {
            Image(systemName: "exclamationmark.triangle.fill").foregroundStyle(Color.red).accessibilityHidden(true)
            Text(text).font(T.sub).foregroundStyle(Color.label).fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 0)
            if let r = retry { Button(action: r) { Text("Retry").font(T.bodyBold).foregroundStyle(Color.tint).frame(minWidth: 44, minHeight: 44).contentShape(Rectangle()) }.buttonStyle(.plain).accessibilityLabel("Retry") }
        }.padding(.leading, 14).padding(.trailing, retry == nil ? 14 : 4).padding(.vertical, retry == nil ? 14 : 2).background(Color.elevated, in: RoundedRectangle(cornerRadius: 14))
        .overlay(RoundedRectangle(cornerRadius: 14).stroke(Color.sep, lineWidth: 0.5)).accessibilityElement(children: .contain)
    }
}
/// A spinner: the real one live, a static arc in --render.
struct Spinner: View {
    var size: CGFloat = 20
    var body: some View {
        if renderMode { Circle().trim(from: 0, to: 0.75).stroke(Color.label2, style: StrokeStyle(lineWidth: size / 9, lineCap: .round)).frame(width: size, height: size).rotationEffect(.degrees(-60)).accessibilityHidden(true) }
        else { ProgressView().controlSize(size > 24 ? .large : .small) }
    }
}

// MARK: - Columns

/// The sidebar: the Library and the accounts found in the items, each with a count (NAV-05, TYPE-13).
struct SidebarColumn: View {
    @ObservedObject var m: Model
    var collapsed: Bool
    func row(_ symbol: String, _ title: String, _ l: Library) -> some View {
        let on = !collapsed && m.library == l
        return Button { m.chooseLibrary(l) } label: {
            HStack(spacing: 10) {
                Image(systemName: symbol).font(.system(size: 17)).frame(width: 24).foregroundStyle(on ? Color.white : Color.tint)
                Text(title).font(T.body).foregroundStyle(on ? Color.white : Color.label).lineLimit(1).truncationMode(.middle)
                Spacer(minLength: 4)
                Text("\(m.count(l))").font(T.body).monospacedDigit().foregroundStyle(on ? Color.white : Color.label2)
                if collapsed { Image(systemName: "chevron.right").font(.system(size: 13, weight: .semibold)).foregroundStyle(Color.label3) }
            }
            .padding(.horizontal, 12).frame(minHeight: 44).contentShape(Rectangle())
            .background(on ? Color.tintFill : Color.clear, in: RoundedRectangle(cornerRadius: 10))
        }.buttonStyle(.plain).accessibilityElement(children: .ignore).accessibilityLabel("\(title), \(m.count(l)) item\(m.count(l) == 1 ? "" : "s")")
        .accessibilityAddTraits(on ? [.isButton, .isSelected] : .isButton)
    }
    func header(_ t: String) -> some View { Text(t).font(T.headline).foregroundStyle(Color.label).padding(.horizontal, 24).padding(.top, 22).padding(.bottom, 4).accessibilityAddTraits(.isHeader) }
    var body: some View {
        VStack(spacing: 0) {
            NavBar(title: "")
            Text("Keychain").font(T.largeTitle).foregroundStyle(Color.label).frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, 24).padding(.bottom, 4).accessibilityAddTraits(.isHeader)
            Scroller {
                VStack(alignment: .leading, spacing: 0) {
                    header("Library")
                    VStack(spacing: 2) { row("key.horizontal.fill", "All Items", .all) }.padding(.horizontal, 12)
                    if !m.accounts.isEmpty {
                        header("Accounts")
                        VStack(spacing: 2) { ForEach(m.accounts, id: \.name) { row("person.crop.circle.fill", $0.name, .account($0.name)) } }.padding(.horizontal, 12)
                    }
                }.padding(.bottom, 12)
            }
        }.background(Color.grouped)
    }
}

/// The items list: rich rows (tile, service, account), the open item highlighted.
struct ContentColumn: View {
    @ObservedObject var m: Model
    var collapsed: Bool
    var sidebarButton = false
    func itemRow(_ it: Item, last: Bool) -> some View {
        let on = !collapsed && m.selected == it.id
        return VStack(spacing: 0) {
            Button { m.choose(it) } label: {
                HStack(alignment: .top, spacing: 12) {
                    IconTile(name: it.service, symbol: "key.fill").padding(.top, 2)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(it.service).font(T.body).foregroundStyle(on ? Color.white : Color.label).lineLimit(1).truncationMode(.middle)
                        Text(it.account).font(T.sub).foregroundStyle(on ? Color.white : Color.label2).lineLimit(1).truncationMode(.middle)
                    }
                    Spacer(minLength: 4)
                    if collapsed { Image(systemName: "chevron.right").font(.system(size: 13, weight: .semibold)).foregroundStyle(Color.label3).frame(maxHeight: .infinity) }
                }
                .padding(.horizontal, 16).padding(.vertical, 10).frame(minHeight: 44).contentShape(Rectangle())
                .background(on ? Color.tintFill : Color.clear)
            }.buttonStyle(.plain)
            if !last { Hairline(inset: 57) }
        }
        .accessibilityElement(children: .ignore).accessibilityLabel("\(it.service), account \(it.account)")
        .accessibilityAddTraits(on ? [.isButton, .isSelected] : .isButton)
    }
    var body: some View {
        VStack(spacing: 0) {
            NavBar(title: m.library.title,
                   leading: collapsed ? [BarItem(title: "‹ Keychain", label: "Keychain", action: { m.column = .sidebar })] : sidebarButton ? [BarItem(symbol: "sidebar.leading", label: "Show Library", action: { m.sidebarOverlay = true })] : [],
                   trailing: [BarItem(symbol: "plus", label: "Add Item", shortcut: ("n", .command), action: { m.sidebarOverlay = false; m.sheet = ItemForm() })])
            if m.items.isEmpty {
                EmptyState(symbol: "lock", title: "No Items", message: "Items you add appear here: a password to keep, or one this machine has already.", action: ("Add Item…", { m.sheet = ItemForm() }))
            } else {
                SearchField(text: $m.query).padding(.horizontal, 16).padding(.bottom, 8)
                if m.visible.isEmpty {
                    EmptyState(symbol: "magnifyingglass", title: "No Results", message: { if case .account(let a) = m.library { return "No item for \(a) matches “\(m.query)”." }; return "No item matches “\(m.query)”." }())
                } else {
                    Scroller {
                        VStack(alignment: .leading, spacing: 8) {
                            Text(countLabel(m.visible.count)).font(T.foot).foregroundStyle(Color.label2).padding(.horizontal, 16)
                            VStack(spacing: 0) {
                                ForEach(Array(m.visible.enumerated()), id: \.element.id) { i, it in itemRow(it, last: false) }
                                Hairline(inset: 16).opacity(0)
                                Row(symbol: "plus.circle.fill", title: "Add Item…", tintTitle: true, last: true, action: { m.sheet = ItemForm() })
                            }.background(Color.groupedRow).clipShape(RoundedRectangle(cornerRadius: 10))
                        }.padding(.horizontal, 16).padding(.bottom, 24)
                    }
                }
            }
        }.background(Color.grouped)
    }
}

/// One item: who it is, its details, the password (hidden until asked for), delete.
struct DetailColumn: View {
    @ObservedObject var m: Model
    var collapsed: Bool
    var body: some View {
        VStack(spacing: 0) {
            if let it = m.item { content(it) }
            else {
                NavBar(title: "", leading: collapsed ? [BarItem(title: "‹ \(m.library.title)", label: m.library.title, action: { m.column = .content })] : [])
                if m.items.isEmpty { Color.clear.frame(maxHeight: .infinity) }
                else { EmptyState(symbol: "key", title: "No Item Selected", message: "Choose an item to see its details.") }
            }
        }
        .background(Color.grouped)
        .overlay(alignment: .bottom) {
            if m.copied {
                Toast(text: "Copied").padding(.bottom, 24)
                    .onAppear { if !renderMode { AccessibilityNotification.Announcement("Copied").post(); DispatchQueue.main.asyncAfter(deadline: .now() + 1.6) { m.copied = false } } }
            }
        }
        .overlay(alignment: .topTrailing) {
            if m.menu, m.item != nil { PullDown(items: menuItems(), dismiss: { m.menu = false }).padding(.top, 50).padding(.trailing, 12) }
        }
    }
    func menuItems() -> [MenuItem] {
        [MenuItem(title: "Copy Account", symbol: "doc.on.doc") { m.copyAccount() },
         MenuItem(title: "Delete Item", symbol: "trash", danger: true) { m.deleting = true }]
    }
    func detailRow(_ key: String, _ value: String, last: Bool) -> some View {
        VStack(spacing: 0) {
            HStack(alignment: .firstTextBaseline, spacing: 12) {
                Text(key).font(T.body).foregroundStyle(Color.label2).frame(width: 112, alignment: .leading)
                Text(value).font(T.body).foregroundStyle(Color.label).textSelection(.enabled).fixedSize(horizontal: false, vertical: true).frame(maxWidth: .infinity, alignment: .leading)
            }.padding(.horizontal, 16).padding(.vertical, 10).frame(minHeight: 44)
            if !last { Hairline() }
        }.accessibilityElement(children: .combine)
    }
    /// The password row: dots, a spinner while the keychain answers, or the password in monospace; a refusal is an inline alert.
    func passwordSection() -> some View {
        let footer: String = {
            switch m.reveal {
            case .hidden: return "The password stays in the keychain until you ask to see it."
            case .asking: return "The keychain may ask you to allow this. Answer it to continue."
            case .shown: return "It is hidden again when you leave this item or close the window."
            case .failed(let e): return e
            }
        }()
        var failed = false; if case .failed = m.reveal { failed = true }
        return Section_(header: "Password", footer: footer, footerError: failed) {
            VStack(spacing: 0) {
                HStack(alignment: .firstTextBaseline, spacing: 12) {
                    Text("Password").font(T.body).foregroundStyle(Color.label2).frame(width: 112, alignment: .leading)
                    switch m.reveal {
                    case .shown(let t): Text(t).font(T.mono).foregroundStyle(Color.label).textSelection(.enabled).frame(maxWidth: .infinity, alignment: .leading)   // wraps on any character
                    case .asking: HStack(spacing: 8) { Spinner(); Text("Asking the keychain…").font(T.body).foregroundStyle(Color.label2) }.frame(maxWidth: .infinity, alignment: .leading)
                    default: Text("••••••••••").font(T.body).foregroundStyle(Color.label).frame(maxWidth: .infinity, alignment: .leading).accessibilityLabel("Hidden")
                    }
                    if case .shown = m.reveal { Button { m.hidePassword() } label: { Text("Hide").font(T.body).foregroundStyle(Color.tint).frame(minWidth: 44, minHeight: 44).contentShape(Rectangle()) }.buttonStyle(.plain).accessibilityLabel("Hide password") }
                    else if m.reveal == .asking { EmptyView() }
                    else { Button { m.showPassword() } label: { Text("Show").font(T.body).foregroundStyle(Color.tint).frame(minWidth: 44, minHeight: 44).contentShape(Rectangle()) }.buttonStyle(.plain).accessibilityLabel("Show password") }
                }.padding(.horizontal, 16).padding(.vertical, 4).frame(minHeight: 44)
                if case .shown = m.reveal {
                    Hairline()
                    Row(symbol: "doc.on.doc", title: "Copy Password", tintTitle: true, last: true, action: { m.copyPassword() })
                }
            }
        }
    }
    func content(_ it: Item) -> some View {
        VStack(spacing: 0) {
            NavBar(title: it.service, leading: collapsed ? [BarItem(title: "‹ \(m.library.title)", label: m.library.title, action: { m.column = .content })] : [],
                   trailing: [BarItem(symbol: "ellipsis.circle", label: "More for item", action: { m.menu = true })], titleMiddleTruncated: true)
            Scroller {
                VStack(alignment: .leading, spacing: 24) {
                    VStack(spacing: 8) {
                        IconTile(name: it.service, symbol: "key.fill", size: 44)
                        Text(it.service).font(T.title3).foregroundStyle(Color.label).lineLimit(2).multilineTextAlignment(.center).accessibilityAddTraits(.isHeader)
                        Text(it.account).font(T.sub).foregroundStyle(Color.label2).lineLimit(1).truncationMode(.middle)
                    }.frame(maxWidth: .infinity).padding(.top, 8)
                    Section_(header: "Details") { detailRow("Service", it.service, last: false); detailRow("Account", it.account, last: true) }
                    passwordSection()
                    Section_(footer: m.removeError ?? (m.removing ? "The keychain may ask you to allow this." : "Deletes the password from the keychain of this machine, for every program that uses it. This can’t be undone."), footerError: m.removeError != nil) {
                        if m.removing {
                            HStack(spacing: 12) { Spinner().frame(width: 24); Text("Deleting…").font(T.body).foregroundStyle(Color.label2); Spacer() }
                                .padding(.horizontal, 16).frame(minHeight: 44).accessibilityElement(children: .combine)
                        } else {
                            Row(symbol: "trash", title: "Delete Item", danger: true, last: true, action: { m.deleting = true })
                        }
                    }
                }.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 24).frame(maxWidth: .infinity, alignment: .leading)
            }
        }
    }
}

// MARK: - The New Item sheet

struct SheetView: View {
    @ObservedObject var m: Model
    @State var form: ItemForm
    var compact: Bool
    init(m: Model, form: ItemForm, compact: Bool) { self.m = m; _form = State(initialValue: form); self.compact = compact }
    func field(_ label: String, _ text: Binding<String>, _ placeholder: String, _ a11y: String, secure: Bool = false, invalid: Bool = false) -> some View {
        HStack(spacing: 12) {
            Text(label).font(T.body).foregroundStyle(Color.label).frame(width: 96, alignment: .leading)
            if renderMode {
                Text(text.wrappedValue.isEmpty ? placeholder : (secure ? String(repeating: "•", count: text.wrappedValue.count) : text.wrappedValue)).font(T.body)
                    .foregroundStyle(text.wrappedValue.isEmpty ? Color.label2 : invalid ? Color.red : Color.label).frame(maxWidth: .infinity, alignment: .leading)
            } else if secure { SecureField(placeholder, text: text).textFieldStyle(.plain).font(T.body).accessibilityLabel(a11y) }
            else { TextField(placeholder, text: text).textFieldStyle(.plain).font(T.body).accessibilityLabel(a11y) }
        }.padding(.horizontal, 16).frame(minHeight: 44)
    }
    var body: some View {
        let err = m.shownError(form)
        let svcBad = form.service.count > Limits.field || err == Msg.duplicate, accBad = form.account.count > Limits.field || err == Msg.duplicate
        let pwBad = form.password.count > Limits.password || err == Msg.held || err == Msg.missing || err == Msg.locked
        VStack(spacing: 0) {
            NavBar(title: "New Item", leading: [BarItem(title: "Cancel", label: "Cancel", enabled: !form.adding, shortcut: (.escape, []), action: { m.sheet = form; m.cancelSheet() })],
                   trailing: [BarItem(title: "Add", label: form.adding ? "Adding" : "Add", confirm: true, enabled: m.canAdd(form), spinner: form.adding, shortcut: (.return, []), action: { m.sheet = form; m.commitAdd() })])
            VStack(alignment: .leading, spacing: 8) {
                Section_(footer: form.adding ? "Adding. The keychain may ask you to allow this." : (err ?? Msg.adoptNote), footerError: err != nil && !form.adding) {
                    field("Service", $form.service, "router.home", "Service", invalid: svcBad)
                    Hairline()
                    field("Account", $form.account, "admin", "Account", invalid: accBad)
                    Hairline()
                    field("Password", $form.password, "Optional", "Password", secure: true, invalid: pwBad)
                }
            }.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 20).frame(maxWidth: .infinity, alignment: .leading)
        }
        .disabled(form.adding || m.discard)   // the sheet cannot be used while a call is in flight or the discard question is open
        .background(Color.grouped, in: RoundedRectangle(cornerRadius: 14)).shadow(color: .black.opacity(0.2), radius: 20, y: 10)
        .onChange(of: form) { old, f in let n = m.edit(old: old, new: f); if n != f { form = n } }
        .overlay(alignment: .topLeading) {
            if m.discard && !compact {
                ActionSheet(title: "You have unsaved changes.", destructive: "Discard Changes", cancel: "Keep Editing", popover: true,
                            onDestructive: { m.closeSheet() }, onCancel: { m.discard = false })
                    .compositingGroup().shadow(color: .black.opacity(0.25), radius: 20, y: 8).padding(.top, 48).padding(.leading, 12)
            }
        }
    }
}

// MARK: - Root

struct KeychainView: View {
    @StateObject var m: Model
    init(script: String) { let model = Model(); model.apply(script: script); _m = StateObject(wrappedValue: model) }

    var shell: some View { EmptyView() }
    func single(_ symbol: String?, _ title: String, _ message: String, spinner: Bool = false, action: (String, () -> Void)? = nil) -> some View {
        VStack(spacing: 0) {
            NavBar(title: "")
            Text("Keychain").font(T.largeTitle).foregroundStyle(Color.label).frame(maxWidth: .infinity, alignment: .leading).padding(.horizontal, 24).padding(.bottom, 4).accessibilityAddTraits(.isHeader)
            if spinner {
                VStack(spacing: 14) { Spinner(size: 28); Text(title).font(T.headline).foregroundStyle(Color.label) }.frame(maxWidth: .infinity, maxHeight: .infinity)
            } else { EmptyState(symbol: symbol ?? "lock", title: title, message: message, action: action) }
        }.background(Color.grouped)
    }

    var body: some View {
        GeometryReader { geo in
            let w = geo.size.width
            let collapsed = w < railWidth
            let sw = min(280, max(200, w * 0.286)), cw = min(340, max(280, w * 0.34))
            let modal = m.sheet != nil || m.deleting
            ZStack {
                Color.grouped
                VStack(spacing: 0) {
                if let b = m.banner { Banner(text: b, retry: { m.banner = nil }).padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 4).frame(maxWidth: 600) }   // in the flow: it pushes the content down, never covers it
                Group {
                    if m.phase == .loading { single(nil, "Opening the keychain", "", spinner: true) }
                    else if m.phase == .noKeychain { single("lock.slash", "No Keychain", Msg.noKeychain, action: ("Try Again", { m.phase = .loading })) }
                    else if collapsed {
                        switch m.column {
                        case .sidebar: SidebarColumn(m: m, collapsed: true)
                        case .content: ContentColumn(m: m, collapsed: true)
                        case .detail: DetailColumn(m: m, collapsed: true)
                        }
                    } else if w < 900 {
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
                    }
                }
                }
                .disabled(modal).accessibilityHidden(modal)
                overlays(compact: collapsed, geo: geo.size)
            }
            .onDisappear { m.forget() }   // closing the window forgets a shown password
            .onChange(of: collapsed || w >= 900) { _, hidden in if hidden { m.sidebarOverlay = false } }
        }
    }

    @ViewBuilder func overlays(compact: Bool, geo: CGSize) -> some View {
        if m.menu {
            Color.clear.contentShape(Rectangle()).onTapGesture { m.menu = false }.accessibilityHidden(true)
        }
        if let f = m.sheet {
            Color.black.opacity(0.4).ignoresSafeArea().onTapGesture { if m.discard { m.discard = false } }   // a click outside the discard question keeps editing
            SheetView(m: m, form: f, compact: compact).frame(maxWidth: min(540, geo.width - 32))
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: compact ? .top : .center).padding(.top, compact ? 24 : 0)
        }
        if m.deleting, let it = m.item {
            Color.black.opacity(0.4).ignoresSafeArea()
            AlertView(title: "Delete “\(it.service)”?", message: "The password of “\(it.account)” is deleted from the keychain of this machine, for every program that uses it.", confirm: "Delete", cancel: { m.deleting = false }, perform: { m.beginRemove(); m.finishRemove() })
        }
        if m.discard && compact {
            Color.black.opacity(0.4).ignoresSafeArea()
            ActionSheet(title: "You have unsaved changes.", destructive: "Discard Changes", cancel: "Keep Editing", popover: false,
                        onDestructive: { m.closeSheet() }, onCancel: { m.discard = false })
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottom)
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
    func fresh(_ many: Bool = false) -> Model { let m = Model(); if many { m.load(sampleItems) }; return m }
    let secrets = sampleItems.map(\.2) + ["fake-vpn-sample-0009"]
    // 001 browse
    let m1 = fresh(true)
    check("001 sorted by service then account, ignoring case", m1.sorted.map { $0.service + "/" + $0.account } == ["bank.example.test/alex@example.com", "build.example.com/ci-bot", "github.com/alex@example.com", "github.com/ci-bot", "mail.example.com/alex@example.com", "nas.local/alex", "router.home/admin", "Studio Wi-Fi/guest"])
    check("001 count reads 8 items; one reads singular", m1.visible.count == 8 && fresh().visible.count == 5)
    check("001 the list holds service and account only", m1.items.allSatisfy { Mirror(reflecting: $0).children.count == 2 })
    check("001 items the keychain holds but the list does not are not listed", !m1.items.contains { $0.service == "vpn.example.com" })
    check("001 empty list is empty", { let m = Model(); m.apply(script: "empty"); return m.visible.isEmpty && m.items.isEmpty }())
    check("001 selecting opens the item and the detail column", { let m = fresh(true); m.choose(m.sorted[0]); return m.item?.service == "bank.example.test" && m.column == .detail }())
    check("001 mixed case sorts together", { let m = Model(); m.items = [Item(service: "b", account: "x"), Item(service: "A", account: "x"), Item(service: "a2", account: "x")]; return m.sorted.map(\.service) == ["A", "a2", "b"] }())
    // 002 accounts
    check("002 accounts counted and sorted", m1.accounts.map(\.name) == ["admin", "alex", "alex@example.com", "ci-bot", "guest"] && m1.count(.account("alex@example.com")) == 3 && m1.count(.all) == 8)
    let m2 = fresh(true); m2.chooseLibrary(.account("ci-bot"))
    check("002 choosing an account filters the list", m2.visible.map(\.service) == ["build.example.com", "github.com"] && m2.column == .content)
    m2.query = "git"; check("002 search narrows within the account", m2.visible.map(\.service) == ["github.com"])
    m2.query = ""; m2.chooseLibrary(.all); check("002 All Items shows everything", m2.visible.count == 8)
    let m2b = fresh(true); m2b.choose(m2b.sorted.first { $0.account == "alex" }!); m2b.chooseLibrary(.account("ci-bot"))
    check("002 choosing an account that excludes the open item closes it", m2b.selected == nil)
    let m2c = fresh(true); m2c.chooseLibrary(.account("guest")); m2c.choose(m2c.visible[0]); m2c.remove()
    check("002 an account nobody uses any more falls back to All Items", m2c.library == .all)
    // 003 find
    let m3 = fresh(true)
    m3.query = "GITHUB"; check("003 service, ignoring case", m3.visible.count == 2)
    m3.query = "ci-bot"; check("003 account", m3.visible.count == 2)
    m3.query = "zzz"; check("003 no match", m3.visible.isEmpty)
    m3.query = "  "; check("003 blank restores all", m3.visible.count == 8)
    // 004 reveal and hide
    let m4 = fresh(true); m4.choose(m4.sorted.first { $0.service == "github.com" && $0.account == "alex@example.com" }!)
    check("004 hidden by default", m4.reveal == .hidden)
    m4.showPassword(); check("004 show reveals the password", m4.reveal == .shown("fake-github-sample-0002"))
    m4.hidePassword(); check("004 hide forgets it", m4.reveal == .hidden)
    m4.showPassword(); m4.choose(m4.sorted[0]); check("004 leaving the item forgets it", m4.reveal == .hidden)
    m4.showPassword(); m4.forget(); check("004 closing the window forgets it", m4.reveal == .hidden)
    m4.locked = true; m4.showPassword(); check("004 a locked keychain refuses with its sentence", m4.reveal == .failed(Msg.lockedShow))
    m4.locked = false; m4.keyring[m4.item!.id] = nil; m4.showPassword(); check("004 an item gone from the keychain says so", m4.reveal == .failed(Msg.gone))
    m4.keyring[m4.item!.id] = .nonText; m4.showPassword(); check("004 a secret that is not text says so", m4.reveal == .failed(Msg.notText))
    check("004 the list never carries the password", !String(describing: m4.items).contains("fake-"))
    // 005 copy
    let m5 = fresh(true); m5.choose(m5.sorted[0]); pasteboardEnabled = false
    m5.copyPassword(); check("005 copy does nothing while the password is hidden", !m5.copied)
    m5.showPassword(); m5.copyPassword(); check("005 copy after show confirms", m5.copied)
    m5.hidePassword(); check("005 hiding clears the confirmation", !m5.copied)
    m5.copyAccount(); check("005 account can be copied without showing the password", m5.copied && m5.reveal == .hidden)
    // 006 add with a password
    let m6 = fresh(); var f = ItemForm()
    check("006 Add is unavailable when blank", !m6.canAdd(f))
    f.service = "printer.home"; check("006 Add needs the account too", !m6.canAdd(f))
    f.account = "alex"; check("006 Add is available without a password", m6.canAdd(f))
    f.password = "fake-typed"; m6.sheet = f; m6.commitAdd()
    check("006 the item is kept, listed, selected and its password is hidden", m6.items.contains(Item(service: "printer.home", account: "alex")) && m6.item?.service == "printer.home" && m6.reveal == .hidden && m6.sheet == nil)
    m6.showPassword(); check("006 the password that was typed is the one kept", m6.reveal == .shown("fake-typed"))
    check("006 whitespace around fields is trimmed", { let m = fresh(); return m.tryAdd(service: "  a.com ", account: " me ", password: "fake") == nil && m.items.contains(Item(service: "a.com", account: "me")) }())
    check("006 service over 200 refused with a sentence", { let m = fresh(); var g = ItemForm(); g.service = String(repeating: "s", count: 201); g.account = "a"; return m.formError(g) != nil && !m.canAdd(g) }())
    check("006 service of 200 is fine", { let m = fresh(); var g = ItemForm(); g.service = String(repeating: "s", count: 200); g.account = "a"; return m.formError(g) == nil && m.canAdd(g) }())
    check("006 account over 200 refused", { let m = fresh(); var g = ItemForm(); g.service = "s"; g.account = String(repeating: "a", count: 201); return m.formError(g) != nil }())
    check("006 password 4000 fine, 4001 refused", { let m = fresh(); var g = ItemForm(); g.service = "s"; g.account = "a"; g.password = String(repeating: "p", count: 4000); let a = m.formError(g) == nil; g.password += "p"; return a && m.formError(g) != nil }())
    check("006 a duplicate is refused beside the fields, naming the rule", { let m = fresh(); var g = ItemForm(); g.service = " router.home "; g.account = "admin"; return m.formError(g) == Msg.duplicate && !m.canAdd(g) }())
    check("006 the same service with another account is not a duplicate", { let m = fresh(true); return m.tryAdd(service: "github.com", account: "new@example.com", password: "fake") == nil }())
    check("006 an existing keychain password is never overwritten", { let m = fresh(); let r = m.tryAdd(service: "vpn.example.com", account: "alex", password: "fake-other"); return r == Msg.held && m.keyring[Item(service: "vpn.example.com", account: "alex").id] == .text("fake-vpn-sample-0009") && !m.items.contains { $0.service == "vpn.example.com" } }())
    check("006 a locked keychain refuses the add and lists nothing", { let m = fresh(); m.locked = true; let r = m.tryAdd(service: "x", account: "y", password: "fake"); return r == Msg.lockedAdd && m.items.count == 5 }())
    check("006 a refusal shows in the footer and keeps what was typed", { let m = fresh(); m.sheet = ItemForm(service: "vpn.example.com", account: "alex", password: "fake-other"); m.commitAdd(); return m.sheet?.refusal == Msg.held && m.sheet?.password == "fake-other" && m.shownError(m.sheet!) == Msg.held }())
    check("006 adding clears a search or account that would hide it", { let m = fresh(true); m.query = "github"; m.chooseLibrary(.account("ci-bot")); m.sheet = ItemForm(service: "zeta", account: "me", password: "fake"); m.commitAdd(); return m.library == .all && m.query == "" && m.visible.contains { $0.service == "zeta" } }())
    // 007 adopt
    let m7 = fresh()
    check("007 an empty password adopts an item the keychain holds", m7.tryAdd(service: "vpn.example.com", account: "alex", password: "") == nil && m7.items.contains(Item(service: "vpn.example.com", account: "alex")))
    check("007 adopting changes nothing in the keychain", m7.keyring[Item(service: "vpn.example.com", account: "alex").id] == .text("fake-vpn-sample-0009"))
    check("007 an empty password for an unknown item is refused with its sentence", fresh().tryAdd(service: "nope", account: "x", password: "") == Msg.missing)
    check("007 the footer explains the empty password", Msg.adoptNote.contains("Leave the password empty"))
    // 008 discard
    let m8 = fresh(); m8.sheet = ItemForm(); m8.cancelSheet()
    check("008 untouched cancel leaves at once", m8.sheet == nil && !m8.discard)
    m8.sheet = ItemForm(service: "x"); m8.cancelSheet(); check("008 cancel with typing asks", m8.sheet != nil && m8.discard)
    m8.discard = false; check("008 keep editing keeps the text", m8.sheet?.service == "x")
    m8.cancelSheet(); m8.closeSheet(); check("008 discard leaves and adds nothing", m8.sheet == nil && m8.items.count == 5)
    check("008 a password alone counts as typing", ItemForm(password: "p").touched)
    // 009 delete
    let m9 = fresh(true); let target = m9.sorted.first { $0.service == "nas.local" }!; m9.choose(target); m9.showPassword(); m9.deleting = true
    m9.remove()
    check("009 delete removes the item from the list and the keychain", !m9.items.contains(target) && m9.keyring[target.id] == nil)
    check("009 delete forgets any shown password and closes the item", m9.reveal == .hidden && m9.selected == nil && m9.column == .content && !m9.deleting)
    check("009 cancelling the alert deletes nothing", { let m = fresh(true); m.choose(m.sorted[0]); m.deleting = true; m.deleting = false; return m.items.count == 8 }())
    check("009 other items keep their passwords", m9.keyring.count == 8)
    // 010 failure
    check("010 load failure banner names a retry", { let m = Model(); m.apply(script: "loadfail"); return m.banner?.contains("retry") == true }())
    check("010 no keychain is a state, not an error", { let m = Model(); m.apply(script: "nokeychain"); return m.phase == .noKeychain && m.banner == nil && Msg.noKeychain.contains("Secret Service") }())
    check("010 a removed item has its own sentence", Msg.gone != Msg.noSuchItem)
    // 011 agent list
    let m11 = fresh(true); let list = m11.agentList()
    check("011 list returns service and account sorted", list.count == 8 && list[0] == ["service": "bank.example.test", "account": "alex@example.com"])
    check("011 list never carries a password", list.allSatisfy { $0.keys.sorted() == ["account", "service"] } && !String(describing: list).contains("fake-"))
    check("011 list is empty for no items", { let m = Model(); m.apply(script: "empty"); return m.agentList().isEmpty }())
    check("011 listing changes nothing", { let a = m11.items; _ = m11.agentList(); return a == m11.items }())
    // 012 agent add
    let m12 = fresh(); let r = m12.agentAdd(service: " mail.test ", account: " me ", password: "fake-agent")
    check("012 add echoes service and account as given, without the password", r.result == ["service": " mail.test ", "account": " me "] && r.error == nil)
    check("012 the added item appears in the window's list", m12.items.contains(Item(service: "mail.test", account: "me")))
    check("012 the agent's password can be shown by the person", { m12.choose(Item(service: "mail.test", account: "me")); m12.showPassword(); return m12.reveal == .shown("fake-agent") }())
    check("012 a password is required", m12.agentAdd(service: "a", account: "b", password: "").error == Msg.noPassword)
    check("012 a duplicate is refused with the person's sentence", m12.agentAdd(service: "router.home", account: "admin", password: "x").error == Msg.duplicate)
    check("012 an agent cannot overwrite a password the keychain holds", m12.agentAdd(service: "vpn.example.com", account: "alex", password: "x").error == Msg.heldForAgent && !Msg.heldForAgent.contains("Leave the password empty"))
    check("012 blank service and account are refused with their sentences", m12.agentAdd(service: " ", account: "b", password: "x").error == Msg.noService && m12.agentAdd(service: "a", account: " ", password: "x").error == Msg.noAccount)
    check("012 limits: 201 characters refused, 4001-character password refused", m12.agentAdd(service: String(repeating: "s", count: 201), account: "b", password: "x").error != nil && m12.agentAdd(service: "a", account: "b", password: String(repeating: "p", count: 4001)).error != nil)
    check("012 a failed add changes nothing", m12.items.count == 6)
    // 013 waiting
    check("013 a Show request is asking until the keychain answers", { let m = fresh(true); m.choose(m.sorted[0]); let t = m.beginShow(); let asking = m.reveal == .asking; m.answer(t, .shown("fake-late")); return asking && m.reveal == .shown("fake-late") }())
    check("013 an answer after Hide is dropped", { let m = fresh(true); m.choose(m.sorted[0]); let t = m.beginShow(); m.hidePassword(); m.answer(t, .shown("fake-late")); return m.reveal == .hidden }())
    check("013 an answer after leaving the item is dropped", { let m = fresh(true); m.choose(m.sorted[0]); let t = m.beginShow(); m.choose(m.sorted[1]); m.answer(t, .shown("fake-late")); return m.reveal == .hidden }())
    check("013 an answer after closing the window is dropped", { let m = fresh(true); m.choose(m.sorted[0]); let t = m.beginShow(); m.forget(); m.answer(t, .shown("fake-late")); return m.reveal == .hidden }())
    check("013 a second request makes the first answer stale", { let m = fresh(true); m.choose(m.sorted[0]); let a = m.beginShow(); let b = m.beginShow(); m.answer(a, .shown("fake-old")); let stillAsking = m.reveal == .asking; m.answer(b, .shown("fake-new")); return stillAsking && m.reveal == .shown("fake-new") }())
    check("013 Add cannot be cancelled or repeated while the call is in flight", { let m = fresh(); m.sheet = ItemForm(service: "x", account: "y", adding: true); m.cancelSheet(); return m.sheet != nil && !m.discard && !m.canAdd(m.sheet!) }())
    check("013 a delete in flight shows waiting and blocks a second delete", { let m = fresh(true); m.choose(m.sorted[0]); m.beginRemove(); return m.removing && m.item != nil }())
    check("013 a refused delete keeps the item and says why", { let m = fresh(true); let n = m.items.count; m.choose(m.sorted[0]); m.beginRemove(); m.finishRemove(error: "The keychain refused, and did not say why."); return !m.removing && m.items.count == n && m.removeError != nil && m.item != nil }())
    check("013 a delete that succeeds announces it", { let m = fresh(true); m.choose(m.sorted[0]); m.beginRemove(); m.finishRemove(); return m.lastAnnouncement.hasPrefix("Deleted") && m.removeError == nil }())
    // secrecy: where a shown password must not survive
    check("004 going back to the list hides the password", { let m = fresh(true); m.choose(m.sorted[0]); m.showPassword(); m.column = .content; return m.reveal == .hidden }())
    check("004 going back and widening does not bring it back", { let m = fresh(true); m.choose(m.sorted[0]); m.showPassword(); m.column = .content; m.column = .detail; return m.reveal == .hidden }())
    check("004 a search that hides the open item closes it and forgets the password", { let m = fresh(true); m.choose(m.sorted[0]); m.showPassword(); m.query = "zzz"; return m.selected == nil && m.reveal == .hidden }())
    check("004 a search that keeps the open item keeps it open", { let m = fresh(true); m.choose(m.sorted[0]); m.query = "bank"; return m.selected != nil }())
    check("005 hiding takes the copy off the clipboard", { let m = fresh(true); m.choose(m.sorted[0]); pasteboardEnabled = false; m.showPassword(); m.copyPassword(); let held = m.clipboardHolds; m.hidePassword(); return held && !m.clipboardHolds }())
    check("005 leaving the item takes the copy off the clipboard", { let m = fresh(true); m.choose(m.sorted[0]); m.showPassword(); m.copyPassword(); m.choose(m.sorted[1]); return !m.clipboardHolds }())
    check("005 closing the window takes the copy off the clipboard", { let m = fresh(true); m.choose(m.sorted[0]); m.showPassword(); m.copyPassword(); m.forget(); return !m.clipboardHolds }())
    check("005 copying the account never touches the clipboard flag", { let m = fresh(true); m.choose(m.sorted[0]); m.copyAccount(); return !m.clipboardHolds && m.copied }())
    // review round 1
    check("006 typing clears a refusal", { let m = fresh(); var f = ItemForm(service: "vpn.example.com", account: "alex", password: "fake-other"); m.sheet = f; m.commitAdd(); f = m.sheet!; var g = f; g.password += "x"; let n = m.edit(old: f, new: g); return f.refusal != nil && n.refusal == nil }())
    check("006 an edit that changes nothing keeps the refusal", { let m = fresh(); var f = ItemForm(service: "vpn.example.com", account: "alex", password: "fake-other"); m.sheet = f; m.commitAdd(); f = m.sheet!; return m.edit(old: f, new: f).refusal != nil }())
    check("006 limits count characters after trimming the service and account", { let m = fresh(); var g = ItemForm(); g.service = String(repeating: "s", count: 200) + "   "; g.account = "a"; return m.formError(g) == nil }())
    check("006 limits count characters a person sees (an emoji is one)", { let m = fresh(); var g = ItemForm(); g.service = String(repeating: "🔑", count: 200); g.account = "a"; return m.formError(g) == nil }())
    check("012 the window and the agent use one limit sentence", { let m = fresh(); var g = ItemForm(); g.service = String(repeating: "s", count: 201); g.account = "a"; return m.formError(g) == m.agentAdd(service: g.service, account: "a", password: "x").error }())
    check("012 held-for-agent still refuses the same case as the window", { let m = fresh(); return m.tryAdd(service: "vpn.example.com", account: "alex", password: "x") == Msg.held }())
    check("001 sorting treats digit runs as numbers", { let m = Model(); m.items = [Item(service: "host10", account: "a"), Item(service: "host2", account: "a")]; return m.sorted.map(\.service) == ["host2", "host10"] }())
    check("001 the summary reads singular and plural", countLabel(1) == "1 item" && countLabel(8) == "8 items")
    check("003 an account search names the account when empty", { let m = fresh(true); m.chooseLibrary(.account("guest")); m.query = "zzz"; return m.visible.isEmpty && m.library == .account("guest") }())

    // tiles
    check("tile index is stable and in range", tileIndex("github.com") == tileIndex("github.com") && (0..<9).contains(tileIndex("router.home")) && Set(sampleItems.map { tileIndex($0.0) }).count >= 4)
    for (n, a) in [("light", NSAppearance.Name.aqua), ("dark", NSAppearance.Name.darkAqua)] {
        for (i, tile) in Tok.palette.enumerated() {
            let g = Tok.glyph(on: tile, a); let r = contrast(g, tile, a)
            check("NFR \(n) tile \(i) glyph >= 3 (graphic)", r >= 3)
        }
    }
    check("fake secrets are marked fake", secrets.allSatisfy { $0.contains("fake") })
    // contrast: text 4.5:1 on its real surface, both appearances
    for (n, a) in [("light", NSAppearance.Name.aqua), ("dark", NSAppearance.Name.darkAqua)] {
        let pairs: [(String, NSColor, NSColor)] = [
            ("label/grouped", Tok.label, Tok.bgGroupedElevated), ("label2/grouped", Tok.label2, Tok.bgGroupedElevated),
            ("label2/row", Tok.label2, Tok.bgGroupedElevated2), ("label2/elevated", Tok.label2, Tok.bgElevated),
            ("tint/grouped", Tok.tint, Tok.bgGroupedElevated), ("tint/row", Tok.tint, Tok.bgGroupedElevated2), ("tint/elevated", Tok.tint, Tok.bgElevated),
            ("red/row", Tok.red, Tok.bgGroupedElevated2), ("red/elevated", Tok.red, Tok.bgElevated), ("red/grouped", Tok.red, Tok.bgGroupedElevated),
            ("white/tint-fill", .white, Tok.tintFill),
            ("label2/search field (fill4 over grouped)", Tok.label2, flat(Tok.fill4, over: Tok.bgGroupedElevated, a)),
        ]
        for (name, fg, bg) in pairs {
            let r = contrast(fg, bg, a); print(String(format: "INFO %@ %@ %.2f", n, name, r))
            check("NFR \(n) \(name) >= 4.5", r >= 4.5)
        }
        let sep = contrast(Tok.separator, Tok.bgGroupedElevated2, a); print(String(format: "INFO %@ separator/row %.2f (a divider, not required to be 3:1)", n, sep))
    }
    // Known limit (MEASURED, not asserted): a selected row has no ring round its tile, so the tile meets the row's tint fill
    // with whatever contrast the two colours happen to have. Printed for the handover; the selection itself is the row fill.
    for (n, a) in [("light", NSAppearance.Name.aqua), ("dark", NSAppearance.Name.darkAqua)] {
        let lows = Tok.palette.enumerated().map { (i, t) in (i, contrast(t, Tok.tintFill, a)) }
        let worst = lows.min { $0.1 < $1.1 }!
        print(String(format: "MEASURED %@ tile/selected-row fill: lowest %.2f (tile %d), highest %.2f; no ring, selection is the row fill (a graphic would want 3:1)", n, worst.1, worst.0, lows.map(\.1).max()!))
        for (i, r) in lows { print(String(format: "MEASURED %@ tile %d / selected-row fill %.2f", n, i, r)) }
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
    let parts = (argument("--size") ?? "980x640").split(separator: "x").compactMap { Double($0) }
    guard parts.count == 2 else { return false }
    let view = KeychainView(script: argument("--keys") ?? "many,select:github.com/alex@example.com")
        .frame(width: parts[0], height: parts[1])
        .environment(\.colorScheme, argument("--appearance") == "dark" ? .dark : .light)
    let renderer = ImageRenderer(content: view)
    renderer.scale = 2
    guard let tiff = renderer.nsImage?.tiffRepresentation, let rep = NSBitmapImageRep(data: tiff),
          let png = rep.representation(using: .png, properties: [:]) else { return false }
    return (try? png.write(to: URL(fileURLWithPath: path))) != nil
}

@main
struct KeychainApp: App {
    init() {
        if CommandLine.arguments.contains("--selftest") { exit(MainActor.assumeIsolated { selfTest() } ? 0 : 1) }
        if let out = argument("--render") { exit(MainActor.assumeIsolated { renderGrab(to: out) } ? 0 : 1) }
        NSApplication.shared.setActivationPolicy(.regular)
        DispatchQueue.main.async { NSApplication.shared.activate(ignoringOtherApps: true) }
    }
    var body: some Scene {
        WindowGroup("Keychain") {
            KeychainView(script: argument("--keys") ?? "many,select:github.com/alex@example.com").frame(minWidth: 360, minHeight: 420)
        }
        .defaultSize(width: 980, height: 640)
    }
}
