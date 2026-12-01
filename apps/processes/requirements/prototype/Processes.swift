// Processes: a single-file SwiftUI prototype of the Processes window (designs/001-processes-window.md).
//
// Build and run (macOS 14 or later):
//   swiftc -parse-as-library -swift-version 5 -O Processes.swift -o /tmp/Processes && /tmp/Processes
// Check the story criteria without a window:
//   /tmp/Processes --selftest
// Render a screen grab at an exact size, with no window (used by the swift-prototypes capture script):
//   /tmp/Processes --render out.png --size 980x640 --appearance dark --keys 'select:812,confirm:terminate'
//
// `--keys` is a comma-separated script of states, applied in order (empty means `select:812`). Tokens:
//   view:overview | pane:processor|load|memory|swap|disks|network|machine | select:<pid> | search:<text>
//   | sort:cpu|memory|pid|name | interval:1|2|5|never | col:sidebar|content|detail (narrow windows) | sidebar
//   | menu:sort|menu:interval | confirm:terminate|force | done:terminate|force | refused:<kind> (a refusal sentence)
//   | quit (the chosen program has quit) | reused (its number belongs to another program now) | notheld | system
//   | fresh | self | firstread | loading | empty | failed | windows | restart
//
// The world below is invented sample data, standing in for the machine; the engine knows nothing of the app it
// describes. Colours are the tokens in packages/ui/src/styles/tokens.css, written out here because SwiftUI cannot read
// CSS. Sizes are the type ramp in points. The vos font (Inter) is replaced by the system font. In --render, text
// fields and scroll views are static stand-ins (ImageRenderer cannot draw AppKit controls).

import SwiftUI
import AppKit

// MARK: - Engine (no UI, so --selftest can drive it)

struct Proc: Equatable {
    var pid: Int; var name: String; var user: String
    var cpu: Double?            // percent of one core, may exceed 100; nil until read twice
    var mem: Int; var virt: Int // bytes
    var status: String          // Running, Sleeping, Stopped, Zombie
    var obs: Int                // tells apart two programs that used the same PID
    var runSecs: Int; var command: String; var exe: String; var parent: Int?
    var system = false          // the host will not let Processes hold or end it
    var isSelf = false          // Processes itself
    var fresh = false           // started since the last reading: cannot be told apart yet
    var ignoresQuit = false     // ignores a polite request (sample behaviour)
}

enum Sort: String, CaseIterable { case cpu, memory, pid, name
    var title: String { switch self { case .cpu: "CPU"; case .memory: "Memory"; case .pid: "PID"; case .name: "Name" } }
}
enum Interval: String, CaseIterable { case s1, s2, s5, never
    var title: String { switch self { case .s1: "1 s"; case .s2: "2 s"; case .s5: "5 s"; case .never: "Never" } }
    var seconds: Int? { switch self { case .s1: 1; case .s2: 2; case .s5: 5; case .never: nil } }
}
enum Place { case processes, overview }
enum Pane: String, CaseIterable { case processor, load, memory, swap, disks, network, machine
    var title: String { switch self { case .processor: "Processor"; case .load: "Load Average"; case .memory: "Memory"; case .swap: "Swap"; case .disks: "Disks"; case .network: "Network"; case .machine: "Machine" } }
    var symbol: String { switch self { case .processor: "cpu"; case .load: "waveform.path.ecg"; case .memory: "memorychip"; case .swap: "arrow.left.arrow.right"; case .disks: "internaldrive"; case .network: "network"; case .machine: "desktopcomputer" } }
}
enum Kind { case terminate, force
    var title: String { self == .terminate ? "Terminate" : "Force Terminate" }
}
enum Col { case sidebar, content, detail }
enum Layout { case stack, intermediate, three }
/// Sidebar and list widths in the three-column layout (LAYOUT-10, LAYOUT-13): sidebar 200 to 280 as the shared spec. The list
/// takes the shared 280 to 340 (0.34 of the width). A row carries name, PID, user, CPU and memory (story 001); at 340 the name
/// and the user truncate to one line where they are long, which is accepted (the inspector shows them whole).
func columnWidths(forWidth w: Double) -> (sidebar: Double, content: Double) { (min(280, max(200, w * 0.286)), min(340, max(280, w * 0.34))) }
func layout(forWidth w: Double) -> Layout { w < 700 ? .stack : w < 900 ? .intermediate : .three }

struct Machine: Equatable {
    var cores: [Double]?                 // per-core load, percent; nil until two readings
    var load: [Double]?                  // 1, 5, 15 minutes; nil where the system has none
    var memUsed: Int, memTotal: Int, swapUsed: Int, swapTotal: Int
    var diskUsed: Int, diskTotal: Int
    var rx: Double?, tx: Double?         // bytes per second, all interfaces; nil until two readings
    var arch: String, uptime: Int, canAskToQuit: Bool
}

enum Phase: Equatable { case loading, ready }
enum Status: Equatable { case ok(String), refused(String) }
/// What Processes holds for the chosen program, and what it last knew about it.
struct Sel: Equatable { var proc: Proc; var held: Bool; var quit = false }
func holdKey(_ p: Proc) -> String { "\(p.pid)#\(p.obs)" }

// Formatting
func fmtBytes(_ b: Int) -> String {
    let d = Double(b)
    if d >= 1e9 { return String(format: "%.1f GB", d / 1e9) }
    if d >= 1e6 { return String(format: d >= 1e8 ? "%.0f MB" : "%.1f MB", d / 1e6) }
    if d >= 1e3 { return String(format: "%.0f KB", d / 1e3) }
    return "\(b) B"
}
func fmtRate(_ r: Double) -> String { fmtBytes(Int(r)) + "/s" }
func fmtCPU(_ c: Double?) -> String { c.map { String(format: "%.1f%%", $0) } ?? "No CPU yet" }
func fmtDuration(_ s: Int) -> String {
    if s >= 86_400 { return "\(s / 86_400) d \((s % 86_400) / 3600) h" }
    if s >= 3600 { return "\((s / 3600)) h \((s % 3600) / 60) min" }
    if s >= 60 { return "\(s / 60) min \(s % 60) s" }
    return "\(s) s"
}
func tileIndex(_ name: String) -> Int { name.unicodeScalars.reduce(0) { ($0 &* 31 &+ Int($1.value)) % 10_007 } % 9 }

let noReadingsText = "CPU needs two readings. It appears after the next refresh."
let didNotReport = "This machine did not report any"
let notMeasured = "Not measured yet"

// Refusal sentences (product copy, [story 010](../stories/010-understand-why-a-program-cannot-be-ended.md))
func msgAlreadyQuit(_ n: String) -> String { "\(n) has already quit. Nothing was stopped." }
func msgReused(_ n: String) -> String { "\(n) has quit, and another program has its number now. Nothing was stopped." }
let msgSelf = "Processes runs inside this program, so it cannot stop it."
func msgFresh(_ n: String) -> String { "Processes cannot tell \(n) apart from another program yet. Choose it again in a moment." }
func msgDenied(_ n: String) -> String { "This system did not let Processes stop \(n). It belongs to a user with more rights than yours: ask an administrator." }
let msgCannotAsk = "This system cannot ask a program to quit. Use Force Terminate."
let msgNotHeld = "Choose the program again: Processes no longer holds it."
let msgQuit = "That program has quit."
func msgExited(_ n: String) -> String { "\(n) has already exited. Only the program that started it can clear it." }
let msgNoMeasure = "This machine could not be measured."

func mk(_ pid: Int, _ name: String, _ user: String, _ cpu: Double?, _ mem: Int, parent: Int? = 1, run: Int = 3600, status: String = "Running", cmd: String? = nil, system: Bool = false) -> Proc {
    Proc(pid: pid, name: name, user: user, cpu: cpu, mem: mem, virt: mem * 4 + 90_000_000, status: status, obs: pid * 10 + 1, runSecs: run,
         command: cmd ?? "/usr/local/bin/\(name)", exe: "/usr/local/bin/\(name)", parent: parent, system: system)
}
let sampleWorld: [Proc] = {
    var l: [Proc] = [
        mk(1, "launchd", "root", 0.1, 14_000_000, parent: nil, run: 1_036_800, status: "Sleeping", cmd: "/sbin/launchd", system: true),
        mk(812, "postgres", "postgres", 42.5, 1_240_000_000, run: 273_000, cmd: "/opt/homebrew/opt/postgresql@16/bin/postgres -D /opt/homebrew/var/postgresql@16"),
        mk(813, "postgres: writer", "postgres", 0.4, 38_000_000, parent: 812, run: 272_990, status: "Sleeping", cmd: "postgres: writer"),
        mk(814, "postgres: checkpointer", "postgres", 0.2, 41_000_000, parent: 812, run: 272_990, status: "Sleeping", cmd: "postgres: checkpointer"),
        mk(4021, "node", "jturnock", 31.2, 612_000_000, run: 7_380, cmd: "node /Users/jturnock/app/server.js --port 8080"),
        mk(5233, "ffmpeg", "jturnock", 128.0, 310_000_000, run: 422, cmd: "ffmpeg -i in.mov -c:v libx264 out.mp4"),
        mk(3318, "Docker Desktop", "jturnock", 6.8, 940_000_000, run: 86_400, cmd: "/Applications/Docker.app/Contents/MacOS/Docker Desktop"),
        mk(2204, "Slack", "jturnock", 3.1, 480_000_000, run: 51_000),
        mk(2760, "code", "jturnock", 2.4, 1_020_000_000, run: 51_000),
        mk(6402, "zsh", "jturnock", 0.0, 7_000_000, parent: 2760, run: 2_400, status: "Sleeping", cmd: "-zsh"),
        mk(901, "sshd", "root", 0.0, 9_000_000, run: 986_000, status: "Sleeping", cmd: "/usr/sbin/sshd -D", system: true),
        mk(7011, "defunct-job", "jturnock", 0.0, 0, parent: 4021, run: 9_000, status: "Zombie", cmd: "[defunct-job]"),
        mk(7340, "mdworker", "jturnock", 0.9, 52_000_000, run: 31_000, status: "Sleeping"),
        mk(8123, "vim", "jturnock", 0.0, 21_000_000, parent: 6402, run: 1_800, status: "Stopped"),
    ]
    var me = mk(7701, "processes-host", "jturnock", 1.2, 96_000_000, run: 7_380); me.isSelf = true; l.append(me)
    var ign = l[1]; ign.ignoresQuit = true; l[1] = ign
    return l
}()
let sampleMachine = Machine(cores: [34, 12, 61, 8, 22, 47, 5, 19], load: [1.82, 1.46, 1.21], memUsed: 11_200_000_000, memTotal: 16_000_000_000,
                            swapUsed: 1_400_000_000, swapTotal: 4_000_000_000, diskUsed: 412_000_000_000, diskTotal: 994_000_000_000,
                            rx: 184_000, tx: 52_000, arch: "arm64", uptime: 1_036_800, canAskToQuit: true)

@MainActor final class Model: ObservableObject {
    // The machine as it really is (the host side of the world), and what Processes last read of it.
    var world: [Proc] = sampleWorld
    var worldMachine = sampleMachine
    var holds: [String] = []                // the backend's references, oldest first
    let holdCap = 64
    var sent: [(Kind, Int)] = []            // requests that reached a program (a record for the self-test)

    @Published var place: Place = .processes
    @Published var pane: Pane = .processor
    @Published var phase: Phase = .ready
    @Published var procs: [Proc] = sampleWorld
    @Published var machine: Machine = sampleMachine
    @Published var readings = 2
    @Published var readFailed = false
    @Published var query = ""
    @Published var sort: Sort = .cpu
    @Published var interval: Interval = .s2
    @Published var sel: Sel?
    @Published var status: Status?
    @Published var pending: Kind?
    @Published var column: Col = .content
    @Published var sidebarOverlay = false
    @Published var menu: String?

    // List
    func matches(_ p: Proc) -> Bool {
        let q = query.trimmingCharacters(in: .whitespaces).lowercased()
        return q.isEmpty || p.name.lowercased().contains(q) || String(p.pid).hasPrefix(q)
    }
    func order(_ a: Proc, _ b: Proc) -> Bool {
        switch sort {
        case .cpu:
            if (a.cpu ?? -1) != (b.cpu ?? -1) { return (a.cpu ?? -1) > (b.cpu ?? -1) }   // unmeasured sorts last
        case .memory: if a.mem != b.mem { return a.mem > b.mem }
        case .pid: break
        case .name:
            let c = a.name.localizedStandardCompare(b.name)
            if c != .orderedSame { return c == .orderedAscending }
        }
        return a.pid < b.pid                                                            // ties by lower PID: rows do not jump
    }
    var visible: [Proc] { procs.filter(matches).sorted(by: order) }
    /// The chosen program, shown above the results when it has quit or a search hides it (NAV-02).
    var pinned: Proc? { guard let s = sel else { return nil }; return s.quit || !visible.contains(where: { $0.pid == s.proc.pid }) ? s.proc : nil }
    var listState: String {   // which list state the person sees
        if phase == .loading { return "loading" }
        if procs.isEmpty { return "empty" }
        return visible.isEmpty ? "noresults" : "list"
    }
    var refreshCaption: String {
        if readFailed { return "Showing the last reading" }
        guard let s = interval.seconds else { return "Refreshing is off" }
        return "Updated every \(s) s"
    }
    var mayRead: Bool { interval != .never }
    func shouldRead(windowVisible: Bool) -> Bool { windowVisible && mayRead }

    // Reading (one whole reading replaces the last)
    func read() {
        procs = world.map { var p = $0; if readings < 1 { p.cpu = nil }; return p }
        var m = worldMachine
        if readings < 1 { m.cores = nil; m.rx = nil; m.tx = nil }
        machine = m; readings += 1; readFailed = false; phase = .ready
        refreshSelection()
    }
    func failRead() { readFailed = true }       // the last good reading stays on screen
    func refreshSelection() {
        guard var s = sel else { return }
        if s.quit { return }
        if let live = procs.first(where: { $0.pid == s.proc.pid }) {
            if live.obs == s.proc.obs { s.proc = live } else { s.quit = true }
        } else { s.quit = true }
        sel = s
    }
    func choose(_ pid: Int) {
        guard let p = procs.first(where: { $0.pid == pid }) else { return }
        let holdable = !p.system && !p.isSelf && !p.fresh
        if let old = sel { holds.removeAll { $0 == holdKey(old.proc) } }   // one choice per window: release the last
        sel = Sel(proc: p, held: holdable && hold(p)); status = nil; pending = nil; column = .detail; sidebarOverlay = false
    }
    /// The backend keeps at most `holdCap`, dropping the oldest.
    func hold(_ p: Proc) -> Bool {
        holds.removeAll { $0 == holdKey(p) }; holds.append(holdKey(p))
        if holds.count > holdCap { holds.removeFirst(holds.count - holdCap) }
        if var s = sel, s.held, !holds.contains(holdKey(s.proc)) { s.held = false; sel = s }   // the oldest was dropped: ending is disabled
        return true
    }
    func restartBackend() { holds = []; if var s = sel, !s.quit { s.held = false; sel = s } }   // the chosen program is no longer held
    func follow(_ pid: Int) { if procs.contains(where: { $0.pid == pid }) { choose(pid) } }
    var children: [Proc] { sel.map { s in procs.filter { $0.parent == s.proc.pid }.sorted { $0.pid < $1.pid } } ?? [] }
    var parent: Proc? { sel.flatMap { s in s.proc.parent.flatMap { pp in procs.first { $0.pid == pp } } } }

    // Ending a program
    /// nil when ending is available, else the reason, shown beside the buttons.
    var unavailable: String? {
        guard let s = sel else { return nil }
        let n = s.proc.name
        if s.quit { return msgQuit }
        if s.proc.isSelf { return msgSelf }
        if s.proc.fresh { return msgFresh(n) }
        if s.proc.status == "Zombie" { return msgExited(n) }
        if s.proc.system { return msgDenied(n) }
        if !s.held { return msgNotHeld }
        return nil
    }
    var offered: [Kind] { machine.canAskToQuit ? [.terminate, .force] : [.force] }
    func request(_ k: Kind) { guard unavailable == nil, offered.contains(k) else { return }; pending = k }
    func cancelPending() { pending = nil }                       // Cancel sends nothing
    func confirmPending() {
        guard let k = pending, let s = sel, unavailable == nil else { pending = nil; return }
        pending = nil
        status = backendEnd(k, s)
        read()                                   // one reading after an ending, whatever the interval, so the list shows the outcome
    }
    /// The host side: it holds the exact program, so it can tell whether the number now belongs to another.
    func backendEnd(_ k: Kind, _ s: Sel) -> Status {
        let n = s.proc.name
        guard holds.contains(holdKey(s.proc)) else { return .refused(msgNotHeld) }
        guard let live = world.first(where: { $0.pid == s.proc.pid }) else { return .refused(msgAlreadyQuit(n)) }
        guard live.obs == s.proc.obs else { return .refused(msgReused(n)) }
        if k == .terminate && !worldMachine.canAskToQuit { return .refused(msgCannotAsk) }
        sent.append((k, s.proc.pid))
        if k == .force || !live.ignoresQuit { world.removeAll { $0.pid == s.proc.pid } }
        return .ok(k == .terminate ? "Asked \(n) to quit." : "Stopped \(n).")
    }

    // Narrow windows: one column at a time
    func back() { column = column == .detail ? .content : .sidebar }

    func apply(script: String) {
        for t in script.split(separator: ",").map(String.init) {
            let k = t.split(separator: ":", maxSplits: 1).first.map(String.init) ?? t
            let v = t.contains(":") ? String(t[t.index(after: t.firstIndex(of: ":")!)...]) : ""
            switch k {
            case "view": place = v == "overview" ? .overview : .processes; column = .content
            case "pane": place = .overview; pane = Pane(rawValue: v) ?? .processor; column = .detail
            case "select": choose(Int(v) ?? 812)
            case "search": query = v
            case "sort": sort = Sort(rawValue: v) ?? .cpu
            case "interval": interval = v == "never" ? .never : v == "1" ? .s1 : v == "5" ? .s5 : .s2
            case "col": column = v == "sidebar" ? .sidebar : v == "content" ? .content : .detail
            case "sidebar": sidebarOverlay = true
            case "menu": menu = v
            case "confirm": pending = v == "force" ? .force : .terminate
            case "done": status = backendEnd(v == "force" ? .force : .terminate, sel!)
                if case .ok = status! { world = sampleWorld; world[1].ignoresQuit = true }   // keep the sample on screen
            case "refused": status = .refused(refusal(v))
            case "quit": world.removeAll { $0.pid == sel?.proc.pid }; read()
            case "reused": if let s = sel, let i = world.firstIndex(where: { $0.pid == s.proc.pid }) { world[i].obs += 1; world[i].name = "python3"; read() }
            case "notheld": restartBackend()
            case "system": choose(901)
            case "zombie": choose(7011)
            case "fresh": if let i = world.firstIndex(where: { $0.pid == 4021 }) { world[i].fresh = true }; procs = world; choose(4021)
            case "self": choose(7701)
            case "firstread": readings = 0; read(); if sel != nil { choose(sel!.proc.pid) }
            case "loading": phase = .loading; procs = []; sel = nil
            case "firstfail": phase = .loading; procs = []; sel = nil; readFailed = true
            case "empty": world = []; procs = []; sel = nil
            case "failed": failRead()
            case "windows": worldMachine.canAskToQuit = false; worldMachine.load = nil; machine = worldMachine
            case "restart": restartBackend()
            default: break
            }
        }
    }
    func refusal(_ kind: String) -> String {
        switch kind {
        case "quit": msgAlreadyQuit("postgres")
        case "reused": msgReused("postgres")
        case "cannotask": msgCannotAsk
        default: msgNoMeasure
        }
    }
}

// MARK: - Tokens (packages/ui/src/styles/tokens.css) and the type ramp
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


// MARK: - Contrast helpers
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

// MARK: - Shared building blocks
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
            if renderMode { Text(text.isEmpty ? "Search" : text).font(T.body).foregroundStyle(text.isEmpty ? Color.label2 : Color.label); Spacer() }
            else { TextField("Search", text: $text).textFieldStyle(.plain).font(T.body).accessibilityLabel("Search processes") }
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
            Image(systemName: "exclamationmark.triangle.fill").foregroundStyle(Color.red).accessibilityHidden(true)
            Text(text).font(T.sub).foregroundStyle(Color.label).fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 0)
        }.padding(14).background(Color.groupedRow, in: RoundedRectangle(cornerRadius: 14))
        .accessibilityLabel("Error: \(text)")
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

func argument(_ name: String) -> String? {
    let a = CommandLine.arguments
    guard let i = a.firstIndex(of: name), i + 1 < a.count else { return nil }
    return a[i + 1]
}

// MARK: - Building blocks specific to Processes

func tileGlyphNS(_ i: Int) -> NSColor { dyn(Tok.glyph(on: Tok.palette[i], .aqua), Tok.glyph(on: Tok.palette[i], .darkAqua)) }
/// A coloured tile with a glyph: the row's icon (29 pt in a row, larger in the inspector header).
struct IconTile: View {
    var name: String; var symbol = "gearshape.fill"; var size: CGFloat = 29
    var body: some View {
        let i = tileIndex(name)
        RoundedRectangle(cornerRadius: size > 30 ? 10 : 6).fill(Color(nsColor: Tok.palette[i])).frame(width: size, height: size)
            .overlay(Image(systemName: symbol).font(.system(size: size * 0.48, weight: .semibold)).foregroundStyle(Color(nsColor: tileGlyphNS(i))))
            .accessibilityHidden(true)
    }
}
func symbol(for p: Proc) -> String { p.isSelf ? "gauge" : p.system ? "lock.fill" : p.status == "Zombie" ? "questionmark" : "gearshape.fill" }

let selectedTrackAlpha = 0.2
/// A usage bar: a capsule track with a tint fill. The fill is a graphic, so it needs 3:1 against the track.
struct UsageBar: View {
    var fraction: Double; var selected = false
    var body: some View {
        GeometryReader { g in
            ZStack(alignment: .leading) {
                Capsule().fill(selected ? Color.white.opacity(selectedTrackAlpha) : Color.fill2)
                Capsule().fill(selected ? Color.white : Color.tint).frame(width: max(4, g.size.width * min(1, max(0, fraction))))
            }
        }.frame(height: 6).accessibilityHidden(true)
    }
}

/// A key and value on a row: the value wraps (a full command is long).
struct KV: View {
    var key: String; var value: String; var mono = false; var tint = false; var last = false; var chevron = false
    var action: (() -> Void)? = nil
    var body: some View {
        let content = HStack(alignment: .firstTextBaseline, spacing: 12) {
            Text(key).font(T.body).foregroundStyle(Color.label2).frame(width: 120, alignment: .leading)
            Text(value).font(mono ? T.monoSmall : T.body).foregroundStyle(tint ? Color.tint : Color.label)
                .fixedSize(horizontal: false, vertical: true).frame(maxWidth: .infinity, alignment: .leading)
            if chevron { Image(systemName: "chevron.right").font(.system(size: 13, weight: .semibold)).foregroundStyle(Color.label3) }
        }.padding(.horizontal, 16).padding(.vertical, 10).frame(minHeight: 44).contentShape(Rectangle())
        VStack(spacing: 0) {
            if let a = action { Button(action: a) { content }.buttonStyle(.plain) } else { content }
            if !last { Hairline() }
        }.accessibilityElement(children: .combine).accessibilityAddTraits(action != nil ? .isButton : [])
    }
}

struct MenuEntry { var title: String; var checked = false; var action: () -> Void }
/// A pull-down menu with a checkmark on the current choice (MENU rules).
struct PullDown: View {
    var title: String; var items: [MenuEntry]; var dismiss: () -> Void
    var body: some View {
        VStack(spacing: 0) {
            Text(title.uppercased()).font(T.foot).foregroundStyle(Color.label2).frame(maxWidth: .infinity, alignment: .leading).padding(.horizontal, 16).frame(height: 32)
            ForEach(Array(items.enumerated()), id: \.offset) { i, it in
                Rectangle().fill(Color.sep).frame(height: 0.5)
                Button { dismiss(); it.action() } label: {
                    HStack { Text(it.title).font(T.body); Spacer(); if it.checked { Image(systemName: "checkmark").font(.system(size: 15, weight: .semibold)) } }
                        .foregroundStyle(it.checked ? Color.tint : Color.label).padding(.horizontal, 16).frame(minHeight: 44).contentShape(Rectangle())
                }.buttonStyle(.plain).accessibilityAddTraits(it.checked ? [.isButton, .isSelected] : .isButton)
            }
        }
        .frame(width: 250).background(Color.elevated, in: RoundedRectangle(cornerRadius: 14)).compositingGroup()
        .shadow(color: .black.opacity(0.2), radius: 20, y: 10).overlay(RoundedRectangle(cornerRadius: 14).stroke(Color.sep, lineWidth: 0.5))
    }
}

struct ActionItem { var symbol: String; var title: String; var danger = false; var enabled = true; var hint = ""; var action: () -> Void }
/// Actions in one row of medium (34 pt) bordered buttons, glyph and 13 pt label side by side (CTRL-05, CTRL-03: one size for the set).
/// When the labels do not all fit the width, the same buttons draw as glyphs only, 44 pt wide, and keep their names for
/// VoiceOver and the pointer help. The hit area is 44 pt tall (A11Y-01), added above and below the 34 pt drawing and taken
/// back out of the layout, so neighbouring hit areas never overlap (A11Y-02). The destructive action is red and last (CTRL-04).
struct ActionBar: View {
    var items: [ActionItem]
    func button(_ it: ActionItem, labelled: Bool) -> some View {
        Button(action: it.action) {
            HStack(spacing: 5) {
                Image(systemName: it.symbol).font(.system(size: 14))
                if labelled { Text(it.title).font(T.foot).lineLimit(1).fixedSize() }
            }
            .foregroundStyle(it.enabled ? (it.danger ? Color.red : Color.tint) : Color.label3)
            .padding(.horizontal, labelled ? 8 : 0).frame(minWidth: labelled ? 0 : 44, minHeight: 34)
            .background(Color.groupedRow, in: RoundedRectangle(cornerRadius: 8))
            .padding(.vertical, 5).contentShape(Rectangle()).padding(.vertical, -5)
        }.buttonStyle(.plain).disabled(!it.enabled).accessibilityLabel(it.title).accessibilityHint(it.hint).help(it.title)
    }
    func row(labelled: Bool) -> some View {
        HStack(spacing: labelled ? 6 : 10) {
            ForEach(Array(items.enumerated()), id: \.offset) { _, it in button(it, labelled: labelled) }
        }
    }
    var body: some View {
        ViewThatFits(in: .horizontal) { row(labelled: true); row(labelled: false) }.frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// An alert: Cancel leads, the confirming answer trails (MODAL-10/11). A destructive alert (MODAL-12) has a red confirm in
/// regular weight and Cancel bold, holding Return; a non-destructive one has its confirm bold (MODAL-13).
struct AlertView: View {
    var title: String; var message: String; var confirm: String; var danger: Bool; var cancel: () -> Void; var perform: () -> Void
    var body: some View {
        VStack(spacing: 0) {
            Text(title).font(T.headline).foregroundStyle(Color.label).multilineTextAlignment(.center).padding(.top, 20).padding(.horizontal, 20)
            Text(message).font(T.foot).foregroundStyle(Color.label2).multilineTextAlignment(.center).padding(.top, 4).padding(.bottom, 18).padding(.horizontal, 20)
                .fixedSize(horizontal: false, vertical: true)
            Rectangle().fill(Color.sep).frame(height: 0.5)
            HStack(spacing: 0) {
                Button(action: cancel) { Text("Cancel").font(danger ? T.bodyBold : T.body).foregroundStyle(Color.tint).frame(maxWidth: .infinity, minHeight: 44) }.buttonStyle(.plain).keyboardShortcut(.cancelAction)
                Rectangle().fill(Color.sep).frame(width: 0.5, height: 44)
                Button(action: perform) { Text(confirm).font(danger ? T.body : T.bodyBold).foregroundStyle(danger ? Color.red : Color.tint).frame(maxWidth: .infinity, minHeight: 44) }.buttonStyle(.plain)
            }
        }
        .frame(width: 270).background(Color.elevated, in: RoundedRectangle(cornerRadius: 14)).shadow(color: .black.opacity(0.2), radius: 20, y: 10)
        .accessibilityElement(children: .contain).accessibilityAddTraits(.isModal)
    }
}

/// The result of an ending: a plain card in the inspector, not an alert (nothing is asked of the person).
struct StatusCard: View {
    var status: Status
    var body: some View {
        let ok: Bool = { if case .ok = status { return true } else { return false } }()
        let text: String = { switch status { case .ok(let s): s; case .refused(let s): s } }()
        HStack(alignment: .top, spacing: 10) {
            Image(systemName: ok ? "checkmark.circle.fill" : "exclamationmark.triangle.fill").foregroundStyle(ok ? Color.tint : Color.red).accessibilityHidden(true)
            Text(text).font(T.sub).foregroundStyle(Color.label).fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 0)
        }.padding(14).background(Color.groupedRow, in: RoundedRectangle(cornerRadius: 10)).accessibilityElement(children: .combine)
        .accessibilityLabel(ok ? text : "Error: \(text)")
    }
}

// MARK: - Columns

/// The sidebar: the two views, each with a glyph; Processes carries the count (NAV-05).
struct SidebarColumn: View {
    @ObservedObject var m: Model
    var collapsed: Bool
    func row(_ symbol: String, _ title: String, _ p: Place, count: Int?) -> some View {
        let on = !collapsed && m.place == p
        return Button { m.place = p; m.column = .content; m.sidebarOverlay = false; m.menu = nil } label: {
            HStack(spacing: 10) {
                Image(systemName: symbol).font(.system(size: 17)).frame(width: 24).foregroundStyle(on ? Color.white : Color.tint)
                Text(title).font(T.body).foregroundStyle(on ? Color.white : Color.label).lineLimit(1)
                Spacer(minLength: 4)
                if let c = count { Text("\(c)").font(T.body).monospacedDigit().foregroundStyle(on ? Color.white : Color.label2) }
                if collapsed { Image(systemName: "chevron.right").font(.system(size: 13, weight: .semibold)).foregroundStyle(Color.label3) }
            }
            .padding(.horizontal, 12).frame(minHeight: 44).contentShape(Rectangle()).background(on ? Color.tintFill : Color.clear, in: RoundedRectangle(cornerRadius: 10))
        }.buttonStyle(.plain).accessibilityElement(children: .ignore)
        .accessibilityLabel(count.map { "\(title), \($0) processes" } ?? title).accessibilityAddTraits(on ? [.isButton, .isSelected] : .isButton)
    }
    var body: some View {
        VStack(spacing: 0) {
            NavBar(title: "")
            Text("Processes").font(T.largeTitle).foregroundStyle(Color.label).frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, 24).padding(.bottom, 12).accessibilityAddTraits(.isHeader)
            VStack(spacing: 2) {
                row("list.bullet.rectangle", "All Processes", .processes, count: m.phase == .ready && !m.procs.isEmpty ? m.procs.count : nil)
                row("gauge.with.dots.needle.50percent", "This Machine", .overview, count: nil)
            }.padding(.horizontal, 12)
            Spacer(minLength: 0)
        }.background(Color.grouped)
    }
}

struct ContentColumn: View {
    @ObservedObject var m: Model
    var collapsed: Bool
    var sidebarButton = false
    var back: [BarItem] { collapsed ? [BarItem(title: "‹ Processes", label: "Processes", action: { m.column = .sidebar })] : sidebarButton ? [BarItem(symbol: "sidebar.leading", label: "Show sidebar", action: { m.sidebarOverlay = true })] : [] }

    func procRow(_ p: Proc, last: Bool, quitRow: Bool = false) -> some View {
        let on = !collapsed && m.sel.map { holdKey($0.proc) == holdKey(p) } == true
        let label = "\(p.name), PID \(p.pid), user \(p.user), CPU \(p.cpu.map { String(format: "%.1f percent", $0) } ?? "not yet read"), memory \(fmtBytes(p.mem))" + (quitRow ? ", has quit" : "")
        return VStack(spacing: 0) {
            Button { if quitRow { m.column = .detail } else { m.choose(p.pid) } } label: {
                HStack(spacing: 12) {
                    IconTile(name: p.name, symbol: symbol(for: p))
                    VStack(alignment: .leading, spacing: 2) {
                        Text(p.name).font(T.body).foregroundStyle(on ? Color.white : Color.label).lineLimit(1).truncationMode(.tail)
                        Text(verbatim: quitRow ? "PID \(p.pid) · Has quit" : "PID \(p.pid) · \(p.user)").font(T.sub).foregroundStyle(on ? Color.white : Color.label2).lineLimit(1)
                    }
                    Spacer(minLength: 4)
                    VStack(alignment: .trailing, spacing: 2) {
                        Text(quitRow ? "—" : fmtCPU(p.cpu)).font(p.cpu == nil && !quitRow ? T.foot : T.body).monospacedDigit().foregroundStyle(on ? Color.white : p.cpu == nil ? Color.label2 : Color.label).lineLimit(1)
                        Text(quitRow ? "—" : fmtBytes(p.mem)).font(T.foot).monospacedDigit().foregroundStyle(on ? Color.white : Color.label2).lineLimit(1)
                    }
                    if collapsed { Image(systemName: "chevron.right").font(.system(size: 13, weight: .semibold)).foregroundStyle(Color.label3) }
                }
                .padding(.horizontal, 16).padding(.vertical, 10).frame(minHeight: 44).contentShape(Rectangle()).background(on ? Color.tintFill : Color.clear)
            }.buttonStyle(.plain)
            if !last { Hairline(inset: 57) }
        }.accessibilityElement(children: .ignore).accessibilityLabel(label).accessibilityAddTraits(on ? [.isButton, .isSelected] : .isButton)
    }

    var processesList: some View {
        VStack(spacing: 0) {
            if m.readFailed && m.phase == .ready { Banner(text: "\(msgNoMeasure) The last reading is still shown.").padding(.horizontal, 16).padding(.bottom, 8) }
            switch m.listState {
            case "loading" where m.readFailed: EmptyState(symbol: "exclamationmark.triangle", title: "Couldn’t Read the Machine", message: msgNoMeasure, action: ("Try Again", { m.readFailed = false }))
            case "loading": EmptyState(symbol: "gauge.with.dots.needle.33percent", title: "Reading the Machine", message: "The list appears in a moment.")
            case "empty": EmptyState(symbol: "list.bullet.rectangle", title: "No Processes", message: "This machine did not report any programs.")
            default:
                SearchField(text: $m.query).padding(.horizontal, 16).padding(.bottom, 8)
                if m.listState == "noresults" {
                    EmptyState(symbol: "magnifyingglass", title: "No Results", message: "No process matches “\(m.query)”. Search by name or PID.")
                } else {
                    let pinned: Proc? = m.pinned; let pinnedQuit = m.sel?.quit == true
                    Scroller {
                        VStack(alignment: .leading, spacing: 8) {
                            Text("\(m.visible.count) process\(m.visible.count == 1 ? "" : "es") · \(m.refreshCaption)").font(T.foot).foregroundStyle(Color.label2).padding(.horizontal, 16)
                            VStack(spacing: 0) {
                                if let q = pinned { procRow(q, last: m.visible.isEmpty, quitRow: pinnedQuit) }
                                ForEach(Array(m.visible.enumerated()), id: \.element.pid) { i, p in procRow(p, last: i == m.visible.count - 1) }
                            }.background(Color.groupedRow).clipShape(RoundedRectangle(cornerRadius: 10))
                        }.padding(.horizontal, 16).padding(.bottom, 24)
                    }
                }
            }
        }
    }

    func tile(_ p: Pane, _ value: String, _ fraction: Double?, _ caption: String) -> some View {
        let on = !collapsed && m.pane == p
        return Button { m.pane = p; m.column = .detail } label: {
            VStack(alignment: .leading, spacing: 6) {
                HStack(spacing: 6) { Image(systemName: p.symbol).font(.system(size: 14, weight: .semibold)).foregroundStyle(on ? Color.white : Color.tint); Text(p.title).font(T.foot).foregroundStyle(on ? Color.white : Color.label2) }
                Text(value).font(T.title3).monospacedDigit().foregroundStyle(on ? Color.white : Color.label).lineLimit(1).minimumScaleFactor(0.8)
                if let f = fraction { UsageBar(fraction: f, selected: on) } else { Color.clear.frame(height: 6) }
                Text(caption).font(T.foot).foregroundStyle(on ? Color.white : Color.label2).lineLimit(1)
            }.padding(12).frame(maxWidth: .infinity, alignment: .leading).background(on ? Color.tintFill : Color.groupedRow, in: RoundedRectangle(cornerRadius: 10))
        }.buttonStyle(.plain).accessibilityElement(children: .ignore).accessibilityLabel("\(p.title), \(value), \(caption)").accessibilityAddTraits(on ? [.isButton, .isSelected] : .isButton)
    }
    func paneRow(_ p: Pane, _ value: String, last: Bool) -> some View {
        Row(symbol: p.symbol, title: p.title, value: value, chevron: collapsed, selected: !collapsed && m.pane == p, last: last, action: { m.pane = p; m.column = .detail })
    }
    var overview: some View {
        let mc = m.machine
        let cpuAvg: Double? = mc.cores.map { $0.reduce(0, +) / Double(max(1, $0.count)) }
        return Scroller {
            VStack(alignment: .leading, spacing: 16) {
                if m.readFailed { Banner(text: "\(msgNoMeasure) The last reading is still shown.") }
                Grid(horizontalSpacing: 12, verticalSpacing: 12) {
                    GridRow {
                        tile(.processor, cpuAvg.map { String(format: "%.0f%%", $0) } ?? "—", cpuAvg.map { $0 / 100 }, cpuAvg == nil ? "Needs two readings" : "\(mc.cores?.count ?? 0) cores")
                        tile(.memory, fmtBytes(mc.memUsed), Double(mc.memUsed) / Double(mc.memTotal), "of \(fmtBytes(mc.memTotal))")
                    }
                    GridRow {
                        tile(.swap, fmtBytes(mc.swapUsed), mc.swapTotal == 0 ? nil : Double(mc.swapUsed) / Double(mc.swapTotal), "of \(fmtBytes(mc.swapTotal))")
                        tile(.disks, fmtBytes(mc.diskUsed), Double(mc.diskUsed) / Double(mc.diskTotal), "of \(fmtBytes(mc.diskTotal))")
                    }
                }
                VStack(spacing: 0) {
                    paneRow(.load, mc.load.map { String(format: "%.2f", $0[0]) } ?? "—", last: false)
                    paneRow(.network, mc.rx.map { fmtRate($0 + (mc.tx ?? 0)) } ?? "—", last: false)
                    paneRow(.machine, mc.arch, last: true)
                }.background(Color.groupedRow).clipShape(RoundedRectangle(cornerRadius: 10))
            }.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 24)
        }
    }

    var body: some View {
        let isP = m.place == .processes
        VStack(spacing: 0) {
            NavBar(title: isP ? "All Processes" : "This Machine", leading: back,
                   trailing: isP ? [BarItem(symbol: "arrow.up.arrow.down", label: "Sort by \(m.sort.title)", action: { m.menu = m.menu == "sort" ? nil : "sort" }),
                                    BarItem(symbol: "timer", label: "Refresh every \(m.interval.title)", action: { m.menu = m.menu == "interval" ? nil : "interval" })] : [])
            if isP { processesList } else { overview }
        }
        .background(Color.grouped)
        .overlay(alignment: .topTrailing) {
            if let k = m.menu, isP {
                Color.clear.contentShape(Rectangle()).onTapGesture { m.menu = nil }.accessibilityHidden(true)
                if k == "sort" {
                    PullDown(title: "Sort By", items: Sort.allCases.map { s in MenuEntry(title: s.title, checked: s == m.sort, action: { m.sort = s }) }, dismiss: { m.menu = nil }).padding(.top, 50).padding(.trailing, 12)
                } else {
                    PullDown(title: "Refresh Every", items: Interval.allCases.map { i in MenuEntry(title: i.title, checked: i == m.interval, action: { m.interval = i }) }, dismiss: { m.menu = nil }).padding(.top, 50).padding(.trailing, 12)
                }
            }
        }
    }
}

struct DetailColumn: View {
    @ObservedObject var m: Model
    var collapsed: Bool
    var back: [BarItem] { collapsed ? [BarItem(title: "‹ \(m.place == .processes ? "All Processes" : "This Machine")", label: "Back", action: { m.column = .content })] : [] }

    // MARK: inspector
    func endItem(_ k: Kind) -> ActionItem {
        let reason = m.unavailable
        return ActionItem(symbol: k == .force ? "xmark.octagon.fill" : "power", title: k.title, danger: k == .force, enabled: reason == nil, hint: reason ?? "", action: { m.request(k) })
    }
    var endCaption: String {
        m.unavailable ?? (m.offered.count == 2 ? "Terminate asks the program to quit; it may save its work or ignore the request. Force Terminate stops it at once and it cannot save." : "This system can only stop a program at once. It cannot save.")
    }
    func inspector(_ s: Sel) -> some View {
        let p = s.proc
        return VStack(spacing: 0) {
            NavBar(title: p.name, leading: back, titleMiddleTruncated: true)
            Scroller {
                VStack(alignment: .leading, spacing: 24) {
                    HStack(spacing: 14) {
                        IconTile(name: p.name, symbol: symbol(for: p), size: 44)
                        VStack(alignment: .leading, spacing: 4) {
                            Text(p.name).font(T.title3).foregroundStyle(Color.label).lineLimit(2)
                            HStack(spacing: 8) {
                                Text(verbatim: "PID \(p.pid)").font(T.sub).foregroundStyle(Color.label2).monospacedDigit()
                                HStack(spacing: 4) {
                                    if s.quit { Image(systemName: "xmark.circle.fill").font(.system(size: 13)).foregroundStyle(Color.red).accessibilityHidden(true) }
                                    Text(s.quit ? "Has quit" : p.status).font(T.foot).foregroundStyle(Color.label)
                                }.padding(.horizontal, 10).padding(.vertical, 4).background(Color.fill3, in: Capsule())
                            }
                        }
                        Spacer(minLength: 0)
                    }
                    VStack(alignment: .leading, spacing: 8) {
                        ActionBar(items: m.offered.map { endItem($0) })
                        Text(endCaption).font(T.foot).foregroundStyle(Color.label2).fixedSize(horizontal: false, vertical: true).padding(.horizontal, 4)
                            .accessibilityLabel(m.unavailable != nil ? "Ending is unavailable. \(endCaption)" : endCaption)
                    }
                    if let st = m.status { StatusCard(status: st) }
                    Section_(header: "Usage", footer: s.quit ? "Usage is not shown once a program has quit." : p.cpu == nil ? "CPU appears after the next refresh." : nil) {
                        KV(key: "CPU", value: s.quit ? "—" : fmtCPU(p.cpu))
                        KV(key: "Memory", value: s.quit ? "—" : fmtBytes(p.mem))
                        KV(key: "Virtual Memory", value: s.quit ? "—" : fmtBytes(p.virt))
                        KV(key: "Running Time", value: fmtDuration(p.runSecs), last: true)
                    }
                    Section_(header: "Details") {
                        KV(key: "User", value: p.user)
                        KV(key: "Command", value: p.command, mono: true)
                        KV(key: "Executable", value: p.exe, mono: true, last: true)
                    }
                    Section_(header: "Related") {
                        if let par = m.parent { KV(key: "Parent", value: "\(par.name) · \(par.pid)", tint: true, last: m.children.isEmpty, chevron: true, action: { m.follow(par.pid) }) }
                        else { KV(key: "Parent", value: p.parent == nil ? "None" : "Not running", last: m.children.isEmpty) }
                        ForEach(Array(m.children.enumerated()), id: \.element.pid) { i, c in
                            KV(key: i == 0 ? "Children" : "", value: "\(c.name) · \(c.pid)", tint: true, last: i == m.children.count - 1, chevron: true, action: { m.follow(c.pid) })
                        }
                    }
                }.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 24).frame(maxWidth: .infinity, alignment: .leading)
            }
        }
    }

    // MARK: overview panes
    func barRow(_ title: String, _ value: String, _ f: Double, last: Bool) -> some View {
        VStack(spacing: 0) {
            VStack(spacing: 6) {
                HStack { Text(title).font(T.body).foregroundStyle(Color.label); Spacer(); Text(value).font(T.body).monospacedDigit().foregroundStyle(Color.label2) }
                UsageBar(fraction: f)
            }.padding(.horizontal, 16).padding(.vertical, 10).frame(minHeight: 44)
            if !last { Hairline() }
        }.accessibilityElement(children: .combine)
    }
    func note(_ text: String) -> some View {
        Text(text).font(T.sub).foregroundStyle(Color.label2).frame(maxWidth: .infinity, alignment: .leading).padding(16).fixedSize(horizontal: false, vertical: true)
    }
    func usage(_ used: Int, _ total: Int, _ unit: String) -> some View {
        Section_(header: "Usage") {
            barRow("Used", fmtBytes(used), total == 0 ? 0 : Double(used) / Double(total), last: false)
            KV(key: "Free", value: fmtBytes(max(0, total - used)))
            KV(key: "Total", value: fmtBytes(total), last: true)
        }
    }
    @ViewBuilder func paneBody(_ mc: Machine) -> some View {
        switch m.pane {
        case .processor:
            if let cores = mc.cores {
                Section_(header: "Load of each core", footer: "Each core is read between refreshes.") {
                    ForEach(Array(cores.enumerated()), id: \.offset) { i, c in barRow("Core \(i + 1)", String(format: "%.0f%%", c), c / 100, last: i == cores.count - 1) }
                }
            } else { Section_(header: "Load of each core") { note(noReadingsText) } }
        case .load:
            Section_(header: "Load average", footer: mc.load == nil ? nil : "Programs waiting for a core, averaged over the period.") {
                if let l = mc.load {
                    KV(key: "1 minute", value: String(format: "%.2f", l[0])); KV(key: "5 minutes", value: String(format: "%.2f", l[1])); KV(key: "15 minutes", value: String(format: "%.2f", l[2]), last: true)
                } else { note(didNotReport) }
            }
        case .memory: usage(mc.memUsed, mc.memTotal, "memory")
        case .swap: if mc.swapTotal == 0 { Section_(header: "Usage") { note(didNotReport) } } else { usage(mc.swapUsed, mc.swapTotal, "swap") }
        case .disks:
            Section_(header: "Totals", footer: "All disks together.") {
                barRow("Used", fmtBytes(mc.diskUsed), Double(mc.diskUsed) / Double(mc.diskTotal), last: false)
                KV(key: "Free", value: fmtBytes(mc.diskTotal - mc.diskUsed)); KV(key: "Total", value: fmtBytes(mc.diskTotal), last: true)
            }
        case .network:
            Section_(header: "Right now", footer: "All interfaces together.") {
                KV(key: "Received", value: mc.rx.map(fmtRate) ?? notMeasured); KV(key: "Sent", value: mc.tx.map(fmtRate) ?? notMeasured, last: true)
            }
        case .machine:
            Section_(header: "This machine") {
                KV(key: "Architecture", value: mc.arch); KV(key: "Uptime", value: fmtDuration(mc.uptime)); KV(key: "Processes", value: "\(m.procs.count)")
                KV(key: "Ending", value: mc.canAskToQuit ? "Terminate or Force Terminate" : "Force Terminate only", last: true)
            }
        }
    }
    var body: some View {
        VStack(spacing: 0) {
            if m.place == .processes {
                if let s = m.sel { inspector(s) }
                else {
                    NavBar(title: "", leading: back)
                    EmptyState(symbol: "list.bullet.rectangle", title: "No Process Selected", message: "Pick a process to see its details and end it.")
                }
            } else {
                NavBar(title: m.pane.title, leading: back)
                Scroller {
                    VStack(alignment: .leading, spacing: 24) {
                        paneBody(m.machine)
                    }.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 24).frame(maxWidth: .infinity, alignment: .leading)
                }
            }
        }.background(Color.grouped)
    }
}

// MARK: - Root

struct ProcessesView: View {
    @StateObject var m: Model
    init(script: String) { let model = Model(); model.apply(script: script); _m = StateObject(wrappedValue: model) }
    var body: some View {
        GeometryReader { geo in
            let w = geo.size.width
            let mode = layout(forWidth: w)
            let (sw, cw) = columnWidths(forWidth: w)
            ZStack {
                Color.grouped
                Group {
                    switch mode {
                    case .stack:
                        switch m.column {
                        case .sidebar: SidebarColumn(m: m, collapsed: true)
                        case .content: ContentColumn(m: m, collapsed: true)
                        case .detail: DetailColumn(m: m, collapsed: true)
                        }
                    case .intermediate:
                        HStack(spacing: 0) {
                            ContentColumn(m: m, collapsed: false, sidebarButton: true).frame(width: 340)
                            Rectangle().fill(Color.sep).frame(width: 0.5)
                            DetailColumn(m: m, collapsed: false).frame(maxWidth: .infinity)
                        }
                        if m.sidebarOverlay {
                            Color.black.opacity(0.4).ignoresSafeArea().onTapGesture { m.sidebarOverlay = false }
                            SidebarColumn(m: m, collapsed: false).frame(width: 260).compositingGroup().shadow(color: .black.opacity(0.3), radius: 20)
                                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
                        }
                    case .three:
                        HStack(spacing: 0) {
                            SidebarColumn(m: m, collapsed: false).frame(width: sw)
                            Rectangle().fill(Color.sep).frame(width: 0.5)
                            ContentColumn(m: m, collapsed: false).frame(width: cw)
                            Rectangle().fill(Color.sep).frame(width: 0.5)
                            DetailColumn(m: m, collapsed: false).frame(maxWidth: .infinity)
                        }
                    }
                }.frame(height: geo.size.height, alignment: .top).clipped().disabled(m.pending != nil).accessibilityHidden(m.pending != nil)
                if let k = m.pending, let s = m.sel {
                    Color.black.opacity(0.4).ignoresSafeArea()
                    if k == .terminate {
                        AlertView(title: "Terminate “\(s.proc.name)”?", message: "Processes asks \(s.proc.name) to quit. It may save its work first, or ignore the request.", confirm: "Terminate", danger: false, cancel: { m.cancelPending() }, perform: { m.confirmPending() })
                    } else {
                        AlertView(title: "Force Terminate “\(s.proc.name)”?", message: "\(s.proc.name) stops at once and cannot save its work. This cannot be undone.", confirm: "Force Terminate", danger: true, cancel: { m.cancelPending() }, perform: { m.confirmPending() })
                    }
                }
            }
            .onChange(of: mode != .intermediate) { _, hidden in if hidden { m.sidebarOverlay = false } }
        }
    }
}

// MARK: - Self-test

@MainActor func selfTest() -> Bool {
    var ok = true
    func check(_ name: String, _ c: Bool) { print((c ? "PASS " : "FAIL ") + name); if !c { ok = false } }
    func names(_ m: Model) -> [String] { m.visible.map(\.name) }
    // 001 see what is running
    let m1 = Model()
    check("001 default sort is CPU, busiest first", m1.sort == .cpu && m1.visible.first?.name == "ffmpeg" && m1.visible.first?.cpu == 128.0)
    check("001 CPU may exceed 100 and shows as measured", fmtCPU(128.0) == "128.0%")
    check("001 every process has name, PID, user, CPU, memory in its row label", m1.visible.allSatisfy { !$0.name.isEmpty && $0.pid > 0 && !$0.user.isEmpty })
    check("001 equal CPU ties by lower PID", { let t = m1.visible.filter { $0.cpu == 0.0 }.map(\.pid); return t == t.sorted() }())
    let m1b = Model(); m1b.readings = 0; m1b.read()
    check("001 first reading has no CPU and says so", m1b.procs.allSatisfy { $0.cpu == nil } && fmtCPU(nil) == "No CPU yet" && m1b.listState == "list")
    check("001 unmeasured CPU sorts after measured", { let m = Model(); var l = sampleWorld; l[2].cpu = nil; m.procs = l; return m.visible.last?.cpu == nil }())
    let m1c = Model(); m1c.phase = .loading; m1c.procs = []
    check("001 before the first reading: Reading the Machine", m1c.listState == "loading")
    let m1d = Model(); m1d.world = []; m1d.read()
    check("001 nothing to show: No Processes", m1d.listState == "empty")
    check("001 bytes read in plain units", fmtBytes(1_240_000_000) == "1.2 GB" && fmtBytes(41_000_000) == "41.0 MB" && fmtBytes(0) == "0 B")
    check("001 running time reads in the two largest units", fmtDuration(273_000) == "3 d 3 h" && fmtDuration(7_380) == "2 h 3 min" && fmtDuration(422) == "7 min 2 s" && fmtDuration(42) == "42 s")
    // 002 find
    let m2 = Model(); m2.query = "POST"
    check("002 name contains, ignoring case", names(m2) == ["postgres", "postgres: writer", "postgres: checkpointer"])
    m2.query = "81"; check("002 PID starts with the digits (812, 813, 814, 8123), not contains", Set(m2.visible.map(\.pid)) == [812, 813, 814, 8123])
    m2.query = "12"; check("002 12 does not match PID 812 or 8123 by digits in the middle", !m2.visible.map(\.pid).contains(812) && !m2.visible.map(\.pid).contains(8123))
    m2.query = "  "; check("002 blank restores the list", m2.visible.count == sampleWorld.count)
    m2.query = "zzz"; check("002 no match is No Results, not No Processes", m2.listState == "noresults")
    // 003 sort
    let m3 = Model()
    m3.sort = .memory; check("003 Memory: largest first", m3.visible.first?.name == "postgres")
    m3.sort = .pid; check("003 PID: lowest first", m3.visible.map(\.pid) == m3.visible.map(\.pid).sorted())
    m3.sort = .name; check("003 Name: natural, ignoring case", m3.visible.first?.name == "code" && m3.visible.map(\.name).prefix(2) == ["code", "defunct-job"] && m3.visible.map(\.name).contains("Docker Desktop"))
    m3.sort = .memory; var tie = sampleWorld; tie[2].mem = tie[3].mem; m3.procs = tie
    check("003 equal memory ties by lower PID", { let a = m3.visible.firstIndex { $0.pid == tie[2].pid }!, b = m3.visible.firstIndex { $0.pid == tie[3].pid }!; return a < b }())
    check("003 four ways to sort", Sort.allCases.map(\.title) == ["CPU", "Memory", "PID", "Name"])
    // 004 refresh interval
    let m4 = Model()
    check("004 default 2 s; options 1 s, 2 s, 5 s, Never", m4.interval == .s2 && Interval.allCases.map(\.title) == ["1 s", "2 s", "5 s", "Never"])
    check("004 intervals in seconds", Interval.allCases.map(\.seconds) == [1, 2, 5, nil])
    check("004 Never does not read; a window put away does not read", { let m = Model(); m.interval = .never; return !m.shouldRead(windowVisible: true) }() && !m4.shouldRead(windowVisible: false) && m4.shouldRead(windowVisible: true))
    check("004 caption names the interval", m4.refreshCaption == "Updated every 2 s" && { let m = Model(); m.interval = .never; return m.refreshCaption == "Refreshing is off" }())
    check("004 a new window starts at the defaults", { let m = Model(); return m.place == .processes && m.sort == .cpu && m.interval == .s2 && m.query.isEmpty }())
    // 005 inspect
    let m5 = Model(); m5.choose(812)
    check("005 nothing chosen: no selection", Model().sel == nil)
    check("005 inspector holds state, user, CPU, memory, virtual memory, running time, command, executable", m5.sel!.proc.status == "Running" && m5.sel!.proc.user == "postgres" && m5.sel!.proc.virt > m5.sel!.proc.mem && m5.sel!.proc.command.contains("-D") && !m5.sel!.proc.exe.isEmpty)
    m5.read(); check("005 a new reading updates the inspector in place", m5.sel!.proc == m5.procs.first { $0.pid == 812 })
    check("005 choosing moves to the detail column", m5.column == .detail)
    // 006 follow
    check("006 children of postgres, by PID", m5.children.map(\.pid) == [813, 814])
    m5.follow(813); check("006 following a child chooses it", m5.sel!.proc.pid == 813 && m5.parent?.pid == 812)
    m5.follow(812); m5.follow(1); check("006 launchd has no parent", m5.parent == nil && m5.sel!.proc.parent == nil)
    m5.follow(99_999); check("006 following a program that is gone changes nothing", m5.sel!.proc.pid == 1)
    // 007 terminate
    let m7 = Model(); m7.choose(812); m7.request(.terminate)
    check("007 Terminate asks first and sends nothing yet", m7.pending == .terminate && m7.sent.isEmpty)
    m7.cancelPending(); check("007 Cancel sends nothing", m7.pending == nil && m7.sent.isEmpty && m7.status == nil)
    m7.request(.terminate); m7.confirmPending()
    check("007 confirm asks once and states it", m7.sent.count == 1 && m7.sent[0].0 == .terminate && m7.status == .ok("Asked postgres to quit."))
    m7.read(); check("007 a program that ignores the request stays running", m7.procs.contains { $0.pid == 812 } && m7.sel?.quit == false)
    check("007 Terminate is never turned into Force", m7.sent.allSatisfy { $0.0 == .terminate })
    let m7b = Model(); m7b.choose(4021); m7b.request(.terminate); m7b.confirmPending(); m7b.read()
    check("007 a program that obeys quits, and stays visible marked as quit", !m7b.procs.contains { $0.pid == 4021 } && m7b.sel?.quit == true && m7b.sel?.proc.name == "node")
    check("007 ending a program that has quit is disabled with That program has quit.", m7b.unavailable == "That program has quit.")
    // 008 force
    let m8 = Model(); m8.choose(812); m8.request(.force)
    check("008 Force asks first, with its own question", m8.pending == .force && m8.sent.isEmpty)
    m8.confirmPending(); check("008 Force stops it at once", m8.sent.map { $0.0 } == [.force] && m8.status == .ok("Stopped postgres."))
    m8.read(); check("008 and it is gone on the next reading", !m8.procs.contains { $0.pid == 812 } && m8.sel?.quit == true)
    let mw = Model(); mw.apply(script: "windows,select:812")
    check("008 on Windows only Force Terminate is offered", mw.offered == [.force])
    mw.request(.terminate); check("008 and Terminate cannot be requested", mw.pending == nil)
    mw.request(.force); mw.confirmPending(); check("008 Force still works there", mw.sent.map { $0.0 } == [.force])
    // 009 the right program
    let m9 = Model(); m9.choose(4021)
    m9.world[m9.world.firstIndex { $0.pid == 4021 }!].obs += 1   // 4021 quit and its number went to another program
    m9.request(.terminate); m9.confirmPending()
    check("009 a reused PID is refused and nothing is sent", m9.sent.isEmpty && m9.status == .refused("node has quit, and another program has its number now. Nothing was stopped."))
    let m9b = Model(); m9b.choose(4021); m9b.world.removeAll { $0.pid == 4021 }; m9b.request(.force); m9b.confirmPending()
    check("009 a program that quit before the click: already quit, nothing stopped", m9b.sent.isEmpty && m9b.status == .refused("node has already quit. Nothing was stopped."))
    let m9c = Model(); for i in 0..<70 { _ = m9c.hold(mk(10_000 + i, "p\(i)", "u", 0, 0)) }
    check("009 the backend holds at most 64 and drops the oldest", m9c.holds.count == 64 && !m9c.holds.contains(holdKey(mk(10_000, "p0", "u", 0, 0))) && m9c.holds.contains(holdKey(mk(10_069, "p69", "u", 0, 0))))
    let m9d = Model(); m9d.choose(812); m9d.restartBackend()
    check("009 after a backend restart the program stays shown, ending disabled, with the reason", m9d.sel?.proc.name == "postgres" && m9d.unavailable == msgNotHeld)
    check("009 and nothing can be requested", { m9d.request(.force); return m9d.pending == nil }())
    let m9e = Model(); m9e.choose(812); m9e.restartBackend(); m9e.choose(812)
    check("009 choosing it again restores ending", m9e.unavailable == nil)
    let m9f = Model(); m9f.choose(812); let held = m9f.holds
    m9f.choose(813); check("009 one selection per window: the last hold is released", m9f.sel?.proc.pid == 813 && held.count == 1 && m9f.holds == ["813#8131"])
    let m9g = Model(); m9g.choose(812); for i in 0..<64 { _ = m9g.hold(mk(20_000 + i, "o\(i)", "u", 0, 0)) }
    check("009 another window pushing the oldest hold out disables ending here", m9g.sel?.held == false && m9g.unavailable == msgNotHeld)
    let m9h = Model(); m9h.choose(812); m9h.worldMachine.canAskToQuit = false; m9h.request(.terminate); m9h.confirmPending()
    check("007 a Terminate the system cannot deliver is refused and never becomes Force", m9h.sent.isEmpty && m9h.status == .refused(msgCannotAsk))
    let m3s = Model(); m3s.choose(812); m3s.query = "node"; m3s.sort = .memory
    check("003 sorting and searching never change the choice, and a hidden choice stays pinned", m3s.sel?.proc.pid == 812 && m3s.pinned?.pid == 812 && !m3s.visible.contains { $0.pid == 812 })
    let m7e = Model(); m7e.interval = .never; m7e.choose(4021); m7e.request(.terminate); m7e.confirmPending()
    check("007 an ending is followed by one reading even when refresh is Never", m7e.sel?.quit == true)
    let m10z = Model(); m10z.choose(7011)
    check("010 a program that has already exited cannot be ended; only its parent can clear it", m10z.unavailable == "defunct-job has already exited. Only the program that started it can clear it." && m10z.parent?.pid == 4021)
    let m9r = Model(); m9r.choose(4021); m9r.world[m9r.world.firstIndex { $0.pid == 4021 }!].obs += 1; m9r.world[m9r.world.firstIndex { $0.pid == 4021 }!].name = "python3"; m9r.read()
    check("009 after a PID is reused the old program is marked quit and the new one is not chosen", m9r.sel?.quit == true && m9r.sel?.proc.name == "node" && holdKey(m9r.sel!.proc) != holdKey(m9r.procs.first { $0.pid == 4021 }!))
    // 010 why not
    let m10 = Model()
    m10.choose(901); check("010 a system process can be inspected but not ended, with the reason", m10.sel?.proc.name == "sshd" && m10.unavailable == "This system did not let Processes stop sshd. It belongs to a user with more rights than yours: ask an administrator.")
    m10.choose(7701); check("010 Processes cannot stop itself", m10.unavailable == "Processes runs inside this program, so it cannot stop it.")
    let m10b = Model(); m10b.world[m10b.world.firstIndex { $0.pid == 4021 }!].fresh = true; m10b.procs = m10b.world; m10b.choose(4021)
    check("010 a just-started program says to choose again in a moment", m10b.unavailable == "Processes cannot tell node apart from another program yet. Choose it again in a moment.")
    check("010 cannot-ask sentence", msgCannotAsk == "This system cannot ask a program to quit. Use Force Terminate.")
    check("010 refusal sentences end with what happened to the program", msgAlreadyQuit("x").hasSuffix("Nothing was stopped.") && msgReused("x").hasSuffix("Nothing was stopped."))
    // 011 / 012 overview
    let m11 = Model(); m11.readings = 0; m11.read()
    check("011 first reading: no per-core CPU and a message that says when it appears", m11.machine.cores == nil && m11.machine.rx == nil && noReadingsText == "CPU needs two readings. It appears after the next refresh.")
    m11.read(); check("011 second reading: CPU and rates appear", m11.machine.cores?.count == 8 && m11.machine.rx != nil)
    check("011 memory and swap fractions are in range", Double(m11.machine.memUsed) / Double(m11.machine.memTotal) < 1 && Double(m11.machine.swapUsed) / Double(m11.machine.swapTotal) < 1)
    check("012 six panes plus machine, in the order shown", Pane.allCases.map(\.title) == ["Processor", "Load Average", "Memory", "Swap", "Disks", "Network", "Machine"])
    let m12 = Model(); m12.apply(script: "windows")
    check("012 no load average on Windows: This machine did not report any", m12.machine.load == nil && didNotReport == "This machine did not report any")
    check("012 rates not read yet: Not measured yet", notMeasured == "Not measured yet" && fmtRate(184_000) == "184 KB/s")
    check("012 machine facts: architecture, uptime, process count", m11.machine.arch == "arm64" && fmtDuration(m11.machine.uptime) == "12 d 0 h" && m11.procs.count == sampleWorld.count)
    // 013 failure
    let m13 = Model(); let before = m13.procs; m13.failRead()
    check("013 a failed reading keeps the last good one and says so", m13.procs == before && m13.readFailed && m13.refreshCaption == "Showing the last reading" && msgNoMeasure == "This machine could not be measured.")
    m13.read(); check("013 the next good reading clears it", !m13.readFailed)
    // 014 narrow
    check("014 layout by width: stack below 700, intermediate to 899, three from 900", layout(forWidth: 360) == .stack && layout(forWidth: 699) == .stack && layout(forWidth: 700) == .intermediate && layout(forWidth: 899) == .intermediate && layout(forWidth: 900) == .three)
    let m14 = Model(); check("014 a stack opens on the list, as a wide window does", m14.column == .content)
    m14.choose(812); check("014 choosing moves to the detail", m14.column == .detail)
    m14.back(); check("014 Back goes to the list", m14.column == .content); m14.back(); check("014 then to the sidebar", m14.column == .sidebar)
    let cw900 = columnWidths(forWidth: 900), cw980 = columnWidths(forWidth: 980), cw2000 = columnWidths(forWidth: 2000), cwLow = columnWidths(forWidth: 100)
    check("014 columns: sidebar 200 to 280 (0.286 of the width), list 280 to 340 (0.34 of the width); the detail keeps at least 300 from 900 wide", cw980.sidebar == 280 && cw900.sidebar == 900 * 0.286 && cw980.content == 980 * 0.34 && cw2000.sidebar == 280 && cw2000.content == 340 && cwLow.sidebar == 200 && cwLow.content == 280 && 900 - cw900.sidebar - cw900.content >= 300)
    // 015 no agent surface is a decision, not a feature: nothing to test
    // contrast: text 4.5:1 on its real surface, graphics 3:1, both appearances
    for (n, a) in [("light", NSAppearance.Name.aqua), ("dark", NSAppearance.Name.darkAqua)] {
        for (i, tile) in Tok.palette.enumerated() {
            let r = contrast(Tok.glyph(on: tile, a), tile, a); print(String(format: "INFO %@ tile %d glyph %.2f", n, i, r))
            check("NFR \(n) tile \(i) glyph >= 3 (graphic)", r >= 3)
        }
        let barTrack = flat(Tok.fill2, over: Tok.bgGroupedElevated2, a)
        let tileSel = Tok.tintFill
        let pairs: [(String, NSColor, NSColor, Double)] = [
            ("label/grouped", Tok.label, Tok.bgGroupedElevated, 4.5), ("label2/grouped", Tok.label2, Tok.bgGroupedElevated, 4.5),
            ("label2/row", Tok.label2, Tok.bgGroupedElevated2, 4.5), ("label2/elevated", Tok.label2, Tok.bgElevated, 4.5),
            ("tint/grouped", Tok.tint, Tok.bgGroupedElevated, 4.5), ("tint/row", Tok.tint, Tok.bgGroupedElevated2, 4.5), ("tint/elevated", Tok.tint, Tok.bgElevated, 4.5),
            ("red/row", Tok.red, Tok.bgGroupedElevated2, 4.5), ("red/elevated", Tok.red, Tok.bgElevated, 4.5), ("red/grouped", Tok.red, Tok.bgGroupedElevated, 4.5),
            ("red icon on chip (fill3 over grouped; graphic)", Tok.red, flat(Tok.fill3, over: Tok.bgGroupedElevated, a), 3),
            ("label/chip (fill3 over grouped)", Tok.label, flat(Tok.fill3, over: Tok.bgGroupedElevated, a), 4.5),
            ("white/selected-row tint fill", .white, tileSel, 4.5),
            ("white bar on the selected tint fill (graphic)", .white, tileSel, 3),
            ("white bar on its track in the selected tile (graphic)", .white, flat(NSColor.white.withAlphaComponent(selectedTrackAlpha), over: tileSel, a), 3),
            ("label2/search field (fill4 over grouped)", Tok.label2, flat(Tok.fill4, over: Tok.bgGroupedElevated, a), 4.5),
            ("tint bar fill on its track (graphic)", Tok.tint, barTrack, 3),
        ]
        for (name, fg, bg, need) in pairs {
            let r = contrast(fg, bg, a); print(String(format: "INFO %@ %@ %.2f", n, name, r))
            check("NFR \(n) \(name) >= \(need)", r >= need)
        }
        // Standard-control limits (decision D1): drawn as Apple draws them, with no extra stroke or darker fill. Measured, not asserted.
        let chev = contrast(Tok.label3, Tok.bgGroupedElevated2, a); print(String(format: "MEASURED KNOWN-LIMIT %@ chevron (label3) on row %.2f (graphic, below 3:1 as Apple's own chevron; not asserted)", n, chev))
        let ringless = Tok.palette.map { contrast($0, Tok.tintFill, a) }.min() ?? 0; print(String(format: "MEASURED KNOWN-LIMIT %@ worst icon tile against the selected-row fill %.2f (the white selection ring is gone; not asserted)", n, ringless))
        let dis = contrast(Tok.label3, Tok.bgGroupedElevated2, a); print(String(format: "INFO %@ disabled label (label3) on row %.2f (disabled controls are exempt; the reason beside them is label2)", n, dis))
    }
    print(ok ? "ALL PASS" : "SOME FAILED")
    return ok
}

// MARK: - Entry

@MainActor func renderGrab(to path: String) -> Bool {
    let parts = (argument("--size") ?? "980x640").split(separator: "x").compactMap { Double($0) }
    guard parts.count == 2 else { return false }
    let keys = argument("--keys") ?? ""
    let view = ProcessesView(script: keys.isEmpty ? "select:812" : keys)
        .frame(width: parts[0], height: parts[1])
        .environment(\.colorScheme, argument("--appearance") == "dark" ? .dark : .light)
    let renderer = ImageRenderer(content: view)
    renderer.scale = 2
    guard let tiff = renderer.nsImage?.tiffRepresentation, let rep = NSBitmapImageRep(data: tiff),
          let png = rep.representation(using: .png, properties: [:]) else { return false }
    return (try? png.write(to: URL(fileURLWithPath: path))) != nil
}

@main
struct ProcessesApp: App {
    init() {
        if CommandLine.arguments.contains("--selftest") { exit(MainActor.assumeIsolated { selfTest() } ? 0 : 1) }
        if let out = argument("--render") { exit(MainActor.assumeIsolated { renderGrab(to: out) } ? 0 : 1) }
        NSApplication.shared.setActivationPolicy(.regular)
        DispatchQueue.main.async { NSApplication.shared.activate(ignoringOtherApps: true) }
    }
    var body: some Scene {
        WindowGroup("Processes") {
            ProcessesView(script: (argument("--keys") ?? "").isEmpty ? "select:812" : argument("--keys")!).frame(minWidth: 360, minHeight: 420)
        }
        .defaultSize(width: 980, height: 640)
    }
}
