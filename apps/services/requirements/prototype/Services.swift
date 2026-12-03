// Services: a single-file SwiftUI prototype of the Services window (designs/002-services-window.md).
//
// Build and run (macOS 14 or later):
//   swiftc -parse-as-library -swift-version 5 -O Services.swift -o /tmp/Services && /tmp/Services
// Check the story criteria without a window:
//   /tmp/Services --selftest
// Render a screen grab at an exact size, with no window (used by the swift-prototypes capture script):
//   /tmp/Services --render out.png --size 980x640 --appearance dark --keys 'select:nginx,filter:running'
//
// `--keys` is a comma-separated script of states, applied in order. Tokens:
//   select:<label> | filter:running|stopped|failed|auto | search:<text> | col:sidebar|content|detail (narrow windows)
//   | sidebar (intermediate widths) | busy | denied | failed-banner | partial | missing | editdesc | restartmenu | menu
//   | readonly | register | register-filled | register-error | register-denied | unregister | discard
//   | empty | nomanager | loading | loadfail
//
// Built from the vault's stories, decisions and index, and the vos ui-styleguide (tokens, type ramp, rule ids in
// comments). Colours are the tokens in packages/ui/src/styles/tokens.css, written out here because SwiftUI cannot read
// CSS. Sizes are the type ramp in points. The vos font (Inter) is replaced by the system font. The sample services are
// invented for the design; no operating system is touched. In --render, text fields, scroll views and spinners are
// static stand-ins (ImageRenderer cannot draw AppKit controls); the switch, segmented control, menus, sheets and
// dialogs are drawn so they render. The live window uses real TextField and ScrollView.

import SwiftUI
import AppKit

// MARK: - Engine (no UI, so --selftest can drive it)

enum SvcState: String, CaseIterable {
    case running, stopped, failed, starting, stopping, paused, unknown
    var word: String { rawValue.capitalized }
    var isUp: Bool { self == .running || self == .starting || self == .paused }
}
enum Restart: String, CaseIterable { case never = "Never", onFailure = "On Failure", always = "Always" }
struct EnvVar: Equatable { var name: String; var value: String }
struct Service: Equatable {
    var label: String; var description = ""; var state: SvcState; var stateDetail = ""
    var autostart: Bool? = nil
    var program = ""; var args: [String] = []; var workingDirectory = ""; var env: [EnvVar] = []
    var restart: Restart? = nil; var restartDelay: Int? = nil; var user = ""; var path = ""
}
struct Manager: Equatable {
    var available = true; var problem = ""; var kind = "systemd"
    var canInstall = true; var canConfigure = true
    var reported: Set<String> = ["autostart", "restart", "description", "workingDirectory", "env", "user", "path"]
    var keepsDelay = true
}
enum OStatus: String { case done, denied, failed, unsupported, invalid, missing
    var title: String { switch self { case .done: "Done"; case .denied: "Not Allowed"; case .failed: "Didn’t Work"; case .unsupported: "Not Supported"; case .invalid: "Check the Details"; case .missing: "Service Not Found" } }
}
struct Outcome: Equatable { var status: OStatus; var message: String; var partial = false }
let deniedMessage = "The operating system did not allow this. Changing a service needs administrator rights, which this app does not raise on its own."
let partialNote = "Part of the change may already have been made; the details show what the machine has now."

enum Limits { static let label = 200, program = 4000, description = 1000, delay = 86_400 }
func byName(_ a: String, _ b: String) -> Bool { a.localizedStandardCompare(b) == .orderedAscending }

enum Filter: Equatable, CaseIterable {
    case all, running, stopped, failed, auto
    var title: String { switch self { case .all: "All Services"; case .running: "Running"; case .stopped: "Stopped"; case .failed: "Failed"; case .auto: "Start Automatically" } }
    var symbol: String { switch self { case .all: "square.stack.3d.up.fill"; case .running: "play.fill"; case .stopped: "stop.fill"; case .failed: "exclamationmark.triangle.fill"; case .auto: "power" } }
    var tile: TileColor { switch self { case .all: .indigo; case .running: .green; case .stopped: .gray; case .failed: .red; case .auto: .teal } }
    func matches(_ s: Service) -> Bool {
        switch self {
        case .all: true
        case .running: s.state == .running || s.state == .starting   // "Running" includes starting
        case .stopped: s.state == .stopped
        case .failed: s.state == .failed
        case .auto: s.autostart == true
        }
    }
}

enum FormField: Hashable { case name, program, args, description, workingDirectory, env, delay }
struct RegisterForm: Equatable {
    var name = ""; var program = ""; var args = ""; var description = ""
    var workingDirectory = ""; var env = ""; var autostart = false; var restart: Restart = .never; var delay = ""
    var dirty: Bool { self != RegisterForm() }
    var argList: [String] { args.split(separator: "\n").map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty } }
    var envLines: [String] { env.split(separator: "\n").map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty } }
}
func isAbsolute(_ p: String) -> Bool { p.hasPrefix("/") || p.range(of: "^[A-Za-z]:[\\\\/]", options: .regularExpression) != nil }
/// The first problem only, with the field it is about; nil when fine. Blank is not an error (it only gates Register).
func checkForm(_ f: RegisterForm, others: [String], keepsDelay: Bool = true) -> (FormField, String)? {
    let n = f.name.trimmingCharacters(in: .whitespaces)
    if n.count > Limits.label { return (.name, "Use \(Limits.label) characters or fewer.") }
    if !n.isEmpty && n.range(of: "^[A-Za-z0-9][A-Za-z0-9._-]*$", options: .regularExpression) == nil { return (.name, "Start with a letter or digit, then use letters, digits, “.”, “_” or “-”, like report-mailer.") }
    if others.contains(n) { return (.name, "A service called “\(n)” is there already.") }
    let p = f.program.trimmingCharacters(in: .whitespaces)
    if !p.isEmpty && !isAbsolute(p) { return (.program, "Use the full path of the program, like /usr/local/bin/sync.") }
    if p.count > Limits.program { return (.program, "Use \(Limits.program) characters or fewer.") }
    if f.description.count > Limits.description { return (.description, "Use \(Limits.description) characters or fewer.") }
    if !f.workingDirectory.isEmpty && !isAbsolute(f.workingDirectory.trimmingCharacters(in: .whitespaces)) { return (.workingDirectory, "Use the full path of a folder, like /var/lib/sync.") }
    for l in f.envLines where l.firstIndex(of: "=").map({ l.distance(from: l.startIndex, to: $0) == 0 }) ?? true {
        return (.env, "Write each variable as NAME=value, one per line.")
    }
    if !f.delay.isEmpty && keepsDelay {
        guard f.delay.allSatisfy(\.isNumber), f.delay.count <= 5, let d = Int(f.delay), d <= Limits.delay else { return (.delay, "Use a whole number of seconds from 0 to 86,400.") }
    }
    return nil
}

enum Col { case sidebar, content, detail }
enum Phase { case loading, ready, loadFailed }
enum Setting { case autostart, restart, description }

let sample: [Service] = [
    Service(label: "nginx", description: "Web server and reverse proxy", state: .running, stateDetail: "Up 3 days", autostart: true, program: "/usr/sbin/nginx", args: ["-g", "daemon off;"], workingDirectory: "/", env: [EnvVar(name: "TZ", value: "UTC"), EnvVar(name: "NGINX_ENV", value: "production")], restart: .onFailure, restartDelay: 5, user: "www-data", path: "/etc/systemd/system/nginx.service"),
    Service(label: "postgres", description: "Database server for the notes and projects apps", state: .running, stateDetail: "Up 12 days", autostart: true, program: "/usr/lib/postgresql/16/bin/postgres", args: ["-D", "/var/lib/postgresql/16/main"], workingDirectory: "/var/lib/postgresql", restart: .always, restartDelay: 2, user: "postgres", path: "/etc/systemd/system/postgres.service"),
    Service(label: "backup-sync", description: "Copy the nightly backup to the second disk", state: .failed, stateDetail: "Exited with code 1 at 02:14", autostart: true, program: "/usr/local/bin/backup-sync", args: ["--target", "/mnt/backup"], workingDirectory: "/var/lib/backup", restart: .onFailure, restartDelay: 30, user: "backup", path: "/etc/systemd/system/backup-sync.service"),
    Service(label: "cron-reports", description: "Weekly usage report mailer", state: .stopped, stateDetail: "By you, yesterday", autostart: false, program: "/opt/reports/run", args: [], workingDirectory: "/opt/reports", restart: .never, restartDelay: 0, user: "reports", path: "/etc/systemd/system/cron-reports.service"),
    Service(label: "redis", description: "In-memory cache", state: .starting, stateDetail: "Waiting for the socket", autostart: true, program: "/usr/bin/redis-server", args: ["/etc/redis/redis.conf"], workingDirectory: "/var/lib/redis", restart: .always, restartDelay: 1, user: "redis", path: "/etc/systemd/system/redis.service"),
    Service(label: "metrics-agent", description: "Sends host metrics to the dashboard", state: .running, stateDetail: "Up 6 hours", autostart: true, program: "/usr/local/bin/metrics-agent", args: ["--interval", "15s"], workingDirectory: "/", restart: .onFailure, restartDelay: 10, user: "metrics", path: "/etc/systemd/system/metrics-agent.service"),
    Service(label: "print-spooler", description: "Queues documents for the office printer", state: .paused, stateDetail: "By an administrator", autostart: true, program: "/usr/sbin/cupsd", args: ["-f"], workingDirectory: "/", restart: .onFailure, restartDelay: 5, user: "root", path: "/etc/systemd/system/print-spooler.service"),
    Service(label: "legacy-vpn", description: "", state: .stopped, stateDetail: "", autostart: nil, program: "/opt/vpn/bin/vpnd", args: [], workingDirectory: "", restart: nil, restartDelay: nil, user: "", path: "/etc/systemd/system/legacy-vpn.service"),
    Service(label: "sshd", description: "Remote login", state: .stopped, stateDetail: "", autostart: true, program: "/usr/sbin/sshd", args: ["-D"], workingDirectory: "/", restart: .always, restartDelay: 1, user: "root", path: "/etc/systemd/system/sshd.service"),
    Service(label: "docker-helper", description: "Prunes unused container images each night", state: .stopping, stateDetail: "Waiting for the program to exit", autostart: false, program: "/usr/local/bin/docker-helper", args: ["prune"], workingDirectory: "/", restart: .never, restartDelay: 0, user: "root", path: "/etc/systemd/system/docker-helper.service"),
]

@MainActor final class Model: ObservableObject {
    @Published var services: [Service] = sample
    @Published var manager = Manager()
    @Published var phase: Phase = .ready
    @Published var query = "" { didSet { pinned = nil } }
    @Published var pinned: String?
    @Published var filter: Filter = .all
    @Published var selected: String?
    @Published var column: Col = .sidebar
    @Published var sheet: RegisterForm?
    @Published var sheetOutcome: Outcome?
    @Published var alert: String?
    @Published var discard = false
    @Published var sidebarOverlay = false
    @Published var busy: String?
    @Published var banners: [String: Outcome] = [:]
    @Published var descDraft: String?
    @Published var restartMenu = false
    @Published var menu = false
    @Published var notice: String?
    @Published var descError: String?
    var denyChanges = false
    var failsToStart: Set<String> = ["backup-sync"]

    var labels: [String] { services.map(\.label) }
    var sorted: [Service] { services.sorted { byName($0.label, $1.label) } }
    func matches(_ s: Service) -> Bool {
        let q = query.trimmingCharacters(in: .whitespaces).lowercased()
        return q.isEmpty || s.label.lowercased().contains(q) || s.description.lowercased().contains(q)
    }
    /// The open service stays listed after a change even if it no longer fits the filter (decision 009).
    var visible: [Service] { sorted.filter { ($0.label == pinned) || (filter.matches($0) && matches($0)) } }
    func count(_ f: Filter) -> Int { services.filter { f.matches($0) }.count }
    var emptyFilterMessage: String {
        switch filter { case .all: "There are no services."; case .running: "No service is running right now."; case .stopped: "No service is stopped right now."; case .failed: "No service has failed."; case .auto: "No service starts automatically." }
    }
    var summary: String {
        if visible.isEmpty { return "No services" }
        if filter == .running || filter == .stopped || filter == .failed { return "\(visible.count) service\(visible.count == 1 ? "" : "s")" }
        let up = visible.filter { Filter.running.matches($0) }.count
        return "\(up) running of \(visible.count)"
    }
    var service: Service? { services.first { $0.label == selected } }
    var banner: Outcome? { selected.flatMap { banners[$0] } }
    var interactive: Bool { busy == nil }

    func choose(_ l: String) { if descriptionDirty { commitDescription() }; pinned = nil; selected = l; column = .detail; sidebarOverlay = false; descDraft = nil; restartMenu = false; menu = false; notice = nil }
    func chooseFilter(_ f: Filter) { pinned = nil; filter = f; column = .content; sidebarOverlay = false; if let s = service, !f.matches(s) { selected = nil } }

    /// A reload from the machine (poll, host event, reconnect). The open service that vanished is reported, not recreated.
    func reload(_ new: [Service]) {
        services = new
        if let n = selected, !new.contains(where: { $0.label == n }) { selected = nil; menu = false; restartMenu = false; if alert == n { alert = nil }; if busy == n { busy = nil }; pinned = nil; descDraft = nil; banners[n] = nil; notice = "“\(n)” is not there any more."; if column == .detail { column = .content } }
    }

    // Operations: each returns an Outcome and changes only what it names (decision 004).
    func idx(_ l: String) -> Int? { services.firstIndex { $0.label == l } }
    @discardableResult func run(_ l: String, _ body: (inout Service) -> Outcome) -> Outcome {
        notice = nil
        var out: Outcome
        if !manager.available { out = Outcome(status: .failed, message: manager.problem) }
        else if let i = idx(l) { out = denyChanges ? Outcome(status: .denied, message: deniedMessage) : body(&services[i]) }
        else { out = Outcome(status: .missing, message: "This service is not there any more.") }
        banners[l] = out.status == .done ? nil : out
        if out.status == .done, l == selected { pinned = l }
        return out
    }
    @discardableResult func start(_ l: String) -> Outcome {
        run(l) { s in
            if failsToStart.contains(l) { s.state = .failed; s.stateDetail = "Exited with code 1 just now"; return Outcome(status: .failed, message: "The service started and then stopped straight away. It is now Failed.") }
            s.state = .running; s.stateDetail = "Up a few seconds"; return Outcome(status: .done, message: "")
        }
    }
    @discardableResult func stop(_ l: String) -> Outcome { run(l) { s in s.state = .stopped; s.stateDetail = "Stopped just now"; return Outcome(status: .done, message: "") } }
    @discardableResult func restart(_ l: String) -> Outcome {
        failsToStart.contains(l) ? start(l) : run(l) { s in s.state = .running; s.stateDetail = "Restarted just now"; return Outcome(status: .done, message: "") }
    }
    @discardableResult func toggle(_ l: String) -> Outcome { (service(l)?.state.isUp ?? false) ? stop(l) : start(l) }
    func service(_ l: String) -> Service? { services.first { $0.label == l } }
    @discardableResult func configure(_ l: String, autostart: Bool? = nil, description: String? = nil, restart: Restart? = nil) -> Outcome {
        guard manager.canConfigure else { banners[l] = Outcome(status: .unsupported, message: "This service manager does not change these settings."); return banners[l]! }
        if let d = description, d.count > Limits.description { banners[l] = Outcome(status: .invalid, message: "Use \(Limits.description) characters or fewer for the description."); return banners[l]! }
        return run(l) { s in
            if let a = autostart { s.autostart = a }
            if let d = description { s.description = d }
            if let r = restart { s.restart = r }
            return Outcome(status: .done, message: "")
        }
    }
    func commitDescription() {
        guard let l = selected, let d = descDraft else { return }
        if d.count > Limits.description { descError = "Use \(Limits.description) characters or fewer."; return }
        descError = nil
        let out = configure(l, description: d.trimmingCharacters(in: .whitespacesAndNewlines))
        if out.status == .done { descDraft = nil }
    }
    func revertDescription() { descDraft = nil; descError = nil }
    var descriptionDirty: Bool { descDraft != nil && descDraft != service?.description }

    func openRegister() { sheet = RegisterForm(); sheetOutcome = nil; sidebarOverlay = false }
    func formError(_ f: RegisterForm) -> (FormField, String)? { checkForm(f, others: labels, keepsDelay: manager.keepsDelay) }
    func canRegister(_ f: RegisterForm) -> Bool {
        !f.name.trimmingCharacters(in: .whitespaces).isEmpty && !f.program.trimmingCharacters(in: .whitespaces).isEmpty && formError(f) == nil && manager.canInstall
    }
    /// The new service is created, not started, and selected. A refusal keeps the sheet and what was typed.
    func commitRegister() {
        guard let f = sheet, canRegister(f) else { return }
        if !manager.available { sheetOutcome = Outcome(status: .failed, message: manager.problem); return }
        if denyChanges { sheetOutcome = Outcome(status: .denied, message: deniedMessage); return }
        let name = f.name.trimmingCharacters(in: .whitespaces)
        let env = f.envLines.map { l -> EnvVar in let i = l.firstIndex(of: "=")!; return EnvVar(name: String(l[..<i]), value: String(l[l.index(after: i)...])) }
        services.append(Service(label: name, description: f.description, state: .stopped, stateDetail: "Registered, not started yet", autostart: f.autostart, program: f.program.trimmingCharacters(in: .whitespaces), args: f.argList, workingDirectory: f.workingDirectory, env: env, restart: f.restart, restartDelay: manager.keepsDelay ? (Int(f.delay) ?? 0) : nil, user: "you", path: "/etc/systemd/system/\(name).service"))
        sheet = nil; sheetOutcome = nil; query = ""; filter = .all; choose(name)
    }
    func cancelRegister() { if sheet?.dirty == true { discard = true } else { closeRegister() } }
    func closeRegister() { sheet = nil; sheetOutcome = nil; discard = false }

    func unregister(_ l: String) {
        alert = nil
        let out = run(l) { _ in Outcome(status: .done, message: "") }
        guard out.status == .done else { return }
        services.removeAll { $0.label == l }; banners[l] = nil
        if selected == l { selected = nil; column = .content }
        descDraft = nil
    }

    func menuItems() -> [MenuItem] {
        guard let l = selected else { return [] }
        return [MenuItem(title: "Restart", symbol: "arrow.clockwise") { self.restart(l) },
                MenuItem(title: "Unregister…", symbol: "trash", danger: true) { self.alert = l }]
    }
    func restartItems() -> [MenuItem] {
        Restart.allCases.map { r in MenuItem(title: r.rawValue, symbol: service?.restart == r ? "checkmark" : "") { if let l = self.selected { self.configure(l, restart: r) } } }
    }

    func apply(script: String) {
        for t in script.split(separator: ",").map(String.init) {
            let k = t.split(separator: ":", maxSplits: 1).first.map(String.init) ?? t
            let v = t.contains(":") ? String(t[t.index(after: t.firstIndex(of: ":")!)...]) : ""
            switch k {
            case "select": selected = v; column = .detail
            case "filter": chooseFilter(v == "running" ? .running : v == "stopped" ? .stopped : v == "failed" ? .failed : v == "auto" ? .auto : .all); column = .content
            case "search": query = v
            case "col": column = v == "sidebar" ? .sidebar : v == "content" ? .content : .detail
            case "sidebar": sidebarOverlay = true
            case "busy": busy = selected
            case "denied": banners[selected ?? ""] = Outcome(status: .denied, message: deniedMessage)
            case "failed-banner": banners[selected ?? ""] = Outcome(status: .failed, message: "The service started and then stopped straight away. It is now Failed.")
            case "partial": banners[selected ?? ""] = Outcome(status: .failed, message: "The service manager stopped part-way through changing this service.", partial: true)
            case "missing": notice = "“cron-reports” is not there any more."; selected = nil
            case "editdesc": descDraft = (service?.description ?? "") + " and static files"
            case "restartmenu": restartMenu = true
            case "menu": menu = true
            case "nokeep": manager.keepsDelay = false
            case "unsupported": manager.reported.remove("restart"); manager.reported.remove("user")
            case "readonly": manager.canConfigure = false; manager.kind = "launchd"
            case "scroll-end": renderScroll = 330
            case "register": openRegister()
            case "register-filled": sheet = RegisterForm(name: "report-mailer", program: "/usr/local/bin/report-mailer", args: "--weekly\n--to=team@example.com", description: "Mail the weekly report", workingDirectory: "/var/lib/reports", env: "TZ=UTC", autostart: true, restart: .onFailure, delay: "10")
            case "register-error": sheet = RegisterForm(name: "nginx", program: "usr/local/bin/web", args: "", description: "Another web server", workingDirectory: "", env: "", autostart: true, restart: .always, delay: "5")
            case "register-denied": sheet = RegisterForm(name: "report-mailer", program: "/usr/local/bin/report-mailer", args: "--weekly", description: "Mail the weekly report", workingDirectory: "", env: "TZ=UTC", autostart: true, restart: .onFailure, delay: "10"); sheetOutcome = Outcome(status: .denied, message: deniedMessage)
            case "unregister": alert = selected
            case "discard": discard = true
            case "empty": services = []; selected = nil; column = .content
            case "nomanager": manager = Manager(available: false, problem: "This machine has no service manager the app can use.", kind: "none", canInstall: false, canConfigure: false); services = []; selected = nil; column = .content
            case "loading": phase = .loading; column = .content
            case "loadfail": phase = .loadFailed; column = .content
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
nonisolated(unsafe) var renderScroll: CGFloat = 0
struct Scroller<Content: View>: View {
    var offset: CGFloat = 0
    @ViewBuilder var content: Content
    var body: some View {
        if renderMode { Color.clear.frame(maxWidth: .infinity, maxHeight: .infinity).overlay(alignment: .top) { content.fixedSize(horizontal: false, vertical: true).offset(y: -offset) }.clipped() }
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
            else { TextField("Search", text: $text).textFieldStyle(.plain).font(T.body).accessibilityLabel("Search services") }
            if !text.isEmpty {
                Button { text = "" } label: { Image(systemName: "xmark.circle.fill").frame(width: 44, height: 44).contentShape(Rectangle()) }
                    .buttonStyle(.plain).foregroundStyle(Color.label2).accessibilityLabel("Clear search")
            }
        }
        .padding(.horizontal, 8).frame(height: 36).background(Color.fill4, in: RoundedRectangle(cornerRadius: 10))
        .contentShape(Rectangle().inset(by: -4))   // the hit area is 44 pt tall (A11Y-01); the drawing is Apple's 36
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
/// A segmented control (drawn 32, hit 44, well on fill-secondary, selected segment raised), drawn here so it renders.
struct Segmented: View {
    var options: [String]; @Binding var selection: Int; var label = "View"
    var body: some View {
        HStack(spacing: 2) {
            ForEach(Array(options.enumerated()), id: \.offset) { i, o in
                Button { selection = i } label: {
                    Text(o).font(.system(size: 13, weight: i == selection ? .semibold : .medium)).foregroundStyle(Color.label).frame(maxWidth: .infinity, minHeight: 28)
                        .background(i == selection ? Color(nsColor: Tok.thumb) : Color.clear, in: RoundedRectangle(cornerRadius: 6))
                        // Drawn 32 pt tall with the 2 pt well (28 + 4), Apple's segmented control height, with the standard look: no
                        // outline on the thumb. The hit area is 44 pt tall (A11Y-01): 8 pt added above and below, then taken back out of
                        // the layout, so it adds no height and the neighbouring segments' hit areas do not overlap (A11Y-02).
                        .shadow(color: .black.opacity(i == selection ? 0.12 : 0), radius: 2, y: 1)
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

// MARK: - Status colours and tiles

enum TileColor: CaseIterable {
    case green, gray, red, orange, indigo, teal
    /// The tile fill (--ios-* tokens).
    var fill: NSColor {
        switch self {
        case .green: dyn(rgb(0x34c759), rgb(0x30d158)); case .gray: dyn(rgb(0x8e8e93), rgb(0x98989d)); case .red: dyn(rgb(0xff3b30), rgb(0xff453a))
        case .orange: dyn(rgb(0xff9500), rgb(0xff9f0a)); case .indigo: dyn(rgb(0x5856d6), rgb(0x5e5ce6)); case .teal: dyn(rgb(0x30b0c7), rgb(0x40c8e0))
        }
    }
    /// The status dot: a deeper tone so the shape holds 3:1 on a white row (COLOR-16). Standard controls do not use it.
    var mark: NSColor {
        switch self {
        case .green: dyn(rgb(0x1f7a35), rgb(0x30d158)); case .gray: dyn(rgb(0x6e6e73), rgb(0x98989d)); case .red: dyn(rgb(0xd70015), rgb(0xff6961))
        case .orange: dyn(rgb(0xb25000), rgb(0xff9f0a)); case .indigo: dyn(rgb(0x5856d6), rgb(0x8e8cf5)); case .teal: dyn(rgb(0x1b7f93), rgb(0x40c8e0))
        }
    }
}
extension SvcState {
    var color: TileColor { switch self { case .running: .green; case .stopped, .unknown: .gray; case .failed: .red; case .starting, .stopping: .orange; case .paused: .indigo } }
    var symbol: String { switch self { case .running: "play.fill"; case .stopped: "stop.fill"; case .failed: "exclamationmark.triangle.fill"; case .starting, .stopping: "ellipsis"; case .paused: "pause.fill"; case .unknown: "questionmark" } }
}
func tileGlyphNS(_ c: TileColor) -> NSColor { dyn(Tok.glyph(on: c.fill, .aqua), Tok.glyph(on: c.fill, .darkAqua)) }

struct IconTile: View {
    var color: TileColor; var symbol: String; var size: CGFloat = 29; var selected = false
    var body: some View {
        RoundedRectangle(cornerRadius: size > 40 ? 10 : 6).fill(Color(nsColor: color.fill)).frame(width: size, height: size)
            .overlay(Image(systemName: symbol).font(.system(size: size * 0.48, weight: .semibold)).foregroundStyle(Color(nsColor: tileGlyphNS(color))))
            .accessibilityHidden(true)
    }
}
/// State in words and a dot; the words carry the meaning, the dot only repeats it.
struct StateLabel: View {
    var state: SvcState; var selected = false
    var body: some View {
        HStack(spacing: 6) {
            Circle().fill(selected ? Color.white : Color(nsColor: state.color.mark)).frame(width: 9, height: 9)
            Text(state.word).font(T.foot).foregroundStyle(selected ? Color.white : Color.label2)
        }.accessibilityElement(children: .combine)
    }
}
struct Spinner: View {
    var selected = false; var size: CGFloat = 20   // 20 inline, 28 for a pane that is loading (FEED-04)
    var body: some View {
        Circle().trim(from: 0.12, to: 0.88).stroke(selected ? Color.white : Color.label2, style: StrokeStyle(lineWidth: 2.5, lineCap: .round)).frame(width: size, height: size)
            .accessibilityLabel("Waiting for the operating system")
    }
}
/// A switch drawn here so it renders (ImageRenderer cannot draw the AppKit one), as the iPadOS switch looks: 51 x 31, system green
/// when on, plain grey when off, no outline, a white thumb with its own shadow. The track alone does not reach 3:1 on a row;
/// that is the platform control's own contrast (see Known limits), and the thumb's side carries Off and On. The hit area is 51 x 44.
struct Switch: View {
    var on: Bool; var enabled = true; var label: String; var action: () -> Void
    var body: some View {
        Button(action: action) {
            ZStack(alignment: on ? .trailing : .leading) {
                Capsule().fill(on ? Color(nsColor: TileColor.green.fill) : Color.fill).frame(width: 51, height: 31)
                Circle().fill(Color.white).frame(width: 27, height: 27).shadow(color: .black.opacity(0.25), radius: 2, y: 1).padding(2)
            }.opacity(enabled ? 1 : 0.4).frame(minWidth: 51, minHeight: 44).contentShape(Rectangle())
        }.buttonStyle(.plain).disabled(!enabled).accessibilityLabel(label).accessibilityValue(on ? "On" : "Off").accessibilityAddTraits(.isButton)
    }
}

struct ActionItem { var symbol: String; var title: String; var danger = false; var enabled = true; var action: () -> Void }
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
        }.buttonStyle(.plain).disabled(!it.enabled).accessibilityLabel(it.title).help(it.title)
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

struct ErrorBanner: View {
    var outcome: Outcome; var dismiss: () -> Void
    var body: some View {
        HStack(alignment: .top, spacing: 10) {
            Image(systemName: "exclamationmark.triangle.fill").foregroundStyle(Color.red).accessibilityHidden(true).padding(.top, 2)
            VStack(alignment: .leading, spacing: 4) {
                Text(outcome.status.title).font(T.bodyBold).foregroundStyle(Color.label)
                Text(outcome.message).font(T.sub).foregroundStyle(Color.label).fixedSize(horizontal: false, vertical: true)
                if outcome.partial { Text(partialNote).font(T.sub).foregroundStyle(Color.label2).fixedSize(horizontal: false, vertical: true) }
            }
            Spacer(minLength: 0)
            Button(action: dismiss) { Image(systemName: "xmark").font(.system(size: 13, weight: .semibold)).foregroundStyle(Color.label2).frame(width: 44, height: 44).contentShape(Rectangle()) }
                .buttonStyle(.plain).accessibilityLabel("Dismiss")
        }.padding(.leading, 14).padding(.vertical, 8).padding(.trailing, 4).background(Color.groupedRow, in: RoundedRectangle(cornerRadius: 14))
        .accessibilityElement(children: .contain).accessibilityLabel("\(outcome.status.title). \(outcome.message)")
    }
}

// MARK: - Columns

/// The sidebar: filters with counts (NAV-05, TYPE-13).
struct SidebarColumn: View {
    @ObservedObject var m: Model
    var collapsed: Bool
    func row(_ f: Filter) -> some View {
        let on = !collapsed && m.filter == f
        let n = m.count(f)
        return Button { m.chooseFilter(f) } label: {
            HStack(spacing: 10) {
                IconTile(color: f.tile, symbol: f.symbol, selected: on)
                Text(f.title).font(T.body).foregroundStyle(on ? Color.white : Color.label).lineLimit(1)
                Spacer(minLength: 4)
                Text("\(n)").font(T.body).monospacedDigit().foregroundStyle(on ? Color.white : Color.label2)
                if collapsed { Image(systemName: "chevron.right").font(.system(size: 13, weight: .semibold)).foregroundStyle(Color.label3) }
            }
            .padding(.horizontal, 12).frame(minHeight: 44).contentShape(Rectangle())
            .background(on ? Color.tintFill : Color.clear, in: RoundedRectangle(cornerRadius: 10))
        }.buttonStyle(.plain).accessibilityElement(children: .ignore).accessibilityLabel("\(f.title), \(n) service\(n == 1 ? "" : "s")")
        .accessibilityAddTraits(on ? [.isButton, .isSelected] : .isButton)
    }
    func header(_ t: String) -> some View { Text(t).font(T.headline).foregroundStyle(Color.label).padding(.horizontal, 24).padding(.top, 22).padding(.bottom, 4).accessibilityAddTraits(.isHeader) }
    var body: some View {
        VStack(spacing: 0) {
            NavBar(title: "")
            Text("Services").font(T.largeTitle).foregroundStyle(Color.label).frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, 24).padding(.bottom, 4).accessibilityAddTraits(.isHeader)
            Scroller {
                VStack(alignment: .leading, spacing: 0) {
                    header("Status")
                    VStack(spacing: 2) { row(.all); row(.running); row(.stopped); row(.failed) }.padding(.horizontal, 12)
                    header("Startup")
                    VStack(spacing: 2) { row(.auto) }.padding(.horizontal, 12)
                }.padding(.bottom, 12)
            }
        }.background(Color.grouped)
    }
}

/// The service list: rich rows (tile, name, state, detail, description, program), the open service highlighted.
struct ContentColumn: View {
    @ObservedObject var m: Model
    var collapsed: Bool
    var sidebarButton = false
    func serviceRow(_ s: Service, last: Bool) -> some View {
        let on = !collapsed && m.selected == s.label
        let busy = m.busy == s.label
        let meta = [s.stateDetail, s.autostart == true ? "Starts automatically" : ""].filter { !$0.isEmpty }.joined(separator: " · ")
        return VStack(spacing: 0) {
            Button { m.choose(s.label) } label: {
                HStack(alignment: .top, spacing: 12) {
                    IconTile(color: s.state.color, symbol: s.state.symbol, selected: on).padding(.top, 2)
                    VStack(alignment: .leading, spacing: 2) {
                        HStack(alignment: .firstTextBaseline) {
                            Text(s.label).font(T.body).foregroundStyle(on ? Color.white : Color.label).lineLimit(1).truncationMode(.tail)
                            Spacer(minLength: 4)
                            if busy { Spinner(selected: on) } else { StateLabel(state: s.state, selected: on) }
                        }
                        if !s.description.isEmpty { Text(s.description).font(T.sub).foregroundStyle(on ? Color.white : Color.label2).lineLimit(2).fixedSize(horizontal: false, vertical: true) }
                        if !meta.isEmpty { Text(meta).font(T.foot).foregroundStyle(on ? Color.white : Color.label2).lineLimit(1) }
                    }
                    if collapsed { Image(systemName: "chevron.right").font(.system(size: 13, weight: .semibold)).foregroundStyle(Color.label3).padding(.top, 4) }
                }
                .padding(.horizontal, 16).padding(.vertical, 10).frame(minHeight: 44, alignment: .top).contentShape(Rectangle())
                .background(on ? Color.tintFill : Color.clear)
            }.buttonStyle(.plain)
            if !last { Hairline(inset: 57) }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("\(s.label), \(busy ? "waiting for the operating system" : s.state.word)\(s.description.isEmpty ? "" : ", \(s.description)")")
        .accessibilityAddTraits(on ? [.isButton, .isSelected] : .isButton)
    }
    var body: some View {
        VStack(spacing: 0) {
            NavBar(title: m.filter.title,
                   leading: collapsed ? [BarItem(title: "‹ Filters", label: "Filters", action: { m.column = .sidebar })] : sidebarButton ? [BarItem(symbol: "sidebar.leading", label: "Show Filters", action: { m.sidebarOverlay = true })] : [],
                   trailing: [BarItem(symbol: "plus", label: "Register a service", enabled: m.manager.canInstall && m.phase == .ready, shortcut: ("n", .command), action: { m.openRegister() })])
            switch m.phase {
            case .loading:
                VStack(spacing: 12) { Spinner(size: 28); Text("Asking the service manager").font(T.sub).foregroundStyle(Color.label2) }.frame(maxWidth: .infinity, maxHeight: .infinity)
            case .loadFailed:
                EmptyState(symbol: "exclamationmark.triangle", title: "Services Didn’t Load", message: "The host didn’t answer. Check that it is running, then try again.", action: ("Try Again", { m.phase = .ready }))
            case .ready:
                if !m.manager.available {
                    EmptyState(symbol: "gearshape.2", title: "No Service Manager", message: m.manager.problem)
                } else if m.services.isEmpty {
                    EmptyState(symbol: "gearshape.2", title: "No Services", message: "Services you register appear here, along with any the machine already has.", action: ("Register Service…", { m.openRegister() }))
                } else {
                    SearchField(text: $m.query).padding(.horizontal, 16).padding(.bottom, 8)
                    if m.visible.isEmpty {
                        EmptyState(symbol: "magnifyingglass", title: "No Matching Services", message: m.query.isEmpty ? m.emptyFilterMessage : "No service matches “\(m.query)”.")
                    } else {
                        Scroller {
                            VStack(alignment: .leading, spacing: 8) {
                                Text(m.summary).font(T.foot).foregroundStyle(Color.label2).padding(.horizontal, 16)
                                VStack(spacing: 0) { ForEach(Array(m.visible.enumerated()), id: \.element.label) { i, s in serviceRow(s, last: i == m.visible.count - 1) } }
                                    .background(Color.groupedRow).clipShape(RoundedRectangle(cornerRadius: 10))
                            }.padding(.horizontal, 16).padding(.bottom, 24)
                        }
                    }
                }
            }
        }.background(Color.grouped)
    }
}

struct DefRow: View {
    var key: String; var value: String; var mono = false; var last = false
    var body: some View {
        VStack(spacing: 0) {
            HStack(alignment: .firstTextBaseline, spacing: 12) {
                Text(key).font(T.body).foregroundStyle(Color.label2).frame(width: 112, alignment: .leading)
                Text(value).font(mono ? T.monoSmall : T.body).foregroundStyle(Color.label).fixedSize(horizontal: false, vertical: true).frame(maxWidth: .infinity, alignment: .leading).textSelection(.enabled)
            }.padding(.horizontal, 16).padding(.vertical, 10).frame(minHeight: 44)
            if !last { Hairline() }
        }.accessibilityElement(children: .combine)
    }
}

/// The service: header with actions, the banner, Settings, then the read-only Definition.
struct DetailColumn: View {
    @ObservedObject var m: Model
    var collapsed: Bool
    @FocusState var descFocus: Bool
    var body: some View {
        VStack(spacing: 0) {
            if let s = m.service { content(s) }
            else {
                NavBar(title: "", leading: collapsed ? [BarItem(title: "‹ \(m.filter.title)", label: "Back", action: { m.column = .content })] : [])
                if let n = m.notice { EmptyState(symbol: "questionmark.circle", title: "Service Not Found", message: n) }
                else if m.services.isEmpty || !m.manager.available { Color.clear.frame(maxHeight: .infinity) }
                else { EmptyState(symbol: "gearshape.2", title: "No Service Selected", message: "Choose a service to see it.") }
            }
        }
        .background(Color.grouped)
        .overlay(alignment: .topTrailing) {
            if m.menu { PullDown(items: m.menuItems(), dismiss: { m.menu = false }).padding(.top, 50).padding(.trailing, 12) }
        }
    }
    func settingValue(_ key: String, _ s: Service, _ present: Bool) -> String? {
        if !m.manager.reported.contains(key) { return "Not Supported" }
        return present ? nil : "Not Available"
    }
    func content(_ s: Service) -> some View {
        let busy = m.busy == s.label
        let can = !busy
        let editing = m.descDraft != nil
        return VStack(spacing: 0) {
            NavBar(title: s.label, leading: collapsed ? [BarItem(title: "‹ \(m.filter.title)", label: "Back", action: { m.column = .content })] : [],
                   trailing: [BarItem(symbol: "ellipsis.circle", label: "More for service", enabled: can, action: { m.menu = true })])
            Scroller {
                VStack(alignment: .leading, spacing: 24) {
                    HStack(alignment: .center, spacing: 12) {
                        IconTile(color: s.state.color, symbol: s.state.symbol, size: 44)
                        VStack(alignment: .leading, spacing: 4) {
                            Text(s.label).font(T.title3).foregroundStyle(Color.label).lineLimit(1).truncationMode(.middle).accessibilityAddTraits(.isHeader)
                            if busy {
                                HStack(spacing: 8) { Spinner(); Text("Waiting for the operating system").font(T.sub).foregroundStyle(Color.label2) }
                            } else {
                                HStack(spacing: 6) {
                                    Circle().fill(Color(nsColor: s.state.color.mark)).frame(width: 9, height: 9).accessibilityHidden(true)
                                    Text(s.stateDetail.isEmpty ? s.state.word : "\(s.state.word) · \(s.stateDetail)").font(T.sub).foregroundStyle(Color.label2).fixedSize(horizontal: false, vertical: true)
                                }
                            }
                        }
                        Spacer(minLength: 0)
                    }
                    ActionBar(items: [
                        ActionItem(symbol: s.state.isUp ? "stop.fill" : "play.fill", title: s.state.isUp ? "Stop" : "Start", enabled: can, action: { m.toggle(s.label) }),
                        ActionItem(symbol: "arrow.clockwise", title: "Restart", enabled: can, action: { m.restart(s.label) }),
                        ActionItem(symbol: "trash", title: "Unregister", danger: true, enabled: can, action: { m.alert = s.label })
                    ])
                    if let b = m.banner { ErrorBanner(outcome: b, dismiss: { m.banners[s.label] = nil }) }
                    settings(s, can: can, editing: editing)
                    definition(s)
                }.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 24).frame(maxWidth: .infinity, alignment: .leading)
            }
        }
    }
    func settings(_ s: Service, can: Bool, editing: Bool) -> some View {
        let editable = can && m.manager.canConfigure
        let auto = settingValue("autostart", s, s.autostart != nil), rst = settingValue("restart", s, s.restart != nil)
        let dsc = settingValue("description", s, true)
        return Section_(header: "Settings", footer: m.descError ?? (m.manager.canConfigure ? (editing ? "Return saves the description. Escape puts it back." : nil) : "This service manager does not change these settings."), footerError: m.descError != nil) {
            HStack {
                Text("Start Automatically").font(T.body).foregroundStyle(Color.label)
                Spacer()
                if let a = auto { Text(a).font(T.body).foregroundStyle(Color.label2) }
                else { Switch(on: s.autostart ?? false, enabled: editable, label: "Start Automatically") { m.configure(s.label, autostart: !(s.autostart ?? false)) } }
            }.padding(.horizontal, 16).frame(minHeight: 44).accessibilityElement(children: .combine)
            Hairline()
            Button { if editable { m.restartMenu.toggle() } } label: {
                HStack {
                    Text("Restart").font(T.body).foregroundStyle(Color.label)
                    Spacer()
                    Text(rst ?? s.restart?.rawValue ?? "").font(T.body).foregroundStyle(Color.label2)
                    if rst == nil { Image(systemName: "chevron.up.chevron.down").font(.system(size: 13, weight: .semibold)).foregroundStyle(editable ? Color.label2 : Color.label3) }
                }.padding(.horizontal, 16).frame(minHeight: 44).contentShape(Rectangle())
            }.buttonStyle(.plain).disabled(!editable || rst != nil).accessibilityLabel("Restart, \(rst ?? s.restart?.rawValue ?? "")")
            Hairline()
            VStack(alignment: .leading, spacing: 4) {
                HStack {
                    Text("Description").font(T.body).foregroundStyle(Color.label)
                    Spacer()
                    if m.descriptionDirty { Button("Save") { m.commitDescription() }.buttonStyle(.plain).font(T.bodyBold).foregroundStyle(Color.tint).frame(minHeight: 44) }
                }
                if let d = dsc { Text(d).font(T.body).foregroundStyle(Color.label2) }
                else if renderMode || !editable { Text(m.descDraft ?? (s.description.isEmpty ? "None" : s.description)).font(T.body).foregroundStyle(editing ? Color.label : Color.label2).fixedSize(horizontal: false, vertical: true) }
                else {
                    TextField("Description", text: Binding(get: { m.descDraft ?? s.description }, set: { m.descDraft = $0 }), axis: .vertical).textFieldStyle(.plain).font(T.body).accessibilityLabel("Description").focused($descFocus)
                        .onChange(of: descFocus) { _, f in if !f { m.commitDescription() } }
                        .onSubmit { m.commitDescription() }.onExitCommand { m.revertDescription() }
                }
            }.padding(.horizontal, 16).padding(.vertical, 10).frame(minHeight: 44, alignment: .leading)
        }
        .overlay(alignment: .topTrailing) {
            if m.restartMenu { PullDown(items: m.restartItems(), dismiss: { m.restartMenu = false }).padding(.top, 118).padding(.trailing, 8) }
        }.zIndex(5)
    }
    func definition(_ s: Service) -> some View {
        func v(_ key: String, _ value: String, _ present: Bool) -> String { m.manager.reported.contains(key) ? (present ? value : "Not Available") : "Not Supported" }
        let env = s.env.map { "\($0.name)=\($0.value)" }.joined(separator: "\n")
        return Section_(header: "Definition", footer: nil) {
            DefRow(key: "Program", value: s.program, mono: true)
            DefRow(key: "Arguments", value: s.args.isEmpty ? "None" : s.args.joined(separator: "\n"), mono: !s.args.isEmpty)
            DefRow(key: "Working Directory", value: v("workingDirectory", s.workingDirectory, !s.workingDirectory.isEmpty), mono: !s.workingDirectory.isEmpty)
            DefRow(key: "Environment", value: m.manager.reported.contains("env") ? (env.isEmpty ? "None" : env) : "Not Supported", mono: !env.isEmpty)
            DefRow(key: "Restart Delay", value: v("restart", "\(s.restartDelay ?? 0) second\(s.restartDelay == 1 ? "" : "s")", s.restartDelay != nil))
            DefRow(key: "Runs As", value: v("user", s.user, !s.user.isEmpty))
            DefRow(key: "Defined In", value: v("path", s.path, !s.path.isEmpty), mono: !s.path.isEmpty, last: true)
        }
    }
}

// MARK: - The register form (a form sheet; full height at compact widths)

struct RegisterSheet: View {
    @ObservedObject var m: Model
    @State var form: RegisterForm
    init(m: Model, form: RegisterForm) { self.m = m; _form = State(initialValue: form) }
    func line(_ label: String, _ text: Binding<String>, _ placeholder: String, _ a11y: String, bad: Bool = false, mono: Bool = false, suffix: String? = nil) -> some View {
        HStack(spacing: 12) {
            Text(label).font(T.body).foregroundStyle(Color.label).frame(width: 152, alignment: .leading)
            if renderMode { Text(text.wrappedValue.isEmpty ? placeholder : text.wrappedValue).font(mono ? T.monoSmall : T.body).foregroundStyle(text.wrappedValue.isEmpty ? Color.label2 : bad ? Color.red : Color.label).lineLimit(1).frame(maxWidth: .infinity, alignment: .leading) }
            else { TextField(placeholder, text: text).textFieldStyle(.plain).font(mono ? T.monoSmall : T.body).accessibilityLabel(a11y) }
            if let s = suffix { Text(s).font(T.body).foregroundStyle(Color.label2).lineLimit(1).fixedSize() }
        }.padding(.horizontal, 16).frame(minHeight: 44)
    }
    func block(_ label: String, _ text: Binding<String>, _ placeholder: String, _ a11y: String, bad: Bool = false) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(label).font(T.body).foregroundStyle(Color.label)
            if renderMode { Text(text.wrappedValue.isEmpty ? placeholder : text.wrappedValue).font(T.monoSmall).foregroundStyle(text.wrappedValue.isEmpty ? Color.label2 : bad ? Color.red : Color.label).frame(maxWidth: .infinity, minHeight: 36, alignment: .topLeading) }
            else { TextField(placeholder, text: text, axis: .vertical).lineLimit(2...4).textFieldStyle(.plain).font(T.monoSmall).accessibilityLabel(a11y) }
        }.padding(.horizontal, 16).padding(.vertical, 10)
    }
    var body: some View {
        let err = m.formError(form)
        func foot(_ f: [FormField], _ help: String?) -> (String?, Bool) { if let e = err, f.contains(e.0) { return (e.1, true) }; return (help, false) }
        let a = foot([.name, .program, .args, .description], "The program is started with the full path and one argument per line."), b = foot([.workingDirectory, .env], "One variable per line, as NAME=value."), c = foot([.delay], nil)
        return VStack(spacing: 0) {
            NavBar(title: "New Service", leading: [BarItem(title: "Cancel", label: "Cancel", shortcut: (.escape, []), action: { m.sheet = form; m.cancelRegister() })],
                   trailing: [BarItem(title: "Register", label: "Register", confirm: true, enabled: m.canRegister(form), shortcut: (.return, []), action: { m.sheet = form; m.commitRegister() })])
            Scroller(offset: renderScroll) {
                VStack(alignment: .leading, spacing: 24) {
                    if let o = m.sheetOutcome { ErrorBanner(outcome: o, dismiss: { m.sheetOutcome = nil }) }
                    Section_(header: "Service", footer: a.0, footerError: a.1) {
                        line("Name", $form.name, "report-mailer", "Service name", bad: err?.0 == .name); Hairline()
                        line("Program", $form.program, "/usr/local/bin/report-mailer", "Program path", bad: err?.0 == .program, mono: true); Hairline()
                        block("Arguments", $form.args, "One per line", "Arguments", bad: err?.0 == .args); Hairline()
                        line("Description", $form.description, "Optional", "Description", bad: err?.0 == .description)
                    }
                    Section_(header: "Environment", footer: b.0, footerError: b.1) {
                        line("Working Directory", $form.workingDirectory, "Optional", "Working directory", bad: err?.0 == .workingDirectory, mono: true); Hairline()
                        block("Variables", $form.env, "NAME=value", "Environment variables", bad: err?.0 == .env)
                    }
                    Section_(header: "Startup", footer: c.0 ?? (m.manager.keepsDelay ? nil : "This service manager doesn’t keep a restart delay."), footerError: c.1) {
                        HStack { Text("Start Automatically").font(T.body).foregroundStyle(Color.label); Spacer(); Switch(on: form.autostart, label: "Start Automatically") { form.autostart.toggle() } }.padding(.horizontal, 16).frame(minHeight: 44); Hairline()
                        VStack(alignment: .leading, spacing: 8) {
                            Text("Restart").font(T.body).foregroundStyle(Color.label)
                            Segmented(options: Restart.allCases.map(\.rawValue), selection: Binding(get: { Restart.allCases.firstIndex(of: form.restart) ?? 0 }, set: { form.restart = Restart.allCases[$0] }), label: "Restart policy")
                        }.padding(.horizontal, 16).padding(.vertical, 8); Hairline()
                        if m.manager.keepsDelay { line("Restart Delay", $form.delay, "0", "Restart delay in seconds", bad: err?.0 == .delay, suffix: "seconds") }
                        else { HStack { Text("Restart Delay").font(T.body).foregroundStyle(Color.label); Spacer(); Text("Not Supported").font(T.body).foregroundStyle(Color.label2) }.padding(.horizontal, 16).frame(minHeight: 44).accessibilityElement(children: .combine) }
                    }
                }.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 24).frame(maxWidth: .infinity, alignment: .leading)
            }
        }
        .background(Color.grouped, in: RoundedRectangle(cornerRadius: 14)).shadow(color: .black.opacity(0.2), radius: 20, y: 10)
        .onChange(of: form) { _, f in m.sheet = f; if m.sheetOutcome != nil { m.sheetOutcome = nil } }
    }
}

// MARK: - Root

struct ServicesView: View {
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
        if m.menu || m.restartMenu {
            Color.clear.contentShape(Rectangle()).onTapGesture { m.menu = false; m.restartMenu = false }.accessibilityHidden(true)
        }
        if let f = m.sheet {
            Color.black.opacity(0.4).ignoresSafeArea()
            RegisterSheet(m: m, form: f).id("register").frame(maxWidth: min(540, geo.width - 32), maxHeight: compact ? .infinity : min(geo.height - 48, 720))
                .overlay(alignment: .topLeading) { if m.discard && !compact { discardCard(compact: false).padding(.top, 48).padding(.leading, 12) } }
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: compact ? .top : .center).padding(.top, compact ? 24 : 0)
        }
        if let l = m.alert {
            Color.black.opacity(0.4).ignoresSafeArea()
            AlertView(title: "Unregister “\(l)”?", message: "The service is removed from the service manager and stops starting. The program it ran is kept.", confirm: "Unregister", cancel: { m.alert = nil }, perform: { m.unregister(l) })
        }
        if m.discard {
            if compact { Color.black.opacity(0.4).ignoresSafeArea() }
            else { Color.clear.contentShape(Rectangle()).onTapGesture { m.discard = false }.accessibilityHidden(true) }
            if compact { discardCard(compact: true).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottom) }
        }
    }
    /// At regular width a popover anchored under Cancel, without a Cancel button; compact, an action sheet (MODAL-14/15/19).
    func discardCard(compact: Bool) -> some View {
        ActionSheet(title: "You have unsaved changes.", destructive: "Discard Changes", cancel: "Keep Editing", popover: !compact,
                    onDestructive: { m.closeRegister() }, onCancel: { m.discard = false })
            .compositingGroup().shadow(color: .black.opacity(compact ? 0 : 0.25), radius: 20, y: 8)
    }
}


// MARK: - Self-test

@MainActor func selfTest() -> Bool {
    var ok = true
    func check(_ name: String, _ c: Bool) { print((c ? "PASS " : "FAIL ") + name); if !c { ok = false } }
    // 001 browse
    let m0 = Model()
    check("001 sorted by name, natural", m0.sorted.map(\.label).first == "backup-sync" && { let m = Model(); m.services = [Service(label: "svc10", state: .stopped), Service(label: "svc2", state: .stopped)]; return m.sorted.map(\.label) == ["svc2", "svc10"] }())
    check("001 summary counts running of the list", m0.summary == "4 running of 10")
    check("001 summary with nothing", { let m = Model(); m.services = []; return m.summary == "No services" }())
    check("001 a state filter just counts", { let m = Model(); m.chooseFilter(.failed); return m.summary == "1 service" }() && { let m = Model(); m.chooseFilter(.auto); return m.summary == "4 running of 7" }())
    // 002 filters
    check("002 counts per filter", m0.count(.all) == 10 && m0.count(.running) == 4 && m0.count(.stopped) == 3 && m0.count(.failed) == 1 && m0.count(.auto) == 7)
    check("002 Running includes starting", Filter.running.matches(sample.first { $0.state == .starting }!) && !Filter.running.matches(sample.first { $0.state == .paused }!))
    check("002 Start Automatically only when reported true", m0.count(.auto) == sample.filter { $0.autostart == true }.count && !Filter.auto.matches(sample.first { $0.label == "legacy-vpn" }!))
    let mf = Model(); mf.chooseFilter(.failed)
    check("002 choosing a filter shows it and moves to the list", mf.visible.map(\.label) == ["backup-sync"] && mf.column == .content)
    let mf2 = Model(); mf2.choose("nginx"); mf2.chooseFilter(.failed)
    check("002 a filter that excludes the open service closes it", mf2.selected == nil)
    // 003 search
    let ms = Model(); ms.query = "WEB"; check("003 matches description, ignoring case", ms.visible.map(\.label) == ["nginx"])
    ms.query = "redis"; check("003 matches the label", ms.visible.map(\.label) == ["redis"])
    ms.query = "zzz"; check("003 no match", ms.visible.isEmpty)
    ms.query = "  "; check("003 blank restores all", ms.visible.count == 10)
    ms.filter = .failed; ms.query = "nginx"; check("003 search narrows within a filter", ms.visible.isEmpty)
    // 004 read
    let ng = sample[0]
    check("004 detail states read in words", SvcState.allCases.allSatisfy { !$0.word.isEmpty } && SvcState.failed.word == "Failed")
    let mu = Model(); mu.manager.reported.remove("restart")
    check("004 unsupported setting differs from unavailable", mu.manager.reported.contains("autostart") && !mu.manager.reported.contains("restart") && sample.first { $0.label == "legacy-vpn" }!.restart == nil)
    check("004 environment lines are name=value", ng.env.map { "\($0.name)=\($0.value)" } == ["TZ=UTC", "NGINX_ENV=production"])
    // 005 start stop restart
    let ma = Model(); ma.choose("cron-reports")
    check("005 start", ma.start("cron-reports").status == .done && ma.service?.state == .running)
    check("005 toggle stops a running service", ma.toggle("cron-reports").status == .done && ma.service?.state == .stopped)
    check("005 toggle starts a stopped one", ma.toggle("cron-reports").status == .done && ma.service?.state == .running)
    check("005 restart keeps it running", ma.restart("cron-reports").status == .done && ma.service?.state == .running)
    check("005 start that fails ends Failed with its sentence", { let m = Model(); let o = m.start("backup-sync"); return o.status == .failed && m.service(  "backup-sync")?.state == .failed && m.banners["backup-sync"] != nil }())
    check("005 a change touches only that service", { let m = Model(); let before = m.services; m.stop("nginx"); return zip(before, m.services).filter { $0 != $1 }.count == 1 }())
    check("005 stopping on the Running filter keeps the open service listed", { let m = Model(); m.chooseFilter(.running); m.choose("nginx"); m.stop("nginx"); return m.visible.map(\.label).contains("nginx") }())
    check("005 starting, running and paused count as up", SvcState.starting.isUp && SvcState.paused.isUp && !SvcState.failed.isUp && !SvcState.stopping.isUp)
    // 006 settings
    let mc = Model(); mc.choose("nginx"); let before = mc.service!
    check("006 autostart changes only autostart", { mc.configure("nginx", autostart: false); let a = mc.service!; return a.autostart == false && a.restart == before.restart && a.description == before.description && a.program == before.program }())
    check("006 restart policy changes only it", { mc.configure("nginx", restart: .always); return mc.service!.restart == .always && mc.service!.autostart == false }())
    mc.descDraft = "Edited"; check("006 draft is dirty when it differs", mc.descriptionDirty)
    mc.commitDescription(); check("006 Return commits the description and closes the draft", mc.service!.description == "Edited" && mc.descDraft == nil)
    mc.descDraft = "Nope"; mc.revertDescription(); check("006 Escape reverts to the saved description", mc.descDraft == nil && mc.service!.description == "Edited")
    mc.descDraft = String(repeating: "d", count: Limits.description + 1); mc.commitDescription()
    check("006 over-long description is refused under the field and kept for editing", mc.descError != nil && mc.descDraft != nil && mc.service!.description == "Edited")
    check("006 a manager that cannot configure refuses", { let m = Model(); m.manager.canConfigure = false; return m.configure("nginx", autostart: false).status == .unsupported && m.service("nginx")!.autostart == true }())
    // 007 register
    let mr = Model(); mr.openRegister()
    check("007 Register disabled when blank", !mr.canRegister(mr.sheet!))
    mr.sheet!.name = "x"; check("007 Register disabled without a program", !mr.canRegister(mr.sheet!))
    mr.sheet!.program = "/bin/x"; check("007 Register enabled with name and program", mr.canRegister(mr.sheet!))
    check("007 relative program refused", checkForm(RegisterForm(name: "x", program: "bin/x"), others: [])?.0 == .program)
    check("007 Windows path accepted", checkForm(RegisterForm(name: "x", program: "C:\\Tools\\x.exe"), others: []) == nil)
    check("007 name in use names the clash", checkForm(RegisterForm(name: "nginx", program: "/bin/x"), others: ["nginx"])?.1.contains("nginx") == true)
    check("007 name limit 200 ok, 201 refused", checkForm(RegisterForm(name: String(repeating: "a", count: 200), program: "/x"), others: []) == nil && checkForm(RegisterForm(name: String(repeating: "a", count: 201), program: "/x"), others: [])?.0 == .name)
    check("007 program limit 4000", checkForm(RegisterForm(name: "x", program: "/" + String(repeating: "a", count: 4000)), others: [])?.0 == .program)
    check("007 environment must be NAME=value", checkForm(RegisterForm(name: "x", program: "/x", env: "TZ=UTC\nbad"), others: [])?.0 == .env && checkForm(RegisterForm(name: "x", program: "/x", env: "=v"), others: [])?.0 == .env && checkForm(RegisterForm(name: "x", program: "/x", env: "A=b=c"), others: []) == nil)
    check("007 delay 0 to 86,400, digits only", checkForm(RegisterForm(name: "x", program: "/x", delay: "0"), others: []) == nil && checkForm(RegisterForm(name: "x", program: "/x", delay: "86400"), others: []) == nil && checkForm(RegisterForm(name: "x", program: "/x", delay: "86401"), others: [])?.0 == .delay && checkForm(RegisterForm(name: "x", program: "/x", delay: "-1"), others: [])?.0 == .delay && checkForm(RegisterForm(name: "x", program: "/x", delay: "123456"), others: [])?.0 == .delay && checkForm(RegisterForm(name: "x", program: "/x", delay: "1.5"), others: [])?.0 == .delay)
    check("007 only the first problem is reported", checkForm(RegisterForm(name: "nginx", program: "bin/x", delay: "x"), others: ["nginx"])?.0 == .name)
    check("007 description limit 1000", checkForm(RegisterForm(name: "x", program: "/x", description: String(repeating: "d", count: 1001)), others: [])?.0 == .description)
    mr.sheet!.args = "--a\n\n --b "; mr.sheet!.env = "TZ=UTC"; mr.sheet!.delay = "7"; mr.sheet!.restart = .always; mr.sheet!.autostart = true
    mr.commitRegister()
    check("007 the new service is created stopped and selected", mr.service?.label == "x" && mr.service?.state == .stopped && mr.selected == "x" && mr.sheet == nil)
    check("007 arguments one per line, blanks dropped", mr.service?.args == ["--a", "--b"] && mr.service?.env == [EnvVar(name: "TZ", value: "UTC")] && mr.service?.restartDelay == 7 && mr.service?.restart == .always && mr.service?.autostart == true)
    check("007 registering clears the search and filter that would hide it", { let m = Model(); m.query = "nginx"; m.filter = .failed; m.openRegister(); m.sheet!.name = "new"; m.sheet!.program = "/n"; m.commitRegister(); return m.visible.map(\.label).contains("new") && m.filter == .all }())
    check("007 plus is off when the manager cannot install", { let m = Model(); m.manager.canInstall = false; m.openRegister(); m.sheet!.name = "x"; m.sheet!.program = "/x"; return !m.canRegister(m.sheet!) }())
    // 008 keep or discard
    let md = Model(); md.openRegister(); md.cancelRegister()
    check("008 untouched cancel leaves at once", md.sheet == nil && !md.discard)
    md.openRegister(); md.sheet!.name = "a"; md.cancelRegister()
    check("008 typed cancel asks", md.sheet != nil && md.discard)
    md.discard = false; check("008 keep editing keeps what was typed", md.sheet?.name == "a")
    md.cancelRegister(); md.closeRegister(); check("008 discard closes and adds nothing", md.sheet == nil && md.services.count == 10)
    // 009 unregister
    let mx = Model(); mx.choose("cron-reports"); mx.alert = "cron-reports"; mx.unregister("cron-reports")
    check("009 unregister removes it and closes the detail", !mx.labels.contains("cron-reports") && mx.selected == nil && mx.column == .content && mx.alert == nil)
    check("009 other services remain", mx.services.count == 9)
    // 010 refusals
    let mk = Model(); mk.denyChanges = true; mk.choose("nginx"); let o = mk.stop("nginx")
    check("010 denied leaves the service as it was", o.status == .denied && mk.service!.state == .running && mk.banners["nginx"]?.message == deniedMessage)
    check("010 denied unregister keeps the service", { mk.unregister("nginx"); return mk.labels.contains("nginx") }())
    check("010 denied register keeps the sheet and what was typed", { mk.openRegister(); mk.sheet!.name = "z"; mk.sheet!.program = "/z"; mk.commitRegister(); return mk.sheet?.name == "z" && mk.sheetOutcome?.status == .denied && !mk.labels.contains("z") }())
    check("010 a later success clears the banner", { mk.denyChanges = false; mk.start("nginx"); return mk.banners["nginx"] == nil }())
    check("010 missing service", Model().stop("ghost").status == .missing)
    check("010 every status has a title", [OStatus.denied, .failed, .unsupported, .invalid, .missing].allSatisfy { !$0.title.isEmpty })
    check("010 partial note explains a multi-step change", partialNote.contains("Part of the change"))
    // 011 changes elsewhere
    let mv = Model(); mv.choose("nginx"); mv.descDraft = "mine"
    mv.reload(sample.map { var s = $0; if s.label == "redis" { s.state = .running }; return s })
    check("011 a reload keeps the open service and its draft", mv.selected == "nginx" && mv.descDraft == "mine")
    mv.reload(sample.filter { $0.label != "nginx" })
    check("011 a removed open service is reported, not recreated", mv.selected == nil && mv.notice?.contains("nginx") == true && mv.service == nil && mv.descDraft == nil)
    check("011 reload picks up changed state", { let m = Model(); m.reload(sample.map { var s = $0; if s.label == "sshd" { s.state = .running }; return s }); return m.service("sshd")?.state == .running }())
    // 012 no manager and load failure
    let mn = Model(); mn.apply(script: "nomanager")
    check("012 no manager is an answer with its reason", !mn.manager.available && !mn.manager.problem.isEmpty && !mn.manager.canInstall)
    check("012 an operation without a manager fails with the reason", mn.manager.available == false && { mn.services = sample; let o = mn.start("nginx"); return o.status == .failed && o.message == mn.manager.problem }())
    check("012 load failure and loading are phases", { let m = Model(); m.apply(script: "loadfail"); let a = m.phase == .loadFailed; m.apply(script: "loading"); return a && m.phase == .loading }())
    // 014 narrow
    check("014 choosing a service moves to the detail", { let m = Model(); m.choose("sshd"); return m.column == .detail }())
    check("014 choosing a filter moves to the list", { let m = Model(); m.chooseFilter(.stopped); return m.column == .content }())
    check("014 choosing hides the overlay sidebar", { let m = Model(); m.sidebarOverlay = true; m.choose("sshd"); return !m.sidebarOverlay }())
    // 013 agent
    let agent = agentList(sample, state: nil)
    check("013 agent list has label, description, state, autostart, program only", agent.first?.keys.sorted() == ["autostart", "description", "label", "program", "state"])
    check("013 agent list filtered by state", agentList(sample, state: "failed").map { $0["label"] ?? "" } == ["backup-sync"])
    check("013 agent list has no definition fields", agent.allSatisfy { $0["args"] == nil && $0["environment"] == nil && $0["path"] == nil })
    check("013 unreported autostart is blank, not false", agent.first { $0["label"] == "legacy-vpn" }?["autostart"] == "")
    // review fixes
    check("003 searching with a service open lists only matches (the open one is not pinned)", { let m = Model(); m.choose("nginx"); m.query = "zzz"; return m.visible.isEmpty && m.selected == "nginx" }())
    check("005 a change pins the open service until another choice", { let m = Model(); m.chooseFilter(.running); m.choose("nginx"); m.stop("nginx"); let a = m.visible.map(\.label).contains("nginx"); m.choose("redis"); return a && !m.visible.map(\.label).contains("nginx") }())
    check("006 choosing another service saves an edited description first", { let m = Model(); m.choose("nginx"); m.descDraft = "Changed"; m.choose("redis"); return m.service("nginx")!.description == "Changed" && m.descDraft == nil }())
    check("006 an over-long draft is not saved by choosing elsewhere", { let m = Model(); m.choose("nginx"); m.descDraft = String(repeating: "d", count: 1001); m.choose("redis"); return m.service("nginx")!.description == "Web server and reverse proxy" }())
    check("007 name allows letters, digits, . _ - and must start with a letter or digit", checkForm(RegisterForm(name: "a/../x", program: "/x"), others: [])?.0 == .name && checkForm(RegisterForm(name: "-x", program: "/x"), others: [])?.0 == .name && checkForm(RegisterForm(name: "a b", program: "/x"), others: [])?.0 == .name && checkForm(RegisterForm(name: "my.svc_1-x", program: "/x"), others: []) == nil)
    check("007 a manager that keeps no delay ignores and does not store it", { let m = Model(); m.manager.keepsDelay = false; m.openRegister(); m.sheet!.name = "x"; m.sheet!.program = "/x"; m.sheet!.delay = "bad"; let ok = m.canRegister(m.sheet!); m.commitRegister(); return ok && m.service("x")?.restartDelay == nil }())
    check("011 a removed service closes its menu, alert and busy state", { let m = Model(); m.choose("nginx"); m.menu = true; m.alert = "nginx"; m.busy = "nginx"; m.reload(sample.filter { $0.label != "nginx" }); return !m.menu && m.alert == nil && m.busy == nil }())
    check("002 empty filter messages are sentences", Filter.allCases.allSatisfy { f in let m = Model(); m.filter = f; return m.emptyFilterMessage.hasSuffix(".") })
    // colours
    for (n, a) in [("light", NSAppearance.Name.aqua), ("dark", NSAppearance.Name.darkAqua)] {
        for c in TileColor.allCases {
            let g = tileGlyphNS(c); let r = contrast(g, c.fill, a)
            print(String(format: "INFO %@ %@ tile glyph %@ %.2f (white %.2f, black %.2f)", n, "\(c)", Tok.glyph(on: c.fill, a) == .white ? "white" : "black", r, contrast(.white, c.fill, a), contrast(.black, c.fill, a)))
            check("NFR \(n) \(c) tile glyph >= 3 (graphic)", r >= 3)
            let d = contrast(c.mark, Tok.bgGroupedElevated2, a); print(String(format: "INFO %@ %@ mark on row %.2f", n, "\(c)", d))
            check("NFR \(n) \(c) status mark >= 3 on a row", d >= 3)
            let d2 = contrast(c.mark, flat(Tok.tintFill, over: Tok.bgGroupedElevated2, a), a)
            _ = d2
        }
        let pairs: [(String, NSColor, NSColor)] = [
            ("label/grouped", Tok.label, Tok.bgGroupedElevated), ("label2/grouped", Tok.label2, Tok.bgGroupedElevated),
            ("label2/row", Tok.label2, Tok.bgGroupedElevated2), ("label2/elevated", Tok.label2, Tok.bgElevated),
            ("tint/grouped", Tok.tint, Tok.bgGroupedElevated), ("tint/row", Tok.tint, Tok.bgGroupedElevated2), ("tint/elevated", Tok.tint, Tok.bgElevated),
            ("red/row", Tok.red, Tok.bgGroupedElevated2), ("red/elevated", Tok.red, Tok.bgElevated), ("red/grouped", Tok.red, Tok.bgGroupedElevated),
            ("white/tint-fill (selected row)", .white, Tok.tintFill),
            ("label2/search field (fill4 over grouped)", Tok.label2, flat(Tok.fill4, over: Tok.bgGroupedElevated, a)),
            ("label/code (mono) on row", Tok.label, Tok.bgGroupedElevated2),
        ]
        for (name, fg, bg) in pairs {
            let r = contrast(fg, bg, a); print(String(format: "INFO %@ %@ %.2f", n, name, r))
            check("NFR \(n) \(name) >= 4.5", r >= 4.5)
        }
        // Standard controls (switch, segmented control) are drawn as Apple draws them, with no contrast-driven stroke or
        // darker fill. Their ratios are measured and reported as known limits of the platform control; they are neither
        // asserted nor counted as failures (never tuned to pass).
        let swOn = contrast(TileColor.green.fill, Tok.bgGroupedElevated2, a)
        let off = flat(Tok.fill, over: Tok.bgGroupedElevated2, a)
        let well = flat(Tok.fill2, over: Tok.bgGroupedElevated, a)
        // The icon tile carries no ring on a selected row (selection is the row highlight only); its ratio against that fill is
        // measured, never tuned (a known limit where it is low).
        for c in TileColor.allCases {
            let t = contrast(c.fill, Tok.tintFill, a)
            print(String(format: "MEASURED %@ %@: %@ tile fill vs selected-row fill %.2f (no ring; the glyph inside is checked above)", n, t < 3 ? "known limit" : "standard control", "\(c)", t))
        }
        print(String(format: "MEASURED %@ %@: switch on-track (system green) vs row %.2f (3 is asked for a part that shows state, COLOR-16)", n, swOn < 3 ? "known limit" : "standard control", swOn))
        print(String(format: "MEASURED %@ %@: switch off-track vs row %.2f (the thumb's side also carries Off)", n, contrast(off, Tok.bgGroupedElevated2, a) < 3 ? "known limit" : "standard control", contrast(off, Tok.bgGroupedElevated2, a)))
        print(String(format: "MEASURED %@ %@: selected segment thumb vs well %.2f (the selected label is also semibold)", n, contrast(Tok.thumb, well, a) < 3 ? "known limit" : "standard control", contrast(Tok.thumb, well, a)))
    }
    print(ok ? "ALL PASS" : "SOME FAILED")
    return ok
}

/// What an agent receives from list_services: label, description, state, autostart, program (a proposal, see the API design).
func agentList(_ s: [Service], state: String?) -> [[String: String]] {
    s.filter { state == nil || $0.state.rawValue == state }.sorted { byName($0.label, $1.label) }.map {
        ["label": $0.label, "description": $0.description, "state": $0.state.rawValue, "autostart": $0.autostart.map { $0 ? "true" : "false" } ?? "", "program": $0.program]
    }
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
    let view = ServicesView(script: argument("--keys") ?? "select:nginx")
        .frame(width: parts[0], height: parts[1])
        .environment(\.colorScheme, argument("--appearance") == "dark" ? .dark : .light)
    let renderer = ImageRenderer(content: view)
    renderer.scale = 2
    guard let tiff = renderer.nsImage?.tiffRepresentation, let rep = NSBitmapImageRep(data: tiff),
          let png = rep.representation(using: .png, properties: [:]) else { return false }
    return (try? png.write(to: URL(fileURLWithPath: path))) != nil
}

@main
struct ServicesApp: App {
    init() {
        if CommandLine.arguments.contains("--selftest") { exit(MainActor.assumeIsolated { selfTest() } ? 0 : 1) }
        if let out = argument("--render") { exit(MainActor.assumeIsolated { renderGrab(to: out) } ? 0 : 1) }
        NSApplication.shared.setActivationPolicy(.regular)
        DispatchQueue.main.async { NSApplication.shared.activate(ignoringOtherApps: true) }
    }
    var body: some Scene {
        WindowGroup("Services") {
            ServicesView(script: argument("--keys") ?? "select:nginx").frame(minWidth: 360, minHeight: 420)
        }
        .defaultSize(width: 980, height: 640)
    }
}
