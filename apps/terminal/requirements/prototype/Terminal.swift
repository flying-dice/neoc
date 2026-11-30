// Terminal: a single-file SwiftUI prototype of the Terminal window (designs/002-terminal-window.md).
//
// Build and run (macOS 14 or later):
//   swiftc -parse-as-library -swift-version 5 -O Terminal.swift -o /tmp/Terminal && /tmp/Terminal
// Check the story criteria without a window:
//   /tmp/Terminal --selftest
// Render a screen grab at an exact size, with no window (used by the swift-prototypes capture script):
//   /tmp/Terminal --render out.png --size 980x640 --appearance dark --keys 'demo,select,menu'
//
// `--keys` is a comma-separated script of states, applied in order. Tokens:
//   demo (a short session: ls, stty size, git status, a half-typed command) | run:<command> (type it and press Return)
//   | type:<text> | enter | ctrl | exit:<code> | signal:<NAME> | ended | fail | fail:<sentence> | starting
//   | away | back | select | copied | menu | info | alert:new | alert:paste | flood (400 lines of output)
//   | scroll:<lines> (scrolled back) | replaced | touch (no hardware keyboard: the key bar shows at any width)
//
// Built from the vault's stories, decisions and index, and the vos ui-styleguide (tokens, type ramp, rule ids in
// comments). Colours are the tokens in packages/ui/src/styles/tokens.css, written out here because SwiftUI cannot read
// CSS. Sizes are the type ramp in points. The vos font (Inter) is replaced by the system font. The shell is a stand-in
// (a handful of commands) so the window can be drawn and tested; the product runs the person's own shell. In --render
// the canvas is a static draw (ImageRenderer cannot draw AppKit controls); the live window handles key presses.

import SwiftUI
import AppKit

// MARK: - Engine (no UI, so --selftest can drive it)

/// One run of text on a terminal line. `fg` and `bg` index the 16-colour palette; nil is the default.
struct Span: Equatable { var text: String; var fg: Int? = nil; var bg: Int? = nil; var bold = false }
typealias Line = [Span]
func plain(_ s: String) -> Line { [Span(text: s)] }
func text(of line: Line) -> String { line.map(\.text).joined() }

enum Phase: Equatable {
    case starting, running
    case exited(code: Int?, signal: String?)
    case ended                 // the host no longer has the session
    case replaced              // a ninth session took its place
    case failed(String?)       // no shell could be started
}
enum Alert: Equatable { case newSession, paste(Int) }
enum Key: Equatable { case text(String), backspace, enter, press(String) }
enum Admission: Equatable { case opened, replaced(Int), refused }

enum Limits {
    static let sessions = 8, scrollback = 5000
    static let replaceAfter = 90.0, endAfter = 180.0          // seconds of silence
    static let rows = 2...500, cols = 2...1000
}
let charW: CGFloat = 7.8, lineH: CGFloat = 18, padX: CGFloat = 8, padY: CGFloat = 4   // 13 pt mono, 18 pt leading
let navH: CGFloat = 50, barH: CGFloat = 44, keysH: CGFloat = 52
let keyMinWidth: CGFloat = 44, keyBarInset: CGFloat = 2   // each key's hit area is at least 44 pt wide and tall; the bar is inset 2 pt each side
let touchWidth: CGFloat = 700   // below this the window is a touch layout: it gets the extra-keys bar

/// The key bar: id, label, accessible name (story 011).
let keyBarKeys: [(id: String, label: String, name: String)] = [("esc", "Esc", "Escape"), ("tab", "Tab", "Tab"), ("ctrl", "Ctrl", "Control"),
    ("up", "↑", "Up arrow"), ("down", "↓", "Down arrow"), ("left", "←", "Left arrow"), ("right", "→", "Right arrow")]
/// Lines in pasted text: CRLF and CR count as one break, and a trailing break adds no line.
func pasteLines(_ s: String) -> Int {
    var t = s.replacingOccurrences(of: "\r\n", with: "\n").replacingOccurrences(of: "\r", with: "\n")
    if t.hasSuffix("\n") { t.removeLast() }
    return t.isEmpty ? 0 : t.split(separator: "\n", omittingEmptySubsequences: false).count
}
/// The Session sheet's rows: label and value (story 014).
func sessionFacts(grid: (cols: Int, rows: Int), phase: Phase, away: Bool) -> [(String, String)] {
    let state: String
    switch phase {
    case .starting: state = "Starting"
    case .running: state = away ? "Connection away" : "Running"
    case .exited: state = "Shell exited"
    case .ended, .replaced: state = "Session ended"
    case .failed: state = "Could not start"
    }
    return [("Shell", "/bin/zsh"), ("Started in", "Home folder"), ("Terminal type", "xterm-256color"),
            ("Size", "\(grid.cols) columns, \(grid.rows) rows"), ("Scrollback", "\(Limits.scrollback.formatted()) lines"), ("Status", state)]
}

/// Who may open a session when others exist. `silence` is how long each open session has been silent, in seconds.
func admit(silence: [Double]) -> Admission {
    if silence.count < Limits.sessions { return .opened }
    if let oldest = silence.enumerated().max(by: { $0.element < $1.element }), oldest.element >= Limits.replaceAfter { return .replaced(oldest.offset) }
    return .refused
}
func sessionExpired(silence: Double) -> Bool { silence >= Limits.endAfter }

/// What shows around the canvas for a phase and width.
func chrome(width: CGFloat, phase: Phase, away: Bool, touch: Bool = false) -> (keys: Bool, bar: Bool) {
    (keys: (width < touchWidth || touch) && phase == .running, bar: away || phase != .running)
}
/// Columns and rows the canvas holds for a window of this size.
/// How tall the status bar is: 44 for one line; taller when the sentence wraps, and (narrow) with the button on its own line.
func barHeight(width: CGFloat, bar: StatusBar?) -> CGFloat {
    guard let bar else { return 0 }
    let stacked = width < 500
    let avail = width - 32 - 34 - (stacked || bar.button == nil ? 0 : 120)
    let lines = max(1, Int((Double(bar.text.count) * 7.6 / Double(max(avail, 60))).rounded(.up)))
    if stacked { return max(barH, 10 + CGFloat(lines) * 20 + (bar.button == nil ? 10 : barH)) }
    return max(barH, CGFloat(lines) * 20 + 24)
}
func gridFor(_ size: CGSize, _ phase: Phase, _ away: Bool, touch: Bool = false) -> (cols: Int, rows: Int) {
    let c = chrome(width: size.width, phase: phase, away: away, touch: touch)
    let h = size.height - navH - 0.5 - (c.keys ? keysH + 0.5 : 0) - (c.bar ? barHeight(width: size.width, bar: status(for: phase, away: away)) + 0.5 : 0)
    let cols = Int((size.width - 2 * padX) / charW), rows = Int((h - 2 * padY) / lineH)
    return (min(max(cols, Limits.cols.lowerBound), Limits.cols.upperBound), min(max(rows, Limits.rows.lowerBound), Limits.rows.upperBound))
}

struct StatusBar: Equatable { var text: String; var spinner = false; var error = false; var button: String? = nil }
func status(for phase: Phase, away: Bool) -> StatusBar? {
    if away && (phase == .running || phase == .starting) {
        return StatusBar(text: "The host isn’t answering. What you type is sent when the connection is back.", spinner: true)
    }
    switch phase {
    case .running: return nil
    case .starting: return StatusBar(text: "Starting the shell…", spinner: true)
    case .exited(let code, let signal):
        if let s = signal { return StatusBar(text: "The shell was ended (\(s)).", button: "New Session") }
        if let c = code, c != 0 { return StatusBar(text: "The shell exited with code \(c).", button: "New Session") }
        return StatusBar(text: "The shell exited.", button: "New Session")
    case .ended: return StatusBar(text: "This session has ended: the window was away for too long.", error: true, button: "New Session")
    case .replaced: return StatusBar(text: "This session was ended to make room for a new one.", error: true, button: "New Session")
    case .failed(let why): return StatusBar(text: why ?? "The shell could not be started.", error: true, button: "Try Again")
    }
}

/// Wrap names into lines of at most `cols` characters, two spaces apart, as `ls` does.
func columns(_ names: [(String, Bool)], cols: Int) -> [Line] {
    var out: [Line] = [], cur: Line = [], used = 0
    for (n, dir) in names {
        let w = n.count + (cur.isEmpty ? 0 : 2)
        if used + w > cols, !cur.isEmpty { out.append(cur); cur = []; used = 0 }
        if !cur.isEmpty { cur.append(Span(text: "  ")); used += 2 }
        cur.append(dir ? Span(text: n, fg: 4, bold: true) : Span(text: n)); used += n.count
    }
    if !cur.isEmpty { out.append(cur) }
    return out
}

/// The stand-in shell: what a command prints. `exit` is the code when it ends the shell.
func shellOutput(_ command: String, cols: Int, rows: Int) -> (lines: [Line], exit: Int?, clear: Bool) {
    let words = command.split(separator: " ").map(String.init)
    guard let head = words.first else { return ([], nil, false) }
    switch head {
    case "ls": return (columns([("Applications", true), ("Documents", true), ("Downloads", true), ("notes.txt", false), ("projects", true)], cols: cols), nil, false)
    case "pwd": return ([plain("/Users/demo")], nil, false)
    case "stty" where words.dropFirst().first == "size": return ([plain("\(rows) \(cols)")], nil, false)
    case "echo": return ([plain(words.dropFirst().joined(separator: " ") == "$TERM" ? "xterm-256color" : words.dropFirst().joined(separator: " "))], nil, false)
    case "git" where words.dropFirst().first == "status": return ([[Span(text: " M", fg: 1), Span(text: " src/main.rs")], [Span(text: "??", fg: 1), Span(text: " notes.md")]], nil, false)
    case "colors": return ([(0..<8).flatMap { [Span(text: "   ", bg: $0), Span(text: " ")] }, (8..<16).flatMap { [Span(text: "   ", bg: $0), Span(text: " ")] }], nil, false)
    case "seq": let n = Int(words.dropFirst().first ?? "") ?? 10; return ((1...max(n, 1)).map { plain("\($0)") }, nil, false)
    case "clear": return ([], nil, true)
    case "exit": return ([plain("logout")], Int(words.dropFirst().first ?? "") ?? 0, false)
    default: return ([plain("zsh: command not found: \(head)")], nil, false)
    }
}

@MainActor final class Model: ObservableObject {
    @Published var phase: Phase = .running
    @Published var away = false
    @Published var lines: [Line] = []        // finished lines; the line being typed is `prompt + typed`
    @Published var typed = ""
    @Published var ctrl = false
    @Published var selection = false
    @Published var copied = false
    @Published var menu = false
    @Published var info = false
    @Published var alert: Alert?
    @Published var queue: [Key] = []         // keys pressed while the connection was away or the shell was starting, sent in order
    @Published var scrollOffset = 0          // lines scrolled back from the newest
    @Published var missed: [Line] = []       // output produced while away, fetched when it is back
    @Published var size = CGSize(width: 980, height: 640)
    @Published var history: [String] = []
    @Published var keysSent: [String] = []   // keys the extra-keys bar has sent that the stand-in shell ignores
    var recall = 0

    @Published var touch = false             // stand-in for "no hardware keyboard": the key bar shows at any width
    var grid: (cols: Int, rows: Int) { gridFor(size, phase, away, touch: touch) }
    var prompt: Line { [Span(text: "demo@mac", fg: 2, bold: true), Span(text: " ~ % ")] }
    var inputLine: Line { prompt + [Span(text: typed)] }
    /// What the canvas shows: the last `rows` lines, the input line last.
    var visible: [Line] {
        guard phase != .starting, !isBlankFailure else { return [] }
        let all = lines + [inputLine]
        let end = max(min(grid.rows, all.count), all.count - scrollOffset)
        return Array(all[..<end].suffix(grid.rows))
    }
    var scrolledBack: Bool { scrollOffset > 0 && visible.count > 0 }
    var showsCursor: Bool { interactive && !away && scrollOffset == 0 }
    var canCopy: Bool { selection }
    var canPaste: Bool { interactive }
    var isBlankFailure: Bool { if case .failed = phase { return true }; return false }
    var interactive: Bool { phase == .running }
    var accepting: Bool { phase == .running || phase == .starting }   // keys are taken (and held) in these phases
    var statusBar: StatusBar? { status(for: phase, away: away) }

    func append(_ l: [Line]) {
        if away { missed += l } else { lines += l; if lines.count > Limits.scrollback { lines.removeFirst(lines.count - Limits.scrollback) } }
    }
    /// Every key goes through here: held in order while away or starting, applied at once otherwise.
    func input(_ k: Key) {
        guard accepting else { return }
        if away || phase == .starting {
            queue.append(k)
            if case .text = k { ctrl = false }
            if case .enter = k { ctrl = false }
            if case .press(let p) = k, p == "ctrl" { ctrl.toggle() } else if case .press = k { ctrl = false }
            return
        }
        switch k {
        case .text(let s): applyText(s)
        case .backspace: if !typed.isEmpty { typed.removeLast() }
        case .enter: applyEnter()
        case .press(let p): applyPress(p)
        }
    }
    func type(_ s: String) { input(.text(s)) }
    func backspace() { input(.backspace) }
    func enter() { input(.enter) }
    func press(_ key: String) { input(.press(key)) }
    func applyText(_ s: String) {
        scrollOffset = 0
        if ctrl, s.count == 1 { control(s); return }
        typed += s; selection = false
    }
    func control(_ c: String) {
        ctrl = false
        switch c.lowercased() {
        case "c": append([inputLine + [Span(text: "^C")]]); typed = ""
        case "d": if typed.isEmpty { finish(code: 0) }
        case "l": lines = []
        default: keysSent.append("ctrl-\(c)")
        }
    }
    func applyEnter() {
        ctrl = false; scrollOffset = 0
        let cmd = typed.trimmingCharacters(in: .whitespaces)
        append([inputLine]); typed = ""; recall = 0
        if !cmd.isEmpty { history.append(cmd) }
        let out = shellOutput(cmd, cols: grid.cols, rows: grid.rows)
        if out.clear { lines = [] }
        append(out.lines)
        if let code = out.exit { finish(code: code) }
    }
    func run(_ cmd: String) { type(cmd); enter() }
    /// Keys the extra-keys bar sends (decision 007).
    func applyPress(_ key: String) {
        if key != "ctrl" { ctrl = false }
        switch key {
        case "ctrl": ctrl.toggle()
        case "up": if !history.isEmpty { recall = min(recall + 1, history.count); typed = history[history.count - recall] }
        case "down": if recall > 1 { recall -= 1; typed = history[history.count - recall] } else { recall = 0; typed = "" }
        default: keysSent.append(key)
        }
    }
    func finish(code: Int?, signal: String? = nil) { phase = .exited(code: code, signal: signal); ctrl = false; selection = false; menu = false }
    func endSession() { phase = .ended; ctrl = false }
    func fail(_ why: String? = nil) { phase = .failed(why) }
    func startShell() { phase = .running; lines = []; typed = ""; queue = []; missed = []; selection = false; scrollOffset = 0 }
    func replace() { phase = .replaced; ctrl = false }
    func scroll(back n: Int) { scrollOffset = min(max(0, scrollOffset + n), max(0, lines.count + 1 - grid.rows)) }
    func jumpToLatest() { scrollOffset = 0 }
    /// The status bar button: both "New Session" and "Try Again" start a fresh shell.
    func barAction() { phase = .starting; startShell() }
    func requestNewSession() { if phase == .running { alert = .newSession } else { barAction() } }
    func confirmNewSession() { alert = nil; barAction() }
    func connectionLost() { away = true }
    func connectionBack() {
        away = false; lines += missed; missed = []
        let q = queue; queue = []; ctrl = false
        for k in q { input(k) }
        if lines.count > Limits.scrollback { lines.removeFirst(lines.count - Limits.scrollback) }
    }
    var lastOutput: String { text(of: lines.last ?? []) }
    func copy(_ s: String) {
        if pasteboardEnabled { NSPasteboard.general.clearContents(); NSPasteboard.general.setString(s, forType: .string) }
        copied = true; menu = false
    }
    let pasteSample = "git status\ngit pull"
    func paste(_ s: String) {
        menu = false
        let n = pasteLines(s)
        if n > 1 { alert = .paste(n) } else { type(s.trimmingCharacters(in: .newlines)) }
    }
    func confirmPaste() { alert = nil; for l in pasteSample.split(separator: "\n") { run(String(l)) } }

    func apply(script: String) {
        for t in script.split(separator: ",").map(String.init) {
            let k = t.split(separator: ":", maxSplits: 1).first.map(String.init) ?? t
            let v = t.contains(":") ? String(t[t.index(after: t.firstIndex(of: ":")!)...]) : ""
            switch k {
            case "demo": run("ls"); run("stty size"); run("git status --short"); type("git pu")
            case "run": run(v)
            case "type": type(v)
            case "enter": enter()
            case "ctrl": press("ctrl")
            case "exit": finish(code: Int(v) ?? 0)
            case "signal": finish(code: nil, signal: v)
            case "ended": endSession()
            case "replaced": replace()
            case "scroll": scroll(back: Int(v) ?? 10)
            case "touch": touch = true
            case "fail": fail(v.isEmpty ? nil : v)
            case "starting": phase = .starting
            case "away": connectionLost()
            case "back": connectionBack()
            case "select": selection = true
            case "copied": copied = true
            case "menu": menu = true
            case "info": info = true
            case "alert": alert = v == "paste" ? .paste(2) : .newSession
            case "flood": run("seq 400")
            default: break
            }
        }
    }
}
nonisolated(unsafe) var pasteboardEnabled = true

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
                .padding(.horizontal, 16 + max(width(leading), width(trailing)) + 4).opacity(title.isEmpty ? 0 : 1).accessibilityAddTraits(title.isEmpty ? [] : .isHeader)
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
/// The kit's filled button (large, radius 12): white on the tint fill.
struct FilledStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.font(T.bodyBold).foregroundStyle(Color.white).padding(.horizontal, 20).frame(minHeight: 50)
            .background(Color.tintFill.opacity(configuration.isPressed ? 0.8 : 1), in: RoundedRectangle(cornerRadius: 12))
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

// MARK: - Terminal colours: the iPadOS dark system colours, 16 of them, each held to 4.5:1 on the canvas (story 003)

enum Pal {
    static let bg = rgb(0x000000), fg = rgb(0xf2f2f7), cursor = rgb(0xf2f2f7)
    static let ansi: [NSColor] = [0x8e8e93, 0xff453a, 0x30d158, 0xffd60a, 0x0a84ff, 0xbf5af2, 0x64d2ff, 0xd1d1d6,
                                  0xaeaeb2, 0xff6961, 0x5ee07a, 0xffe45c, 0x5eaaff, 0xda8fff, 0x8ee0ff, 0xffffff].map { rgb($0) }
    static let names = ["black", "red", "green", "yellow", "blue", "magenta", "cyan", "white"]
}
extension T {
    static let term = Font.system(size: 13, design: .monospaced)
    static let termBold = Font.system(size: 13, weight: .semibold, design: .monospaced)
}

// MARK: - Views

func attributed(_ line: Line, cursor: Bool, selected: Bool = false) -> AttributedString {
    var out = AttributedString()
    for s in line where !s.text.isEmpty {
        var a = AttributedString(s.text)
        a.font = s.bold ? T.termBold : T.term
        a.foregroundColor = Color(nsColor: selected ? Pal.bg : (s.fg.map { Pal.ansi[$0] } ?? Pal.fg))   // a selected line is inverted: black on light
        if selected { a.backgroundColor = Color(nsColor: Pal.fg) } else if let b = s.bg { a.backgroundColor = Color(nsColor: Pal.ansi[b]) }
        out += a
    }
    if cursor { var c = AttributedString(" "); c.font = T.term; c.backgroundColor = Color(nsColor: Pal.cursor); out += c }
    return out
}

/// The canvas: always dark, as a terminal is. Lines are drawn from the top; the last one holds the cursor.
struct Canvas_: View {
    @ObservedObject var m: Model
    var body: some View {
        let vis = m.visible
        VStack(alignment: .leading, spacing: 0) {
            ForEach(Array(vis.enumerated()), id: \.offset) { i, l in
                let last = i == vis.count - 1
                Text(attributed(l, cursor: last && m.showsCursor, selected: m.selection && i == vis.count - 2)).lineLimit(1).fixedSize()
                    .frame(maxWidth: .infinity, minHeight: lineH, maxHeight: lineH, alignment: .leading)
            }
        }
        .padding(.horizontal, padX).padding(.vertical, padY)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .background(Color(nsColor: Pal.bg)).clipped()
        .overlay(alignment: .bottomTrailing) {
            if m.scrolledBack {
                Button { m.jumpToLatest() } label: {
                    Label("Latest", systemImage: "arrow.down").font(T.sub).foregroundStyle(Color.white).padding(.horizontal, 16).frame(minHeight: 44)
                        .background(Color.tintFill, in: Capsule())
                }.buttonStyle(.plain).padding(12).accessibilityLabel("Jump to latest output")
            }
        }
        .environment(\.colorScheme, .dark)
        .layoutPriority(-1).accessibilityElement(children: .ignore).accessibilityLabel("Terminal").accessibilityValue(m.visible.suffix(3).map { text(of: $0) }.joined(separator: ". "))
    }
}

struct KeyBar: View {
    @ObservedObject var m: Model
    let keys = keyBarKeys
    var body: some View {
        HStack(spacing: 0) {
            ForEach(keys, id: \.id) { k in
                let on = k.id == "ctrl" && m.ctrl
                Button { m.press(k.id) } label: {
                    Text(k.label).font(T.sub).foregroundStyle(on ? Color.white : Color.label).frame(maxWidth: .infinity, minHeight: 44)
                        .background(on ? Color.tintFill : Color.fill3, in: RoundedRectangle(cornerRadius: 8)).padding(2).contentShape(Rectangle())
                }.buttonStyle(.plain).frame(minWidth: keyMinWidth).accessibilityLabel(on ? "\(k.name), on" : k.name).accessibilityAddTraits(on ? .isSelected : [])
            }
        }.padding(.horizontal, keyBarInset).padding(.vertical, 2).frame(height: keysH - 4).padding(.vertical, 2).background(Color.elevated)
    }
}

struct Spinner: View {
    var body: some View {
        if renderMode { Circle().trim(from: 0.05, to: 0.8).stroke(Color.label2, style: StrokeStyle(lineWidth: 2, lineCap: .round)).frame(width: 20, height: 20) }
        else { ProgressView().controlSize(.small) }
    }
}
struct StatusBarView: View {
    var bar: StatusBar; var action: () -> Void
    var body: some View {
        let icon = Group {
            if bar.spinner { Spinner() } else { Image(systemName: bar.error ? "exclamationmark.triangle.fill" : "info.circle.fill").foregroundStyle(bar.error ? Color.red : Color.label2) }
        }.frame(width: 24).accessibilityHidden(true)
        let msg = Text(bar.text).font(T.sub).foregroundStyle(Color.label).fixedSize(horizontal: false, vertical: true)
        let btn = bar.button.map { b in Button(action: action) { Text(b).font(T.bodyBold).foregroundStyle(Color.tint).frame(minWidth: 44, minHeight: 44) }.buttonStyle(.plain).accessibilityLabel(b) }
        VStack(spacing: 0) {
            Rectangle().fill(Color.sep).frame(height: 0.5)
            ViewThatFits(in: .horizontal) {
                HStack(spacing: 10) { icon; msg; Spacer(minLength: 8); btn }.padding(.horizontal, 16).frame(minHeight: barH)
                VStack(alignment: .leading, spacing: 0) { HStack(alignment: .top, spacing: 10) { icon; msg }.padding(.top, 10); HStack { Spacer(); btn } }.padding(.horizontal, 16).padding(.bottom, bar.button == nil ? 10 : 0)
            }
        }.background(Color.elevated).accessibilityElement(children: .combine).accessibilityLabel(bar.error ? "Error: \(bar.text)" : bar.text)
    }
}

struct MenuItem { var title: String; var symbol: String; var danger = false; var enabled = true; var action: () -> Void }
struct PullDown: View {
    var items: [MenuItem]; var dismiss: () -> Void
    var body: some View {
        VStack(spacing: 0) {
            ForEach(Array(items.enumerated()), id: \.offset) { i, it in
                Button { dismiss(); it.action() } label: {
                    HStack { Text(it.title).font(T.body); Spacer(); Image(systemName: it.symbol).font(.system(size: 17)) }
                        .foregroundStyle(!it.enabled ? Color.label3 : it.danger ? Color.red : Color.label).padding(.horizontal, 16).frame(minHeight: 44).contentShape(Rectangle())
                }.buttonStyle(.plain).disabled(!it.enabled)
                if i < items.count - 1 { Rectangle().fill(Color.sep).frame(height: 0.5) }
            }
        }
        .frame(width: 250).background(Color.elevated, in: RoundedRectangle(cornerRadius: 14)).compositingGroup()
        .shadow(color: .black.opacity(0.2), radius: 20, y: 10).overlay(RoundedRectangle(cornerRadius: 14).stroke(Color.sep, lineWidth: 0.5))
    }
}

/// An alert: Cancel leads, the confirming answer trails; red only when it is destructive (MODAL-10/11/12).
struct AlertView: View {
    var title: String; var message: String; var confirm: String; var danger = true; var cancel: () -> Void; var perform: () -> Void
    var body: some View {
        VStack(spacing: 0) {
            Text(title).font(T.headline).foregroundStyle(Color.label).multilineTextAlignment(.center).padding(.top, 20).padding(.horizontal, 20)
            Text(message).font(T.foot).foregroundStyle(Color.label2).multilineTextAlignment(.center).padding(.top, 4).padding(.bottom, 18).padding(.horizontal, 20)
            Rectangle().fill(Color.sep).frame(height: 0.5)
            HStack(spacing: 0) {
                Button(action: cancel) { Text("Cancel").font(danger ? T.bodyBold : T.body).foregroundStyle(Color.tint).frame(maxWidth: .infinity, minHeight: 44) }.buttonStyle(.plain).keyboardShortcut(danger ? .defaultAction : .cancelAction)
                Rectangle().fill(Color.sep).frame(width: 0.5, height: 44)
                Button(action: perform) { Text(confirm).font(danger ? T.body : T.bodyBold).foregroundStyle(danger ? Color.red : Color.tint).frame(maxWidth: .infinity, minHeight: 44) }.buttonStyle(.plain)
            }
        }
        .frame(width: 270).background(Color.elevated, in: RoundedRectangle(cornerRadius: 14)).shadow(color: .black.opacity(0.2), radius: 20, y: 10)
        .accessibilityElement(children: .contain).accessibilityAddTraits(.isModal)
    }
}

/// ImageRenderer draws a ScrollView empty, so --render shows its content top-aligned and clipped; the live window scrolls.
struct Scroller<Content: View>: View {
    @ViewBuilder var content: Content
    var body: some View {
        if renderMode { Color.clear.frame(maxWidth: .infinity, maxHeight: .infinity).overlay(alignment: .top) { content.fixedSize(horizontal: false, vertical: true) }.clipped() }
        else { ScrollView { content } }
    }
}

/// A read-only row: a quiet glyph, the label, the value. Nothing in it is tappable, so the glyph is not tinted (COLOR-06).
struct InfoRow: View {
    var symbol: String; var title: String; var value: String; var last = false
    var body: some View {
        VStack(spacing: 0) {
            let glyph = Image(systemName: symbol).font(.system(size: 17)).frame(width: 24).foregroundStyle(Color.label2).accessibilityHidden(true)
            ViewThatFits(in: .horizontal) {   // identifiers stay on one line; a long value goes under its label (TYPE-30)
                HStack(spacing: 12) { glyph; Text(title).font(T.body).foregroundStyle(Color.label); Spacer(minLength: 8); Text(value).font(T.body).foregroundStyle(Color.label2).lineLimit(1) }
                HStack(alignment: .top, spacing: 12) { glyph; VStack(alignment: .leading, spacing: 2) { Text(title).font(T.body).foregroundStyle(Color.label); Text(value).font(T.body).foregroundStyle(Color.label2) }; Spacer(minLength: 0) }
            }.padding(.horizontal, 16).padding(.vertical, 10).frame(minHeight: 44)
            if !last { Hairline(inset: 52) }
        }.accessibilityElement(children: .combine)
    }
}

/// The session's facts, read only: what the shell is and where it runs (story 014). Scrolls when the window is short.
struct InfoSheet: View {
    @ObservedObject var m: Model
    var maxHeight: CGFloat
    let symbols = ["terminal", "folder", "display", "arrow.up.left.and.arrow.down.right", "text.append", "waveform.path.ecg"]
    var body: some View {
        let facts = sessionFacts(grid: m.grid, phase: m.phase, away: m.away)
        VStack(spacing: 0) {
            NavBar(title: "Session", trailing: [BarItem(title: "Done", label: "Done", confirm: true, shortcut: (.return, []), action: { m.info = false })])
            Scroller {
                Section_(header: "This session", footer: "Closing the window ends this session and its shell.") {
                    ForEach(Array(facts.enumerated()), id: \.offset) { i, f in InfoRow(symbol: symbols[i], title: f.0, value: f.1, last: i == facts.count - 1) }
                }.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 20)
            }
        }
        .frame(height: min(maxHeight, 412))
        .background(Color.grouped, in: RoundedRectangle(cornerRadius: 14)).shadow(color: .black.opacity(0.2), radius: 20, y: 10)
    }
}

struct TerminalView: View {
    @StateObject var m: Model
    init(script: String, size: CGSize) { let model = Model(); model.size = size; model.startShell(); model.apply(script: script); _m = StateObject(wrappedValue: model) }
    func menuItems() -> [MenuItem] {
        [MenuItem(title: "Copy", symbol: "doc.on.doc", enabled: m.canCopy) { m.copy(m.lastOutput) },
         MenuItem(title: "Paste", symbol: "doc.on.clipboard", enabled: m.canPaste) { m.paste(m.pasteSample) },
         MenuItem(title: m.phase == .running ? "New Session…" : "New Session", symbol: "plus") { m.requestNewSession() }]
    }
    /// Keyboard routes out of the terminal, where Tab belongs to the shell: Command-C, -V, -N (story 010, 016).
    @ViewBuilder var commands: some View {
        Button("Copy") { if m.canCopy { m.copy(m.lastOutput) } }.keyboardShortcut("c", modifiers: .command)
        Button("Paste") { if m.canPaste { m.paste(m.pasteSample) } }.keyboardShortcut("v", modifiers: .command)
        Button("New Session") { m.requestNewSession() }.keyboardShortcut("n", modifiers: .command)
    }
    var body: some View {
        GeometryReader { geo in
            let w = geo.size.width
            let c = chrome(width: w, phase: m.phase, away: m.away, touch: m.touch)
            ZStack {
                Color.grouped
                VStack(spacing: 0) {
                    NavBar(title: "Terminal", trailing: [BarItem(symbol: "info.circle", label: "Session Info", shortcut: ("i", .command), action: { m.info = true }),
                                                         BarItem(symbol: "ellipsis.circle", label: "More", action: { m.menu.toggle() })]).background(Color.elevated)
                    Rectangle().fill(Color.sep).frame(height: 0.5)
                    Canvas_(m: m)
                        .focusable().onKeyPress { press in
                            guard m.interactive else { return .ignored }
                            switch press.key {
                            case .return: m.enter(); return .handled
                            case .delete: m.backspace(); return .handled
                            default: if press.characters.isEmpty { return .ignored }; m.type(press.characters); return .handled
                            }
                        }
                    if let bar = m.statusBar { StatusBarView(bar: bar, action: { m.barAction() }) }
                    if c.keys { Rectangle().fill(Color.sep).frame(height: 0.5); KeyBar(m: m) }   // keys stay at the bottom when a bar appears
                }
                .background { commands }
                .disabled(m.alert != nil || m.info).accessibilityHidden(m.alert != nil || m.info)
                if m.menu {
                    Color.clear.contentShape(Rectangle()).onTapGesture { m.menu = false }.accessibilityHidden(true)
                    PullDown(items: menuItems(), dismiss: { m.menu = false }).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topTrailing).padding(.top, 50).padding(.trailing, 12)
                }
                if m.copied {
                    Toast(text: "Copied").frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottom).padding(.bottom, c.keys ? 140 : 80)
                        .onAppear { if !renderMode { AccessibilityNotification.Announcement("Copied").post(); DispatchQueue.main.asyncAfter(deadline: .now() + 1.6) { m.copied = false } } }
                }
                if m.info {
                    Color.black.opacity(0.4).ignoresSafeArea().onTapGesture { m.info = false }
                    InfoSheet(m: m, maxHeight: geo.size.height - 48).frame(maxWidth: min(540, geo.size.width - 32)).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: w < touchWidth ? .top : .center).padding(.top, w < touchWidth ? 24 : 0)
                }
                if let a = m.alert {
                    Color.black.opacity(0.4).ignoresSafeArea()
                    switch a {
                    case .newSession:
                        AlertView(title: "Start a new session?", message: "The shell that is running ends, and so does anything it is doing.", confirm: "New Session", cancel: { m.alert = nil }, perform: { m.confirmNewSession() })
                    case .paste(let n):
                        AlertView(title: "Paste \(n) lines?", message: "The shell runs each line as soon as it arrives.", confirm: "Paste", danger: false, cancel: { m.alert = nil }, perform: { m.confirmPaste() })
                    }
                }
            }
            .onChange(of: geo.size) { _, s in m.size = s }
        }
    }
}

// MARK: - Self-test

@MainActor func selfTest() -> Bool {
    var ok = true
    func check(_ name: String, _ c: Bool) { print((c ? "PASS " : "FAIL ") + name); if !c { ok = false } }
    func model(_ keys: String = "", size: CGSize = CGSize(width: 980, height: 640)) -> Model { let m = Model(); m.size = size; m.startShell(); m.apply(script: keys); return m }
    // 001 open a shell
    let m1 = Model(); m1.phase = .starting
    check("001 starting shows a spinner and the wait sentence", status(for: .starting, away: false) == StatusBar(text: "Starting the shell…", spinner: true))
    check("001 starting shows no input line", m1.visible.isEmpty)
    let m = model()
    check("001 running has no status bar", m.statusBar == nil && m.phase == .running)
    check("001 running shows a prompt and a cursor line", m.visible.count == 1 && text(of: m.visible[0]).hasSuffix(" ~ % "))
    // 002 type and run
    m.type("echo hi"); check("002 typing shows on the input line", text(of: m.inputLine).hasSuffix("% echo hi"))
    m.backspace(); check("002 backspace removes one character", m.typed == "echo h")
    m.type("i"); m.enter()
    check("002 return runs it and prints the output", m.lines.map { text(of: $0) }.suffix(2).first?.hasSuffix("echo hi") == true && m.lastOutput == "hi" && m.typed.isEmpty)
    m.run("nope"); check("002 an unknown command is the shell's message, not the window's", m.lastOutput == "zsh: command not found: nope" && m.statusBar == nil)
    m.type("ab"); m.press("ctrl"); check("002 Ctrl arms", m.ctrl); m.type("c")
    check("002 Ctrl then C interrupts the line and disarms", m.typed.isEmpty && !m.ctrl && m.lastOutput.hasSuffix("^C"))
    m.press("ctrl"); m.press("ctrl"); check("002 Ctrl toggles off", !m.ctrl)
    m.press("ctrl"); m.press("esc"); check("011 Ctrl is for the next key only: a key-bar key disarms it", !m.ctrl)
    m.press("ctrl"); m.enter(); check("011 Return disarms Ctrl", !m.ctrl)
    m.run("ls"); m.press("up"); check("002 Up recalls the last command", m.typed == "ls")
    m.press("down"); check("002 Down past the newest clears", m.typed.isEmpty)
    m.press("esc"); m.press("tab"); check("002 Esc and Tab are sent to the shell", Array(m.keysSent.suffix(2)) == ["esc", "tab"])
    m.press("ctrl"); m.type("l"); check("002 Ctrl-L clears the screen", m.lines.isEmpty)
    let md = model(); md.type("x"); md.press("ctrl"); md.type("d"); check("002 Ctrl-D with typed text does not end the shell", md.phase == .running)
    md.typed = ""; md.press("ctrl"); md.type("d"); check("002 Ctrl-D on an empty line ends the shell", md.phase == .exited(code: 0, signal: nil))
    // 003 output, colour, scrollback
    let mc = model("run:colors"); check("003 colour output uses all 16 palette colours", Set(mc.lines.flatMap { $0 }.compactMap(\.bg)) == Set(0..<16))
    let ml = model("run:ls"); check("003 directories are blue and bold", ml.lines.flatMap { $0 }.contains { $0.text == "Documents" && $0.fg == 4 && $0.bold })
    let mf = model("flood")
    let mf2 = model(); for _ in 0..<13 { mf2.run("seq 500") }
    check("003 scrollback is capped at 5000 lines", mf2.lines.count == Limits.scrollback)
    check("003 the canvas shows only as many lines as rows", mf.visible.count == mf.grid.rows)
    let msb = model("flood,scroll:50"); check("003 scrolling back shows earlier lines and a Latest button", msb.scrolledBack && !msb.showsCursor && text(of: msb.visible.last ?? []) != "400")
    msb.jumpToLatest(); check("003 Latest returns to the newest line", !msb.scrolledBack && text(of: msb.visible[msb.visible.count - 2]) == "400")
    let msc = model("flood,scroll:50"); msc.type("a"); check("003 typing returns to the bottom", !msc.scrolledBack)
    let msd = model("flood,scroll:99999"); check("003 scrollback stops at the oldest line", msd.scrollOffset == msd.lines.count + 1 - msd.grid.rows)
    // 004 size
    let g = model(size: CGSize(width: 980, height: 640)).grid
    check("004 980x640 holds 123 columns and 32 rows", g.cols == 123 && g.rows == 32)
    let gp = model(size: CGSize(width: 393, height: 852)).grid
    check("004 iPhone 393x852 holds 48 columns and 41 rows (with the key bar)", gp.cols == 48 && gp.rows == 41)
    check("004 the shell is told the real size", model("run:stty size", size: CGSize(width: 980, height: 640)).lastOutput == "32 123")
    let gs = gridFor(CGSize(width: 980, height: 640), .exited(code: 0, signal: nil), false); check("004 a status bar takes rows from the canvas", gs.rows < g.rows)
    for (n, w, h, cols, rows) in [("iPhone landscape", 852.0, 393.0, 107, 18), ("iPad mini", 744.0, 1133.0, 93, 59), ("iPad 11in", 834.0, 1194.0, 104, 63), ("iPad 13in", 1032.0, 1376.0, 130, 73), ("minimum 320x320", 320.0, 320.0, 38, 11)] {
        let r = gridFor(CGSize(width: w, height: h), .running, false); print("INFO grid \(n) \(r.cols)x\(r.rows)")
        check("004 \(n) holds \(cols) columns and \(rows) rows", r.cols == cols && r.rows == rows)
    }
    check("004 a tiny window clamps to 2x2", gridFor(CGSize(width: 10, height: 10), .running, false) == (2, 2))
    check("004 a huge window clamps to 1000x500", gridFor(CGSize(width: 9000, height: 20000), .running, false) == (1000, 500))
    check("004 a wrapped status sentence takes more rows (320 wide: 3 lines, button below)", barHeight(width: 320, bar: status(for: .ended, away: false)) > barH && barHeight(width: 980, bar: status(for: .exited(code: 0, signal: nil), away: false)) == barH)
    check("004 output wraps to the columns", model("run:ls", size: CGSize(width: 320, height: 480)).lines.count > model("run:ls").lines.count)
    // 005 exit and new session
    check("005 exit 0 says exited", status(for: .exited(code: 0, signal: nil), away: false) == StatusBar(text: "The shell exited.", button: "New Session"))
    check("005 exit 2 names the code", status(for: .exited(code: 2, signal: nil), away: false)?.text == "The shell exited with code 2.")
    check("005 a signal names it", status(for: .exited(code: nil, signal: "SIGKILL"), away: false)?.text == "The shell was ended (SIGKILL).")
    let me = model("run:ls,exit:3")
    check("005 after exit the screen stays and typing is ignored", me.lines.count > 0 && !me.interactive); let before = me.typed; me.type("x"); me.enter()
    check("005 typing after exit changes nothing", me.typed == before)
    me.barAction(); check("005 New Session clears the screen and starts a fresh shell", me.phase == .running && me.lines.isEmpty && me.typed.isEmpty)
    let mr = model("run:ls"); mr.requestNewSession(); check("005 New Session while running asks first", mr.alert == .newSession && mr.phase == .running && !mr.lines.isEmpty)
    mr.confirmNewSession(); check("005 confirming starts a fresh shell", mr.phase == .running && mr.lines.isEmpty && mr.alert == nil)
    let mx = model("exit:0"); mx.requestNewSession(); check("005 New Session after exit does not ask", mx.alert == nil && mx.phase == .running)
    // 006 failure
    check("006 failure shows the host's sentence", status(for: .failed("8 terminals are open already. Close one first."), away: false) == StatusBar(text: "8 terminals are open already. Close one first.", error: true, button: "Try Again"))
    check("006 failure without a sentence has a default", status(for: .failed(nil), away: false)?.text == "The shell could not be started.")
    let mfl = model("fail"); mfl.barAction(); check("006 Try Again starts a shell", mfl.phase == .running)
    check("006 a failed start shows no terminal", model("fail").visible.isEmpty)
    // 007 connection away
    let ma = model("run:ls,away,type:abc"); check("007 away shows the bar with no button", ma.statusBar?.text.contains("What you type is sent when the connection is back.") == true && ma.statusBar?.button == nil)
    check("007 typing while away is held, not shown", ma.typed.isEmpty && ma.queue == [.text("abc")])
    ma.append([plain("late output")]); check("007 output while away waits", ma.missed.count == 1 && ma.lastOutput != "late output")
    ma.enter(); ma.connectionBack()
    check("007 when back, missed output appears and held input is sent in order", ma.statusBar == nil && ma.lines.map { text(of: $0) }.contains("late output") && ma.lines.last.map { text(of: $0).hasSuffix("abc") } == true)
    check("007 the cursor is hidden while away", !model("away").showsCursor && model().showsCursor)
    let mo = model("away"); mo.type("abc"); mo.backspace(); mo.press("ctrl"); mo.type("c"); mo.type("x"); mo.press("esc"); mo.enter()
    check("007 while away, every key is queued in order (text, Backspace, Ctrl chord, special keys, Return)", mo.queue == [.text("abc"), .backspace, .press("ctrl"), .text("c"), .text("x"), .press("esc"), .enter] && mo.typed.isEmpty && !mo.ctrl)
    mo.connectionBack()
    check("007 when back, Backspace applies, Ctrl-C lands on its own key, and the rest follows", mo.lines.map { text(of: $0) }.contains { $0.hasSuffix("ab^C") } && mo.keysSent == ["esc"] && mo.queue.isEmpty)
    let ms2 = model("starting,type:ls,enter"); check("007 keys typed while the shell starts are held", ms2.queue == [.text("ls"), .enter] && ms2.statusBar?.spinner == true)
    ms2.startShell(); for k in ms2.queue { _ = k }
    // 008 end session
    check("008 ended names why and offers New Session", status(for: .ended, away: false) == StatusBar(text: "This session has ended: the window was away for too long.", error: true, button: "New Session"))
    check("008 replaced names why and offers New Session", status(for: .replaced, away: false) == StatusBar(text: "This session was ended to make room for a new one.", error: true, button: "New Session"))
    check("008 silent for 3 minutes ends the session", sessionExpired(silence: 180) && !sessionExpired(silence: 179.9))
    check("008 ended terminal is read only", { let x = model("run:ls,ended"); let n = x.lines.count; x.type("q"); x.enter(); return x.lines.count == n && x.typed.isEmpty }())
    // 009 reload
    check("009 a new page starts empty with a prompt", Model().lines.isEmpty && model().visible.count == 1)
    // 010 copy and paste
    let mp = model("run:ls"); check("010 Copy is unavailable without a selection, Paste is available while running", !mp.canCopy && mp.canPaste)
    check("010 Paste is unavailable after exit", !model("exit:0").canPaste)
    mp.selection = true; pasteboardEnabled = false; mp.copy(mp.lastOutput); check("010 copy confirms", mp.copied)
    let mq = model(); mq.paste("one line"); check("010 pasting one line types it", mq.typed == "one line" && mq.alert == nil)
    check("017 paste lines: CRLF and CR are one break each, a trailing break adds none", pasteLines("a\r\nb") == 2 && pasteLines("a\rb") == 2 && pasteLines("ls\n") == 1 && pasteLines("a\nb\n") == 2 && pasteLines("") == 0)
    let mq3 = model(); mq3.paste("ls\n"); check("017 a single line with a trailing break is typed without asking", mq3.alert == nil && mq3.typed == "ls")
    let mq2 = model(); mq2.paste(mq2.pasteSample); check("010 pasting several lines asks first", mq2.alert == .paste(2))
    mq2.confirmPaste(); check("010 confirming runs each line", mq2.history == ["git status", "git pull"] && mq2.alert == nil)
    // 011 keys a touch screen lacks
    check("011 touch widths get the key bar, wide windows do not", chrome(width: 393, phase: .running, away: false).keys && !chrome(width: 980, phase: .running, away: false).keys)
    check("011 no key bar when the shell is not running", !chrome(width: 393, phase: .exited(code: 0, signal: nil), away: false).keys)
    check("011 the key bar has seven keys and their hit areas fit 320 pt", keyBarKeys.count == 7 && CGFloat(keyBarKeys.count) * keyMinWidth + 2 * keyBarInset <= 320)
    check("011 without a hardware keyboard the key bar shows at any width, only while running", chrome(width: 1032, phase: .running, away: false, touch: true).keys && !chrome(width: 1032, phase: .exited(code: 0, signal: nil), away: false, touch: true).keys && gridFor(CGSize(width: 834, height: 1194), .running, false, touch: true).rows < gridFor(CGSize(width: 834, height: 1194), .running, false).rows)
    // 013 sessions
    check("013 up to eight sessions open", admit(silence: Array(repeating: 0, count: 7)) == .opened)
    check("013 the ninth is refused when none is quiet", admit(silence: Array(repeating: 10, count: 8)) == .refused)
    check("013 the ninth replaces the quietest after 90 s", admit(silence: [1, 2, 3, 95, 5, 6, 7, 120]) == .replaced(7))
    check("013 a window silent for 60 s (a throttled background page) is not replaced", admit(silence: [1, 2, 3, 60, 5, 6, 7, 8]) == .refused)
    // 014 session info
let facts = sessionFacts(grid: (123, 32), phase: .running, away: false)
    check("014 the sheet lists shell, folder, terminal type, size, scrollback and status", facts.map(\.0) == ["Shell", "Started in", "Terminal type", "Size", "Scrollback", "Status"])
    check("014 size says which number is columns and which is rows", facts[3].1 == "123 columns, 32 rows")
    check("014 status words follow the state", sessionFacts(grid: (1, 1), phase: .exited(code: 0, signal: nil), away: false)[5].1 == "Shell exited" && sessionFacts(grid: (1, 1), phase: .running, away: true)[5].1 == "Connection away" && sessionFacts(grid: (1, 1), phase: .failed(nil), away: false)[5].1 == "Could not start" && sessionFacts(grid: (1, 1), phase: .starting, away: false)[5].1 == "Starting")
    // palette and chrome contrast
    let canvas = Pal.bg
    for (i, c) in Pal.ansi.enumerated() {
        let r = contrast(c, canvas, .darkAqua); print(String(format: "INFO colour %d on canvas %.2f", i, r))
        check("003 NFR colour \(i) on the canvas >= 4.5", r >= 4.5)
    }
    print(String(format: "INFO default text %.2f, cursor %.2f, selected line %.2f", contrast(Pal.fg, canvas, .darkAqua), contrast(Pal.cursor, canvas, .darkAqua), contrast(Pal.bg, Pal.fg, .darkAqua)))
    check("003 NFR default text on the canvas >= 4.5", contrast(Pal.fg, canvas, .darkAqua) >= 4.5)
    check("003 NFR cursor against the canvas >= 3", contrast(Pal.cursor, canvas, .darkAqua) >= 3)
    check("003 NFR a selected line (black on light) >= 4.5", contrast(Pal.bg, Pal.fg, .darkAqua) >= 4.5)
    check("003 NFR no state dims the canvas: exited output keeps its colours", { let x = model("run:ls,exit:0"); return x.visible.flatMap { $0 }.contains { $0.fg == 4 } && x.statusBar != nil }())
    for (n, a) in [("light", NSAppearance.Name.aqua), ("dark", NSAppearance.Name.darkAqua)] {
        let pairs: [(String, NSColor, NSColor)] = [
            ("label/elevated", Tok.label, Tok.bgElevated), ("label2/elevated", Tok.label2, Tok.bgElevated), ("label2/row", Tok.label2, Tok.bgGroupedElevated2),
            ("tint/elevated", Tok.tint, Tok.bgElevated), ("tint/row", Tok.tint, Tok.bgGroupedElevated2), ("red/elevated", Tok.red, Tok.bgElevated),
            ("red/row", Tok.red, Tok.bgGroupedElevated2), ("label2/grouped", Tok.label2, Tok.bgGroupedElevated), ("label/grouped", Tok.label, Tok.bgGroupedElevated),
            ("white/tint-fill (Ctrl armed)", .white, Tok.tintFill),
            ("label/key (fill3 over elevated)", Tok.label, flat(Tok.fill3, over: Tok.bgElevated, a)),
        ]
        for (name, fg, bg) in pairs {
            let r = contrast(fg, bg, a); print(String(format: "INFO %@ %@ %.2f", n, name, r))
            check("NFR \(n) \(name) >= 4.5", r >= 4.5)
        }
    }
    print(ok ? "ALL PASS" : "SOME FAILED")
    return ok
}

// MARK: - Entry

@MainActor func renderGrab(to path: String) -> Bool {
    let parts = (argument("--size") ?? "980x640").split(separator: "x").compactMap { Double($0) }
    guard parts.count == 2 else { return false }
    let view = TerminalView(script: argument("--keys") ?? "demo", size: CGSize(width: parts[0], height: parts[1]))
        .frame(width: parts[0], height: parts[1])
        .environment(\.colorScheme, argument("--appearance") == "dark" ? .dark : .light)
    let renderer = ImageRenderer(content: view)
    renderer.scale = 2
    guard let tiff = renderer.nsImage?.tiffRepresentation, let rep = NSBitmapImageRep(data: tiff),
          let png = rep.representation(using: .png, properties: [:]) else { return false }
    return (try? png.write(to: URL(fileURLWithPath: path))) != nil
}

@main
struct TerminalApp: App {
    init() {
        if CommandLine.arguments.contains("--selftest") { exit(MainActor.assumeIsolated { selfTest() } ? 0 : 1) }
        if let out = argument("--render") { exit(MainActor.assumeIsolated { renderGrab(to: out) } ? 0 : 1) }
        NSApplication.shared.setActivationPolicy(.regular)
        DispatchQueue.main.async { NSApplication.shared.activate(ignoringOtherApps: true) }
    }
    var body: some Scene {
        WindowGroup("Terminal") {
            TerminalView(script: argument("--keys") ?? "", size: CGSize(width: 980, height: 640)).frame(minWidth: 320, minHeight: 320)
        }
        .defaultSize(width: 980, height: 640)
    }
}
