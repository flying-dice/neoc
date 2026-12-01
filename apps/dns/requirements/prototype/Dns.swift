// Dns: a single-file SwiftUI prototype of the DNS window (designs/002-dns-window.md).
//
// Build and run (macOS 14 or later):
//   swiftc -parse-as-library -swift-version 5 -O Dns.swift -o /tmp/Dns && /tmp/Dns
// Check the story criteria without a window:
//   /tmp/Dns --selftest
// Render a screen grab at an exact size, with no window (used by the swift-prototypes capture script):
//   /tmp/Dns --render out.png --size 980x640 --appearance dark --keys 'select:nas.home|192.168.1.10'
//
// `--keys` is a comma-separated script of states, applied in order. Tokens:
//   select:<name>|<address> | section:overview|names|settings|log | setting:port|upstream|docker
//   | search:<text> | empty | run:running|stopped|restarting|absent|older | off | conflict | dockerdown | loading
//   | add | add-error | add-address-error | add-dirty | add-discard | port-error | up-error | host-error
//   | no-upstream | no-queries | toast:<text> | col:sidebar|content|detail (narrow windows) | sidebar (intermediate widths)
//
// Built from the vault's stories, decisions and index, and the vos ui-styleguide (tokens, type ramp, rule ids in comments).
// Colours are the tokens in packages/ui/src/styles/tokens.css, written out here because SwiftUI cannot read CSS. Sizes are
// the type ramp in points. The vos font (Inter) is replaced by the system font. In --render, text fields and scroll views
// are static stand-ins (ImageRenderer cannot draw AppKit controls); the live window uses real TextField and ScrollView.
// The switch, the spinner and the action sheet are drawn here so they render. Example log lines and error wording for
// Docker's refusals are the designer's, not captured from any system.

import SwiftUI
import AppKit

// MARK: - Engine (no UI, so --selftest can drive it)

struct Record: Equatable, Hashable { var name: String; var address: String; var wildcard = false
    var id: String { "\(name)|\(address)" } }

enum Limits { static let name = 253, label = 63, address = 45, records = 500, upstreams = 8, upstreamText = 400 }
func byName(_ a: String, _ b: String) -> Bool { a.localizedStandardCompare(b) == .orderedAscending }
func recordOrder(_ a: Record, _ b: Record) -> Bool { a.name != b.name ? byName(a.name, b.name) : byName(a.address, b.address) }
/// A stable tile colour for a name: an index into the palette.
func tileIndex(_ name: String) -> Int { name.unicodeScalars.reduce(0) { ($0 &* 31 &+ Int($1.value)) % 10_007 } % 9 }

func normalizeName(_ raw: String) -> String {
    var n = raw.trimmingCharacters(in: .whitespaces).lowercased()
    if n.hasSuffix(".") { n.removeLast() }
    return n
}
func isIPv4(_ s: String) -> Bool {
    let p = s.split(separator: ".", omittingEmptySubsequences: false)
    return p.count == 4 && p.allSatisfy { !$0.isEmpty && $0.count <= 3 && ($0.count == 1 || !$0.hasPrefix("0")) && $0.allSatisfy { "0123456789".contains($0) } && Int($0)! <= 255 }
}
func isIPv6(_ s: String) -> Bool {
    guard s.contains(":"), s.count <= Limits.address, s.allSatisfy({ "0123456789abcdefABCDEF:".contains($0) }) else { return false }
    let halves = s.components(separatedBy: "::")
    guard halves.count <= 2 else { return false }
    let groups = halves.map { $0.isEmpty ? [String]() : $0.components(separatedBy: ":") }
    for g in groups.flatMap({ $0 }) where g.isEmpty || g.count > 4 { return false }
    let n = groups.reduce(0) { $0 + $1.count }
    return halves.count == 2 ? n <= 7 : n == 8
}
func isIP(_ s: String) -> Bool { isIPv4(s) || isIPv6(s) }
/// One spelling of an address: IPv4 as typed in lower case, IPv6 in its shortest form (RFC 5952), so equal addresses compare equal.
func canonicalIPv6(_ s: String) -> String {
    let halves = s.lowercased().components(separatedBy: "::")
    let head = halves[0].isEmpty ? [String]() : halves[0].components(separatedBy: ":")
    let tail = halves.count == 2 ? (halves[1].isEmpty ? [String]() : halves[1].components(separatedBy: ":")) : [String]()
    var g = halves.count == 2 ? head + [String](repeating: "0", count: 8 - head.count - tail.count) + tail : head
    g = g.map { let t = String($0.drop(while: { $0 == "0" })); return t.isEmpty ? "0" : t }
    var bestS = -1, bestL = 0, i = 0
    while i < 8 {
        if g[i] == "0" { var j = i; while j < 8 && g[j] == "0" { j += 1 }; if j - i > bestL { bestS = i; bestL = j - i }; i = j } else { i += 1 }
    }
    if bestL < 2 { return g.joined(separator: ":") }
    return g[0..<bestS].joined(separator: ":") + "::" + g[(bestS + bestL)...].joined(separator: ":")
}
func canonicalAddress(_ raw: String) -> String { let a = raw.trimmingCharacters(in: .whitespaces); return a.contains(":") && isIPv6(a) ? canonicalIPv6(a) : a.lowercased() }
func family(_ a: String) -> String { isIPv4(a) ? "IPv4 address" : "IPv6 address" }

/// One sentence, the first problem; nil when fine. Blank is not an error (it only gates the button).
func checkName(_ raw: String, agent: Bool = false) -> String? {
    let n = normalizeName(raw)
    if n.isEmpty { return agent ? "The name is blank." : nil }
    if isIP(n) { return agent ? "The name is an address: it goes in the address field." : "This is an address: it goes in the other field." }
    if n.count > Limits.name { return "A name is \(Limits.name) characters at most." }
    if n.unicodeScalars.contains(where: { !("a"..."z").contains($0) && !("0"..."9").contains($0) && $0 != "-" && $0 != "." }) {
        return "Only letters, digits, hyphens and dots, like nas.home."
    }
    let labels = n.split(separator: ".", omittingEmptySubsequences: false)
    if labels.contains(where: { $0.isEmpty }) { return "There is nothing between two of its dots." }
    if labels.contains(where: { $0.count > Limits.label }) { return "A part between dots is \(Limits.label) characters at most." }
    if labels.contains(where: { $0.hasPrefix("-") || $0.hasSuffix("-") }) { return "A part does not start or end with a hyphen." }
    return nil
}
func checkAddress(_ raw: String, agent: Bool = false) -> String? {
    let a = raw.trimmingCharacters(in: .whitespaces)
    if a.isEmpty { return agent ? "The address is blank." : nil }
    return isIP(a) ? nil : (agent ? "\(a) is not an IP address, like 192.168.1.10 or fd00::10." : "Not an IP address, like 192.168.1.10 or fd00::10.")
}
func checkPort(_ raw: String) -> String? {
    let p = raw.trimmingCharacters(in: .whitespaces)
    if p.isEmpty { return nil }
    if p.count > 5 || !p.allSatisfy({ "0123456789".contains($0) }) || Int(p)! < 1 || Int(p)! > 65535 { return "A number from 1 to 65535." }
    return nil
}
/// The upstream servers a text names, in order, without repeats; or the first problem.
func parseUpstreams(_ raw: String) -> (list: [String], error: String?) {
    if raw.count > Limits.upstreamText { return ([], "Use \(Limits.upstreamText) characters or fewer.") }
    var out: [String] = []
    for t in raw.split(whereSeparator: { $0 == "," || $0 == " " || $0 == "\n" }).map({ String($0).lowercased() }) {
        if !isIP(t) { return ([], "\(t) is not an IP address, like 1.1.1.1 or 2606:4700:4700::1111.") }
        if !out.contains(t) { out.append(t) }
    }
    return out.count > Limits.upstreams ? (out, "Eight servers at most.") : (out, nil)
}
func checkHost(_ raw: String) -> String? {
    let h = raw.trimmingCharacters(in: .whitespaces)
    if h.isEmpty { return nil }
    let bad = "The address is not one Docker can be reached at."
    if h.hasPrefix("unix:///") { return h.count > 8 && !h.contains(" ") ? nil : bad }
    var rest = h
    for scheme in ["tcp://", "ssh://"] where rest.hasPrefix(scheme) { rest = String(rest.dropFirst(scheme.count)); if scheme == "ssh://", let at = rest.firstIndex(of: "@") { rest = String(rest[rest.index(after: at)...]) } }
    guard rest.range(of: "^[A-Za-z0-9][A-Za-z0-9.-]*(:[0-9]{1,5})?$", options: .regularExpression) != nil else { return bad }
    if let c = rest.lastIndex(of: ":"), Int(rest[rest.index(after: c)...])! > 65535 { return bad }
    return nil
}
func plural(_ n: Int, _ one: String, _ many: String? = nil) -> String { "\(n) \(n == 1 ? one : (many ?? one + "s"))" }

enum Run: String { case running, stopped, restarting, absent }
enum Busy { case none, turningOn, turningOff }
struct Server: Equatable {
    var enabled = false; var run: Run = .absent; var current = true; var problem: String? = nil; var busy: Busy = .none
    var answering: Bool { enabled && run == .running && current }
    func status(port: Int) -> String {
        if busy == .turningOff { return "Turning off" }
        if busy == .turningOn { return "Working" }
        guard enabled else { return "Off" }
        switch run {
        case .running: return current ? "Answering on port \(port)" : "Running with older settings"
        case .restarting: return "Restarting"
        default: return "Not running"
        }
    }
    /// The warning shown when the server is wanted on but is not answering (title, reason); nil otherwise.
    var warning: (String, String)? {
        guard enabled, busy == .none, !answering else { return nil }
        switch run {
        case .running: return ("The server is running with older settings", problem ?? "Its container was made before the last change.")
        case .restarting: return ("The server keeps restarting", problem ?? "Its log says why.")
        case .absent: return ("The server is not running", problem ?? "Its container is gone.")
        case .stopped: return ("The server is not running", problem ?? "Its container stopped.")
        }
    }
    var indicator: Indicator { busy != .none ? .waiting : !enabled ? .off : answering ? .on : run == .running || run == .restarting ? .warn : .bad }
}
enum Indicator { case on, warn, bad, off, waiting }

enum Section2: String, CaseIterable { case overview, names, settings, log
    var title: String { switch self { case .overview: "Overview"; case .names: "Names"; case .settings: "Settings"; case .log: "Log" } }
    var symbol: String { switch self { case .overview: "network"; case .names: "list.bullet.rectangle"; case .settings: "gearshape"; case .log: "text.alignleft" } }
    var twoTier: Bool { self == .names || self == .settings }
}
enum Setting: String { case port, upstream, docker }
enum Col { case sidebar, content, detail }

struct AddForm: Equatable {
    var name = ""; var address = ""; var wildcard = false; var nameTouched = false; var addressTouched = false
    var typed: Bool { !name.isEmpty || !address.isEmpty || wildcard }
}

nonisolated(unsafe) var pasteboardEnabled = true
nonisolated(unsafe) var autoSettle = false   // the live window lets Docker "finish" after a moment; --render and --selftest do not
let sampleRecords: [Record] = [
    Record(name: "nas.home", address: "192.168.1.10"),
    Record(name: "router.home", address: "192.168.1.1"),
    Record(name: "plex.home", address: "192.168.1.12"),
    Record(name: "plex.home", address: "fd00::12"),
    Record(name: "printer.home", address: "192.168.1.40"),
    Record(name: "git.home", address: "192.168.1.30"),
    Record(name: "home.lab", address: "192.168.1.5", wildcard: true),
]

@MainActor final class Model: ObservableObject {
    @Published var records: [Record] = sampleRecords
    @Published var upstreams: [String] = ["1.1.1.1", "1.0.0.1"]
    @Published var port = 53
    @Published var logQueries = true
    @Published var server = Server(enabled: true, run: .running)
    @Published var dockerReachable = true
    @Published var loading = false
    @Published var dockerHost = ""
    @Published var section: Section2 = .overview
    @Published var selected: String?
    @Published var setting: Setting?
    @Published var query = ""
    @Published var column: Col = .sidebar
    @Published var sidebarOverlay = false
    @Published var form: AddForm?
    @Published var discard = false
    @Published var toast: String?
    @Published var portDraft = "53"
    @Published var upDraft = "1.1.1.1, 1.0.0.1"
    @Published var hostDraft = ""
    @Published var hostTried = false
    @Published var connectRefused: String?
    @Published var upTouched = false
    @Published var portTouched = false
    @Published var lastDeleted: Record?

    var sorted: [Record] { records.sorted(by: recordOrder) }
    func matches(_ r: Record) -> Bool {
        let q = query.trimmingCharacters(in: .whitespaces).lowercased()
        return q.isEmpty || r.name.contains(q) || r.address.lowercased().contains(q)
    }
    var visible: [Record] { sorted.filter(matches) }
    var record: Record? { records.first { $0.id == selected } }
    var countText: String {
        let names = Set(visible.map(\.name)).count
        return names == visible.count ? plural(names, "name") : "\(plural(names, "name")), \(plural(visible.count, "address", "addresses"))"
    }
    func siblings(of r: Record) -> [Record] { sorted.filter { $0.name == r.name && $0.address != r.address } }
    var dockerLabel: String { dockerHost.isEmpty ? "This machine" : dockerHost }
    var upstreamSummary: String { upstreams.isEmpty ? "None" : upstreams.joined(separator: ", ") }

    // names
    func addError(_ f: AddForm) -> String? {
        if f.nameTouched, let e = checkName(f.name) { return e }
        if f.addressTouched, let e = checkAddress(f.address) { return e }
        let n = normalizeName(f.name), a = canonicalAddress(f.address)
        if checkName(f.name) == nil, checkAddress(f.address) == nil, !n.isEmpty, !a.isEmpty {
            if records.contains(where: { $0.name == n && $0.address == a }) { return "\(n) has the address \(a) already." }
            if records.count >= Limits.records { return "There can be \(Limits.records) records at most." }
        }
        return nil
    }
    func canAdd(_ f: AddForm) -> Bool {
        !normalizeName(f.name).isEmpty && !f.address.trimmingCharacters(in: .whitespaces).isEmpty
            && checkName(f.name) == nil && checkAddress(f.address) == nil && addError(AddForm(name: f.name, address: f.address)) == nil
    }
    func commitAdd() {
        guard let f = form, canAdd(f) else { return }
        let r = Record(name: normalizeName(f.name), address: canonicalAddress(f.address), wildcard: f.wildcard)
        records.append(r); form = nil; discard = false; query = ""; section = .names
        selected = r.id; column = .detail; sidebarOverlay = false; markChanged(); toast = "Added \(r.name)"
    }
    func cancelAdd() { if form?.typed == true { discard = true } else { form = nil } }
    func discardAdd() { form = nil; discard = false }
    func deleteRecord(_ id: String) {
        guard let r = records.first(where: { $0.id == id }) else { return }
        records.removeAll { $0.id == id }; selected = nil; column = .content; markChanged(); lastDeleted = r; toast = "Deleted \(r.name) at \(r.address)"
    }
    /// Undo puts the deleted record back and opens it, unless the same pair has been added since.
    func undoDelete() {
        guard let r = lastDeleted else { return }
        lastDeleted = nil
        if !records.contains(where: { $0.id == r.id }) { records.append(r); markChanged() }
        section = .names; selected = r.id; column = .detail; toast = "Restored \(r.name) at \(r.address)"
    }
    func choose(_ id: String) { selected = id; column = .detail; sidebarOverlay = false }
    func chooseSection(_ s: Section2) {
        section = s; sidebarOverlay = false; column = s == .names || s == .settings ? .content : .detail
        if s != .names { query = "" }
    }
    /// A change while the server is on makes it run on its old container until Docker has made it again (decision: every change remakes it).
    func markChanged() {
        guard server.enabled, server.run == .running, server.busy == .none else { return }
        server.current = false
        if autoSettle { DispatchQueue.main.asyncAfter(deadline: .now() + 1.2) { self.settle() } }
    }
    func settle() { if server.enabled, server.run == .running { server.current = true } }

    // server
    func setEnabled(_ on: Bool) {
        guard dockerReachable, server.busy == .none, server.enabled != on else { return }
        func finish() {
            server.busy = .none; server.enabled = on; server.problem = nil
            if on { server.run = .running; server.current = true } else { server.run = .absent }
        }
        if autoSettle { server.busy = on ? .turningOn : .turningOff; DispatchQueue.main.asyncAfter(deadline: .now() + 0.8) { finish() } } else { finish() }
    }
    func retry() { guard server.enabled else { return }; server.run = .running; server.current = true; server.problem = nil }

    // settings
    var portDirty: Bool { portDraft.trimmingCharacters(in: .whitespaces) != String(port) }
    var portCanSave: Bool { portDirty && !portDraft.trimmingCharacters(in: .whitespaces).isEmpty && checkPort(portDraft) == nil }
    func savePort() { guard portCanSave else { return }; port = Int(portDraft.trimmingCharacters(in: .whitespaces))!; portDraft = String(port); portTouched = false; markChanged(); toast = "Port saved" }
    var upDirty: Bool { parseUpstreams(upDraft).error != nil || parseUpstreams(upDraft).list != upstreams }
    var upCanSave: Bool { let p = parseUpstreams(upDraft); return p.error == nil && p.list != upstreams }
    func saveUpstreams() { guard upCanSave else { return }; upstreams = parseUpstreams(upDraft).list; upDraft = upstreams.joined(separator: ", "); upTouched = false; markChanged(); toast = "Upstream servers saved" }
    func revertPort() { portDraft = String(port); portTouched = false }
    func revertUpstreams() { upDraft = upstreams.joined(separator: ", "); upTouched = false }
    func toggleLogging() { logQueries.toggle(); markChanged() }
    var hostDirty: Bool { hostDraft.trimmingCharacters(in: .whitespaces) != dockerHost }
    var hostError: String? { if let r = connectRefused { return "Nothing answered at \(r). Check the address and that Docker is running." }; return hostTried ? checkHost(hostDraft) : nil }
    var hostCanConnect: Bool { hostDirty && checkHost(hostDraft) == nil }
    func connect() {
        hostTried = true
        guard checkHost(hostDraft) == nil else { return }
        dockerHost = hostDraft.trimmingCharacters(in: .whitespaces); dockerReachable = true; connectRefused = nil; toast = "Connected to \(dockerLabel)"
    }

    // log
    var logLines: [String] {
        var l = ["dnsmasq: started, version 2.90 cachesize 1000", "dnsmasq: compile time options: IPv6 GNU-getopt no-DBus no-UBus no-i18n no-IDN DHCP no-DHCPv6 no-Lua TFTP no-conntrack no-ipset no-nftset no-auth no-DNSSEC loop-detect inotify dumpfile",
                 "dnsmasq: using nameserver \(upstreams.first ?? "none")#53", "dnsmasq: read /etc/dnsmasq.conf: \(plural(records.count, "address", "addresses")) configured"]
        if logQueries {
            l += ["dnsmasq: query[A] nas.home from 192.168.1.52", "dnsmasq: config nas.home is 192.168.1.10", "dnsmasq: query[A] example.org from 192.168.1.52", "dnsmasq: forwarded example.org to \(upstreams.first ?? "none")"]
        }
        return l
    }
    var logAbsent: Bool { !server.enabled || server.run == .absent }

    // agents (the public operations of the design's API proposal)
    struct AgentServer: Equatable { var enabled: Bool; var state: String; var current: Bool; var docker: String; var port: Int; var problem: String? }
    var agentServer: AgentServer {
        AgentServer(enabled: server.enabled, state: server.run.rawValue, current: server.current, docker: dockerReachable ? "reachable" : "unreachable", port: port,
                    problem: dockerReachable ? server.problem : "Docker cannot be reached.")
    }
    func listRecords() -> (server: AgentServer, upstreams: [String], records: [Record]) { (agentServer, upstreams, sorted) }
    func addRecord(name: String, address: String, subdomains: Bool = false) -> Result<(record: Record, server: AgentServer), AgentError> {
        if let e = checkName(name, agent: true) { return .failure(AgentError(e)) }
        if let e = checkAddress(address, agent: true) { return .failure(AgentError(e)) }
        let n = normalizeName(name), a = canonicalAddress(address)
        if records.contains(where: { $0.name == n && $0.address == a }) { return .failure(AgentError("\(n) has the address \(a) already.")) }
        if records.count >= Limits.records { return .failure(AgentError("There can be \(Limits.records) records at most.")) }
        let r = Record(name: n, address: a, wildcard: subdomains)
        records.append(r); markChanged(); normaliseSelection()
        return .success((r, agentServer))
    }
    func removeRecord(name: String, address: String? = nil) -> Result<(removed: Int, server: AgentServer), AgentError> {
        let n = normalizeName(name), a = address.map(canonicalAddress)
        let hit = records.filter { $0.name == n && (a == nil || $0.address == a) }
        if hit.isEmpty { return .failure(AgentError("There is no such record.")) }
        records.removeAll { r in hit.contains(r) }; markChanged(); normaliseSelection()
        return .success((hit.count, agentServer))
    }
    /// A window open on a record that another caller removed returns to the list (NAV-02).
    func normaliseSelection() { if let s = selected, !records.contains(where: { $0.id == s }) { selected = nil; if column == .detail { column = .content } } }

    func apply(script: String) {
        for t in script.split(separator: ",").map(String.init) {
            let k = t.split(separator: ":", maxSplits: 1).first.map(String.init) ?? t
            let v = t.contains(":") ? String(t[t.index(after: t.firstIndex(of: ":")!)...]) : ""
            switch k {
            case "select": section = .names; selected = v; column = .detail
            case "section": section = Section2(rawValue: v) ?? .overview; column = section.twoTier ? .content : .detail
            case "setting": section = .settings; setting = Setting(rawValue: v); column = .detail
            case "search": section = .names; query = v; column = .content
            case "empty": records = []; selected = nil
            case "run":
                if v == "older" { server.run = .running; server.current = false } else { server.run = Run(rawValue: v) ?? .running; server.current = true }
            case "off": server = Server()
            case "busy": server.busy = v == "off" ? .turningOff : .turningOn
            case "delete": deleteRecord(v)
            case "host-refused": section = .settings; setting = .docker; hostDraft = "docker.lan"; connectRefused = "docker.lan"; column = .detail
            case "conflict": server = Server(enabled: true, run: .stopped, problem: "Port \(port) is already in use on this machine.")
            case "dockerdown": dockerReachable = false; server = Server(enabled: true, run: .absent)
            case "loading": loading = true
            case "add": form = AddForm()
            case "add-error": form = AddForm(name: "192.168.1.10", address: "", nameTouched: true)
            case "add-address-error": form = AddForm(name: "nas.home", address: "192.168.1.300", nameTouched: true, addressTouched: true)
            case "add-dirty": form = AddForm(name: "pi.home", address: "192.168.1.20", wildcard: true, nameTouched: true, addressTouched: true)
            case "add-discard": form = AddForm(name: "pi.home", address: "192.168.1.20", nameTouched: true, addressTouched: true); discard = true
            case "port-error": section = .settings; setting = .port; portDraft = "70000"; portTouched = true; column = .detail
            case "up-error": section = .settings; setting = .upstream; upDraft = "1.1.1.1, dns.google"; upTouched = true; column = .detail
            case "host-error": section = .settings; setting = .docker; hostDraft = "not a host!"; hostTried = true; column = .detail
            case "no-upstream": upstreams = []; upDraft = ""
            case "no-queries": logQueries = false
            case "toast": toast = v
            case "col": column = v == "sidebar" ? .sidebar : v == "content" ? .content : .detail
            case "sidebar": sidebarOverlay = true
            default: break
            }
        }
    }
}
struct AgentError: Error, Equatable { var message: String; init(_ m: String) { message = m } }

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
    /// The standard switch's on colour: iOS system green (the same as palette tile 4).
    static let switchOn = dyn(rgb(0x34c759), rgb(0x30d158))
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
/// The column widths, from the window width (the styleguide's split view: sidebar up to 280, content up to 300).
func sidebarWidth(_ w: CGFloat) -> CGFloat { min(280, max(200, w * 0.286)) }
func contentWidth(_ w: CGFloat) -> CGFloat { min(300, max(220, w * 0.306)) }
/// The sidebar opened over the content below 900. The list beside the detail is never narrower than it, so the overlay covers the
/// list exactly and never cuts into the detail's card.
let overlayWidth: CGFloat = 280
func listWidth(_ w: CGFloat, overlay: Bool) -> CGFloat { overlay ? max(contentWidth(w), overlayWidth) : contentWidth(w) }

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
        // 12 from the glyph to the text, 8 before the value and before the chevron; the title keeps its room, the value gives way.
        let content = HStack(spacing: 0) {
            if let s = symbol { Image(systemName: s).font(.system(size: 17)).frame(width: 24).foregroundStyle(selected ? Color.white : Color.tint).padding(.trailing, 12) }
            VStack(alignment: .leading, spacing: 2) {
                Text(title).font(T.body).lineLimit(1).truncationMode(.middle)
                    .foregroundStyle(selected ? Color.white : danger ? Color.red : tintTitle ? Color.tint : Color.label)
                if let s = subtitle { Text(s).font(T.sub).lineLimit(3).foregroundStyle(selected ? Color.white : Color.label2).lineLimit(subtitleLines) }
            }.layoutPriority(1)
            Spacer(minLength: 0)
            if let v = value { Text(v).font(T.body).foregroundStyle(selected ? Color.white : Color.label2).lineLimit(1).padding(.leading, 8) }
            if chevron { Image(systemName: "chevron.right").font(.system(size: 13, weight: .semibold)).foregroundStyle(selected ? Color.white : Color.label3).padding(.leading, 8) }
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
            else { TextField("Search", text: $text).textFieldStyle(.plain).font(T.body).accessibilityLabel("Search names") }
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
    var name: String; var symbol = "doc.text.fill"; var selected = false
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
    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let w = proposal.width ?? .infinity; var x: CGFloat = 0, y: CGFloat = 0, rowH: CGFloat = 0, maxW: CGFloat = 0
        for v in subviews {
            let sz = v.sizeThatFits(.unspecified)
            if x + sz.width > w, x > 0 { x = 0; y += rowH + spacing; rowH = 0 }
            x += sz.width + spacing; rowH = max(rowH, sz.height); maxW = max(maxW, x - spacing)
        }
        return CGSize(width: maxW, height: y + rowH)
    }
    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        var x: CGFloat = 0, y: CGFloat = 0, rowH: CGFloat = 0
        for v in subviews {
            let sz = v.sizeThatFits(.unspecified)
            if x + sz.width > bounds.width, x > 0 { x = 0; y += rowH + spacing; rowH = 0 }
            v.place(at: CGPoint(x: bounds.minX + x, y: bounds.minY + y), proposal: ProposedViewSize(sz))
            x += sz.width + spacing; rowH = max(rowH, sz.height)
        }
    }
}
struct Chip: View {
    var text: String
    var body: some View { Text(text).font(T.foot).foregroundStyle(Color.label).padding(.horizontal, 10).padding(.vertical, 4).background(Color.fill3, in: Capsule()) }
}
struct Toast: View {
    var text: String
    var body: some View {
        Label(text, systemImage: "checkmark.circle.fill").font(T.sub).foregroundStyle(Color.label).padding(.horizontal, 16).frame(height: 44)
            .background(Color.elevated, in: RoundedRectangle(cornerRadius: 14)).overlay(RoundedRectangle(cornerRadius: 14).stroke(Color.sep, lineWidth: 0.5)).compositingGroup()
            .shadow(color: .black.opacity(0.2), radius: 12, y: 4)
    }
}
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

// MARK: - Dns-specific building blocks

/// Status colours: a dot is never the only signal (the status text always says it), and each is a graphic of 3:1 or more.
enum Dot {
    static let on = dyn(rgb(0x1f7a35), rgb(0x30d158))
    static let warn = dyn(rgb(0xb34700), rgb(0xff9f0a))
    static let off = dyn(NSColor(srgbRed: 60 / 255, green: 60 / 255, blue: 67 / 255, alpha: 0.75), NSColor(srgbRed: 235 / 255, green: 235 / 255, blue: 245 / 255, alpha: 0.6))
    static func color(_ i: Indicator) -> NSColor { switch i { case .on: on; case .warn: warn; case .bad: Tok.red; case .off, .waiting: off } }
}
struct StateDot: View {
    var indicator: Indicator; var selected = false
    var body: some View {
        Group {
            if indicator == .waiting { Spinner(size: 14) }
            else { Circle().fill(selected ? Color.white : Color(nsColor: Dot.color(indicator))).frame(width: 10, height: 10) }
        }.frame(width: 24).accessibilityHidden(true)
    }
}
/// A spinner drawn by hand so it renders; the live window animates it.
struct Spinner: View {
    var size: CGFloat = 20
    @State private var turn = false
    var body: some View {
        Circle().trim(from: 0, to: 0.75).stroke(Color.label2, style: StrokeStyle(lineWidth: 2, lineCap: .round)).frame(width: size, height: size)
            .rotationEffect(.degrees(turn ? 360 : 0))
            .onAppear { if !renderMode { withAnimation(.linear(duration: 1).repeatForever(autoreverses: false)) { turn = true } } }
    }
}
/// A switch (51 x 31) drawn here so it renders, as iPadOS draws it: system green when on, a plain grey track when off, no outline,
/// a white thumb with its shadow. It sits vertically centred in a 44 pt hit area.
struct SwitchView: View {
    var on: Bool; var label: String; var disabled = false; var action: () -> Void
    var body: some View {
        Button(action: action) {
            ZStack(alignment: on ? .trailing : .leading) {
                Capsule().fill(on ? Color(nsColor: Tok.switchOn) : Color.fill).frame(width: 51, height: 31)
                Circle().fill(Color.white).frame(width: 27, height: 27).shadow(color: .black.opacity(0.25), radius: 2, y: 1).padding(2)
            }.frame(width: 51, height: 44).contentShape(Rectangle())
        }.buttonStyle(.plain).disabled(disabled).opacity(disabled ? 0.5 : 1).accessibilityLabel(label).accessibilityValue(on ? "On" : "Off").accessibilityAddTraits(.isToggle)
    }
}
struct Banner: View {
    var title: String; var text: String; var retry: (() -> Void)? = nil
    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(alignment: .top, spacing: 10) {
                Image(systemName: "exclamationmark.triangle.fill").foregroundStyle(Color(nsColor: Dot.warn)).accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 2) {
                    Text(title).font(T.bodyBold).foregroundStyle(Color.label).fixedSize(horizontal: false, vertical: true)
                    Text(text).font(T.sub).foregroundStyle(Color.label2).fixedSize(horizontal: false, vertical: true)
                }
                Spacer(minLength: 0)
            }
            if let r = retry { Button("Retry", action: r).buttonStyle(.plain).font(T.bodyBold).foregroundStyle(Color.tint).frame(minWidth: 44, minHeight: 44).contentShape(Rectangle()).accessibilityHint("Makes the server again and starts it") }
        }.padding(14).background(Color.groupedRow, in: RoundedRectangle(cornerRadius: 14)).accessibilityElement(children: .contain)
    }
}
struct FieldRow: View {
    var label: String; @Binding var text: String; var placeholder: String; var a11y: String; var invalid = false; var mono = false; var last = true; var onCommit: (() -> Void)? = nil
    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 12) {
                Text(label).font(T.body).foregroundStyle(Color.label).frame(width: 96, alignment: .leading)
                if renderMode { Text(text.isEmpty ? placeholder : text).font(mono ? T.mono : T.body).foregroundStyle(text.isEmpty ? Color.label2 : invalid ? Color.red : Color.label).frame(maxWidth: .infinity, alignment: .leading).lineLimit(2) }
                else { TextField(placeholder, text: $text).textFieldStyle(.plain).font(mono ? T.mono : T.body).foregroundColor(invalid ? Color.red : Color.label).accessibilityLabel(a11y).onSubmit { onCommit?() } }
            }.padding(.horizontal, 16).frame(minHeight: 44)
            if !last { Hairline() }
        }
    }
}
struct ToggleRow: View {
    var title: String; var on: Bool; var label: String; var last = true; var action: () -> Void
    var body: some View {
        VStack(spacing: 0) {
            HStack { Text(title).font(T.body).foregroundStyle(Color.label); Spacer(); SwitchView(on: on, label: label, action: action) }.padding(.horizontal, 16).frame(minHeight: 44)
            if !last { Hairline() }
        }
    }
}
let readableMax: CGFloat = 640

// MARK: - Columns

/// The sidebar: Server and Configuration groups, each row a glyph, title and a value (NAV-05, TYPE-13).
struct SidebarColumn: View {
    @ObservedObject var m: Model
    var collapsed: Bool
    func value(_ s: Section2) -> String? {
        switch s { case .names: "\(Set(m.records.map(\.name)).count)"; case .overview: m.dockerReachable ? m.server.status(port: m.port) : "Docker unreachable"; default: nil }
    }
    func row(_ s: Section2) -> some View {
        let on = !collapsed && m.section == s
        return Button { m.chooseSection(s) } label: {
            HStack(spacing: 10) {
                if s == .overview { StateDot(indicator: m.dockerReachable ? m.server.indicator : .bad, selected: on) }
                else { Image(systemName: s.symbol).font(.system(size: 17)).frame(width: 24).foregroundStyle(on ? Color.white : Color.tint) }
                VStack(alignment: .leading, spacing: 0) {
                    Text(s.title).font(T.body).foregroundStyle(on ? Color.white : Color.label).lineLimit(1)
                    if s == .overview, let v = value(s) { Text(v).font(T.foot).foregroundStyle(on ? Color.white : Color.label2).lineLimit(2).fixedSize(horizontal: false, vertical: true) }
                }
                Spacer(minLength: 4)
                if s != .overview, let v = value(s) { Text(v).font(T.body).monospacedDigit().foregroundStyle(on ? Color.white : Color.label2).lineLimit(1) }
                if collapsed { Image(systemName: "chevron.right").font(.system(size: 13, weight: .semibold)).foregroundStyle(Color.label3) }
            }
            .padding(.horizontal, 12).padding(.vertical, s == .overview ? 10 : 0).frame(minHeight: 44).contentShape(Rectangle())
            .background(on ? Color.tintFill : Color.clear, in: RoundedRectangle(cornerRadius: 10))
        }.buttonStyle(.plain).accessibilityElement(children: .ignore)
        .accessibilityLabel("\(s.title)\(value(s).map { ", \($0)" } ?? "")").accessibilityAddTraits(on ? [.isButton, .isSelected] : .isButton)
    }
    func header(_ t: String) -> some View { Text(t).font(T.headline).foregroundStyle(Color.label).padding(.horizontal, 24).padding(.top, 22).padding(.bottom, 4).accessibilityAddTraits(.isHeader) }
    var body: some View {
        VStack(spacing: 0) {
            NavBar(title: "")
            Text("DNS").font(T.largeTitle).foregroundStyle(Color.label).frame(maxWidth: .infinity, alignment: .leading).padding(.horizontal, 24).padding(.bottom, 4).accessibilityAddTraits(.isHeader)
            Scroller {
                VStack(alignment: .leading, spacing: 0) {
                    header("Server")
                    VStack(spacing: 2) { row(.overview); row(.log) }.padding(.horizontal, 12)
                    header("Configuration")
                    VStack(spacing: 2) { row(.names); row(.settings) }.padding(.horizontal, 12)
                }.padding(.bottom, 12)
            }
        }.background(Color.grouped)
    }
}

/// The names list: rich rows (tile, name, address, and a note when it answers for everything under it).
struct NamesColumn: View {
    @ObservedObject var m: Model
    var collapsed: Bool
    var sidebarButton = false
    var wide = false
    func rowView(_ r: Record, last: Bool) -> some View {
        let on = !collapsed && m.selected == r.id
        return VStack(spacing: 0) {
            Button { m.choose(r.id) } label: {
                HStack(alignment: .center, spacing: 12) {
                    IconTile(name: r.name, symbol: "network", selected: on)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(r.name).font(T.body).foregroundStyle(on ? Color.white : Color.label).lineLimit(1).truncationMode(.middle)
                        Text(r.address).font(T.sub).monospacedDigit().foregroundStyle(on ? Color.white : Color.label2).lineLimit(1).truncationMode(.middle)
                        if r.wildcard { Text("Also *.\(r.name)").font(T.foot).foregroundStyle(on ? Color.white : Color.label2).lineLimit(1).truncationMode(.middle) }
                    }
                    Spacer(minLength: 4)
                    if collapsed { Image(systemName: "chevron.right").font(.system(size: 13, weight: .semibold)).foregroundStyle(Color.label3) }
                }.padding(.horizontal, 16).padding(.vertical, 10).frame(minHeight: 44).contentShape(Rectangle()).background(on ? Color.tintFill : Color.clear)
            }.buttonStyle(.plain)
            if !last { Hairline(inset: 57) }
        }.accessibilityElement(children: .ignore)
        .accessibilityLabel("\(r.name), \(r.address)\(r.wildcard ? ", also answers for everything under it" : "")").accessibilityAddTraits(on ? [.isButton, .isSelected] : .isButton)
    }
    var body: some View {
        VStack(spacing: 0) {
            NavBar(title: "Names",
                   leading: collapsed ? [BarItem(title: "‹ DNS", label: "DNS", action: { m.column = .sidebar })] : sidebarButton ? [BarItem(symbol: "sidebar.leading", label: "Show sidebar", action: { m.sidebarOverlay = true })] : [],
                   trailing: [BarItem(symbol: "plus", label: "Add Name", shortcut: ("n", .command), action: { m.sidebarOverlay = false; m.form = AddForm() })])
            if m.records.isEmpty {
                EmptyState(symbol: "list.bullet.rectangle", title: "No Names", message: "Give a machine of your network a name, like nas.home, and the server answers with its address.", action: ("Add Name…", { m.form = AddForm() }))
            } else {
                SearchField(text: $m.query).padding(.horizontal, 16).padding(.bottom, 8)
                if m.visible.isEmpty {
                    EmptyState(symbol: "magnifyingglass", title: "No Results", message: "No name or address matches “\(m.query)”.")
                } else {
                    Scroller {
                        VStack(alignment: .leading, spacing: 8) {
                            Text(m.countText).font(T.foot).foregroundStyle(Color.label2).padding(.horizontal, 16)
                            VStack(spacing: 0) { ForEach(Array(m.visible.enumerated()), id: \.element.id) { i, r in rowView(r, last: i == m.visible.count - 1) } }
                                .background(Color.groupedRow).clipShape(RoundedRectangle(cornerRadius: 10))
                        }.padding(.horizontal, 16).padding(.bottom, 24)
                    }
                }
            }
        }.background(Color.grouped)
    }
}

/// One name: what it answers for, its addresses, and Delete (decision: no confirmation).
struct NameDetail: View {
    @ObservedObject var m: Model
    var collapsed: Bool
    var body: some View {
        VStack(spacing: 0) {
            if let r = m.record {
                NavBar(title: r.name, leading: collapsed ? [BarItem(title: "‹ Names", label: "Back to Names", action: { m.column = .content })] : [],
                       trailing: [BarItem(symbol: "doc.on.doc", label: "Copy Address", action: { if pasteboardEnabled { NSPasteboard.general.clearContents(); NSPasteboard.general.setString(r.address, forType: .string) }; m.toast = "Copied" })], titleMiddleTruncated: true)
                Scroller {
                    VStack(alignment: .leading, spacing: 24) {
                        Section_(header: "Record") {
                            PropertyRow(key: "Name", value: r.name)
                            PropertyRow(key: "Address", value: r.address)
                            PropertyRow(key: "Type", value: family(r.address))
                            PropertyRow(key: "Every Name Under It", value: r.wildcard ? "Answered" : "Not answered", last: true)
                        }
                        Section_(header: "The Server Answers", footer: "Other machines on the network get this address when they ask.") {
                            Row(symbol: "arrow.right", title: r.name, value: r.address, last: !r.wildcard)
                            if r.wildcard { Row(symbol: "arrow.right", title: "*.\(r.name)", value: r.address, last: true) }
                        }
                        let sib = m.siblings(of: r)
                        if !sib.isEmpty {
                            Section_(header: "Also Answers With", footer: "A name with more than one address answers with each of them.") {
                                ForEach(Array(sib.enumerated()), id: \.element.id) { i, s in Row(symbol: nil, title: s.address, chevron: true, last: i == sib.count - 1, action: { m.choose(s.id) }) }
                            }
                        }
                        Section_(footer: m.siblings(of: r).isEmpty ? "To change an address, delete the name and add it again." : "Only this address is deleted; the name keeps its others. To change an address, delete it and add it again.") {
                            Row(symbol: "trash", title: sib0(r) ? "Delete This Address" : "Delete Name", danger: true, last: true, action: { m.deleteRecord(r.id) })
                        }
                    }.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 24).frame(maxWidth: .infinity, alignment: .leading)
                }
            } else {
                NavBar(title: "", leading: collapsed ? [BarItem(title: "‹ Names", label: "Back to Names", action: { m.column = .content })] : [])
                if m.records.isEmpty { Color.clear.frame(maxHeight: .infinity) }
                else { EmptyState(symbol: "list.bullet.rectangle", title: "No Name Selected", message: "Choose a name to see what the server answers for it.") }
            }
        }.background(Color.grouped)
    }
}
extension NameDetail { func sib0(_ r: Record) -> Bool { !m.siblings(of: r).isEmpty } }
struct PropertyRow: View {
    var key: String; var value: String; var last = false
    var body: some View {
        VStack(spacing: 0) {
            HStack(alignment: .firstTextBaseline, spacing: 12) {
                Text(key).font(T.body).foregroundStyle(Color.label2).frame(width: 112, alignment: .leading).fixedSize(horizontal: false, vertical: true)
                Text(value).font(T.body).foregroundStyle(Color.label).fixedSize(horizontal: false, vertical: true).frame(maxWidth: .infinity, alignment: .leading)
            }.padding(.horizontal, 16).padding(.vertical, 10).frame(minHeight: 44)
            if !last { Hairline() }
        }.accessibilityElement(children: .combine)
    }
}

/// The settings list: Port, Upstream Servers, Log Every Question, Docker.
struct SettingsColumn: View {
    @ObservedObject var m: Model
    var collapsed: Bool
    var sidebarButton = false
    var body: some View {
        VStack(spacing: 0) {
            NavBar(title: "Settings", leading: collapsed ? [BarItem(title: "‹ DNS", label: "DNS", action: { m.column = .sidebar })] : sidebarButton ? [BarItem(symbol: "sidebar.leading", label: "Show sidebar", action: { m.sidebarOverlay = true })] : [])
            Scroller {
                VStack(alignment: .leading, spacing: 24) {
                    Section_(header: "Server", footer: "Other machines ask on port \(m.port). The upstream servers are asked for every name that is not one of yours.") {
                        Row(symbol: "number", title: "Port", value: String(m.port), chevron: true, selected: !collapsed && m.setting == .port, last: false, action: { m.setting = .port; m.column = .detail })
                        Row(symbol: "arrow.up.forward.circle", title: "Upstream Servers", value: m.upstreams.isEmpty ? "None" : "\(m.upstreams.count)", chevron: true, selected: !collapsed && m.setting == .upstream, last: false, action: { m.setting = .upstream; m.column = .detail })
                        ToggleRow(title: "Log Every Question", on: m.logQueries, label: "Log every question") { m.toggleLogging() }
                    }
                    Section_(header: "Docker", footer: "The server is dnsmasq, in a container this app makes and keeps. It is removed when the server is turned off, and made again when something here changes.") {
                        Row(symbol: "shippingbox", title: "Docker", value: m.dockerLabel, chevron: true, selected: !collapsed && m.setting == .docker, last: false, action: { m.setting = .docker; m.column = .detail })
                        Row(symbol: nil, title: "Image", value: "dnsmasq 2.90", last: true)
                    }
                }.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 24).frame(maxWidth: .infinity, alignment: .leading)
            }
        }.background(Color.grouped)
    }
}

/// The editor for the chosen setting. Each setting is saved on its own.
struct SettingDetail: View {
    @ObservedObject var m: Model
    var collapsed: Bool
    var back: [BarItem] { collapsed ? [BarItem(title: "‹ Settings", label: "Back to Settings", action: { m.column = .content })] : [] }
    var body: some View {
        VStack(spacing: 0) {
            switch m.setting {
            case .port:
                let err = m.portTouched ? checkPort(m.portDraft) : nil
                NavBar(title: "Port", leading: back, trailing: [BarItem(title: "Save", label: "Save", confirm: true, enabled: m.portCanSave, shortcut: ("s", .command), action: { m.savePort() })])
                Scroller {
                    VStack(alignment: .leading, spacing: 24) {
                        Section_(footer: err ?? "Other machines ask on port \(m.port). Devices on a network normally expect 53.", footerError: err != nil) {
                            FieldRow(label: "Port", text: $m.portDraft, placeholder: "53", a11y: "Port", invalid: err != nil, mono: true, onCommit: { m.portTouched = true })
                        }
                        if m.portDirty { Section_ { Row(symbol: "arrow.uturn.backward", title: "Revert", tintTitle: true, last: true, action: { m.revertPort() }) } }
                    }.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 24).frame(maxWidth: .infinity, alignment: .leading)
                }
            case .upstream:
                let parsed = parseUpstreams(m.upDraft)
                let p = (list: parsed.list, error: m.upTouched ? parsed.error : nil)
                NavBar(title: "Upstream Servers", leading: back, trailing: [BarItem(title: "Save", label: "Save", confirm: true, enabled: m.upCanSave, shortcut: ("s", .command), action: { m.saveUpstreams() })])
                Scroller {
                    VStack(alignment: .leading, spacing: 24) {
                        Section_(footer: p.error ?? "These are asked for every name that is not one of yours: their addresses, apart by commas.", footerError: p.error != nil) {
                            FieldRow(label: "Servers", text: $m.upDraft, placeholder: "None: only your names are answered", a11y: "Upstream servers", invalid: p.error != nil, mono: true, onCommit: { m.upTouched = true })
                        }
                        if p.list.isEmpty { Section_(footer: p.error == nil ? "With none, the server answers only your own names." : nil) { Row(symbol: "nosign", title: "No upstream servers", last: true) } }
                        else {
                            Section_(header: "Servers") {
                                ForEach(Array(p.list.enumerated()), id: \.offset) { i, s in Row(symbol: "arrow.up.forward.circle", title: s, last: i == p.list.count - 1) }
                            }
                        }
                        if m.upDirty { Section_ { Row(symbol: "arrow.uturn.backward", title: "Revert", tintTitle: true, last: true, action: { m.revertUpstreams() }) } }
                    }.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 24).frame(maxWidth: .infinity, alignment: .leading)
                }
            case .docker:
                let err = m.hostError
                NavBar(title: "Docker", leading: back, trailing: [BarItem(title: "Connect", label: "Connect", confirm: true, enabled: m.hostCanConnect, action: { m.connect() })])
                Scroller {
                    VStack(alignment: .leading, spacing: 24) {
                        Section_(header: "Engine") {
                            PropertyRow(key: "Docker", value: m.dockerLabel)
                            PropertyRow(key: "Version", value: "27.0.3")
                            PropertyRow(key: "Image", value: "dnsmasq 2.90", last: true)
                        }
                        Section_(header: "Use Another Docker", footer: err ?? "Leave empty to use this machine, or type the address of another Docker.", footerError: err != nil) {
                            FieldRow(label: "Address", text: $m.hostDraft, placeholder: "This machine", a11y: "Docker address", invalid: err != nil, mono: true)
                        }
                    }.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 24).frame(maxWidth: .infinity, alignment: .leading)
                }
            case nil:
                NavBar(title: "", leading: back)
                EmptyState(symbol: "gearshape", title: "No Setting Selected", message: "Choose a setting to change it.")
            }
        }.background(Color.grouped)
    }
}

/// The server's own pane: the switch, why it is not answering, and an at-a-glance summary.
struct OverviewPane: View {
    @ObservedObject var m: Model
    var collapsed: Bool
    var sidebarButton = false
    var body: some View {
        VStack(spacing: 0) {
            NavBar(title: "Overview", leading: collapsed ? [BarItem(title: "‹ DNS", label: "DNS", action: { m.column = .sidebar })] : sidebarButton ? [BarItem(symbol: "sidebar.leading", label: "Show sidebar", action: { m.sidebarOverlay = true })] : [])
            if m.loading {
                VStack(spacing: 12) { Spinner(size: 28); Text("Asking Docker").font(T.sub).foregroundStyle(Color.label2) }.frame(maxWidth: .infinity, maxHeight: .infinity)
                    .accessibilityElement(children: .combine).accessibilityLabel("Asking Docker")
            } else if !m.dockerReachable {
                Scroller {
                    VStack(spacing: 24) {
                        EmptyState(symbol: "shippingbox", title: "Docker Isn’t Reachable", message: "The server runs in Docker, and nothing answered. Start Docker, or type the address of another one. Your names and settings are kept.").frame(minHeight: 200)
                        Section_(header: "Use Another Docker", footer: m.hostError ?? "Leave empty to use this machine.", footerError: m.hostError != nil) {
                            FieldRow(label: "Address", text: $m.hostDraft, placeholder: "This machine", a11y: "Docker address", invalid: m.hostError != nil, mono: true, last: false)
                            Row(symbol: nil, title: "Connect", tintTitle: true, last: true, action: { m.connect() })
                        }
                    }.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 24).frame(maxWidth: readableMax).frame(maxWidth: .infinity)
                }
            } else {
                Scroller {
                    VStack(alignment: .leading, spacing: 24) {
                        Section_ {
                            HStack(spacing: 12) {
                                StateDot(indicator: m.server.indicator)
                                VStack(alignment: .leading, spacing: 2) {
                                    Text("DNS Server").font(T.body).foregroundStyle(Color.label)
                                    Text(m.server.status(port: m.port)).font(T.sub).foregroundStyle(Color.label2)
                                }
                                Spacer()
                                SwitchView(on: m.server.enabled, label: "DNS Server", disabled: m.server.busy != .none) { m.setEnabled(!m.server.enabled) }
                            }.padding(.horizontal, 16).padding(.vertical, 10).frame(minHeight: 44)
                        }
                        if let w = m.server.warning { Banner(title: w.0, text: w.1, retry: { m.retry() }) }
                        Section_(header: "At a Glance", footer: "The server is dnsmasq, in a container this app makes and keeps. It is removed when the server is turned off, and made again when something changes. Your names and settings are kept either way.") {
                            Row(symbol: "list.bullet.rectangle", title: "Names", value: "\(Set(m.records.map(\.name)).count)", chevron: true, last: false, action: { m.chooseSection(.names) })
                            Row(symbol: "number", title: "Port", value: String(m.port), chevron: true, last: false, action: { m.section = .settings; m.setting = .port; m.column = .detail })
                            Row(symbol: "arrow.up.forward.circle", title: "Upstream Servers", value: m.upstreams.isEmpty ? "None" : "\(m.upstreams.count)", chevron: true, last: false, action: { m.section = .settings; m.setting = .upstream; m.column = .detail })
                            Row(symbol: "shippingbox", title: "Docker", value: m.dockerLabel, chevron: true, last: true, action: { m.section = .settings; m.setting = .docker; m.column = .detail })
                        }
                    }.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 24).frame(maxWidth: readableMax).frame(maxWidth: .infinity)
                }
            }
        }.background(Color.grouped)
    }
}

struct LogPane: View {
    @ObservedObject var m: Model
    var collapsed: Bool
    var sidebarButton = false
    var body: some View {
        VStack(spacing: 0) {
            NavBar(title: "Log", leading: collapsed ? [BarItem(title: "‹ DNS", label: "DNS", action: { m.column = .sidebar })] : sidebarButton ? [BarItem(symbol: "sidebar.leading", label: "Show sidebar", action: { m.sidebarOverlay = true })] : [])
            if !m.dockerReachable {
                EmptyState(symbol: "shippingbox", title: "Docker Isn’t Reachable", message: "The log is read from the server’s container. Connect to Docker from Overview.")
            } else if m.logAbsent {
                EmptyState(symbol: "text.alignleft", title: "No Log Yet", message: "The server has no container. It writes here once it is turned on.")
            } else {
                Scroller {
                    VStack(alignment: .leading, spacing: 8) {
                        Text("Container log".uppercased()).font(T.foot).foregroundStyle(Color.label2).padding(.horizontal, 16).accessibilityAddTraits(.isHeader)
                        VStack(alignment: .leading, spacing: 2) {
                            ForEach(Array(m.logLines.enumerated()), id: \.offset) { _, l in Text(l).font(T.monoSmall).foregroundStyle(Color.label).frame(maxWidth: .infinity, alignment: .leading).fixedSize(horizontal: false, vertical: true) }
                        }.padding(12).background(Color.groupedRow, in: RoundedRectangle(cornerRadius: 10)).textSelection(.enabled)
                        Text(m.logQueries ? "Every question is listed. It updates every 2 seconds while the server runs." : "Only start-up is listed. Turn on Log Every Question in Settings to see each question. It updates every 2 seconds while the server runs.")
                            .font(T.foot).foregroundStyle(Color.label2).padding(.horizontal, 16).fixedSize(horizontal: false, vertical: true)
                    }.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 24).frame(maxWidth: .infinity, alignment: .leading)
                }
            }
        }.background(Color.grouped)
    }
}

/// A confirmation that offers Undo for a delete (⌘Z); it stays 7 seconds, longer than a plain confirmation.
struct UndoToast: View {
    var text: String; var undo: () -> Void
    var body: some View {
        HStack(spacing: 12) {
            Label(text, systemImage: "checkmark.circle.fill").font(T.sub).foregroundStyle(Color.label).lineLimit(2)
            Button(action: undo) { Text("Undo").font(T.bodyBold).foregroundStyle(Color.tint).frame(minWidth: 44, minHeight: 44).contentShape(Rectangle()) }
                .buttonStyle(.plain).keyboardShortcut("z", modifiers: .command).accessibilityLabel("Undo delete")
        }.padding(.leading, 16).padding(.trailing, 8).frame(minHeight: 44)
        .background(Color.elevated, in: RoundedRectangle(cornerRadius: 14)).overlay(RoundedRectangle(cornerRadius: 14).stroke(Color.sep, lineWidth: 0.5)).compositingGroup()
        .shadow(color: .black.opacity(0.2), radius: 12, y: 4)
    }
}

// MARK: - The add sheet

struct AddSheet: View {
    @ObservedObject var m: Model
    @State var f: AddForm
    init(m: Model, form: AddForm) { self.m = m; _f = State(initialValue: form) }
    var body: some View {
        let err = m.addError(f)
        let n = normalizeName(f.name)
        VStack(spacing: 0) {
            NavBar(title: "New Name", leading: [BarItem(title: "Cancel", label: "Cancel", shortcut: (.escape, []), action: { m.form = f; m.cancelAdd() })],
                   trailing: [BarItem(title: "Add", label: "Add", confirm: true, enabled: m.canAdd(f), shortcut: (.return, []), action: { m.form = f; m.commitAdd() })])
            VStack(alignment: .leading, spacing: 24) {
                Section_(footer: err ?? "The server answers for the name with the address.", footerError: err != nil) {
                    FieldRow(label: "Name", text: $f.name, placeholder: "nas.home", a11y: "Name", invalid: err != nil && (f.nameTouched && checkName(f.name) != nil), last: false, onCommit: { f.nameTouched = true })
                    FieldRow(label: "Address", text: $f.address, placeholder: "192.168.1.10", a11y: "Address", invalid: err != nil && f.addressTouched && checkAddress(f.address) != nil, mono: true, onCommit: { f.addressTouched = true })
                }
                Section_(footer: f.wildcard ? "Also answers for *.\(n.isEmpty ? "name" : n), like www.\(n.isEmpty ? "name" : n)." : "Turn on to answer for names under this one too.") {
                    ToggleRow(title: "Every Name Under It", on: f.wildcard, label: "Every name under it") { f.wildcard.toggle() }
                }
            }.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 20).frame(maxWidth: .infinity, alignment: .leading)
        }
        .background(Color.grouped, in: RoundedRectangle(cornerRadius: 14)).shadow(color: .black.opacity(0.2), radius: 20, y: 10)
        .onChange(of: f) { _, v in m.form = v }
    }
}

// MARK: - Root

struct DnsView: View {
    @StateObject var m: Model
    init(script: String) { let model = Model(); model.apply(script: script); _m = StateObject(wrappedValue: model) }

    @ViewBuilder func content(collapsed: Bool, sidebarButton: Bool) -> some View {
        switch m.section {
        case .overview: OverviewPane(m: m, collapsed: collapsed, sidebarButton: sidebarButton)
        case .log: LogPane(m: m, collapsed: collapsed, sidebarButton: sidebarButton)
        case .names: NamesColumn(m: m, collapsed: collapsed, sidebarButton: sidebarButton)
        case .settings: SettingsColumn(m: m, collapsed: collapsed, sidebarButton: sidebarButton)
        }
    }
    @ViewBuilder func detail(collapsed: Bool) -> some View {
        if m.section == .names { NameDetail(m: m, collapsed: collapsed) } else { SettingDetail(m: m, collapsed: collapsed) }
    }
    @ViewBuilder func tier(window: CGFloat, sidebarButton: Bool) -> some View {
        let two = m.section.twoTier
        let cw: CGFloat = two ? listWidth(window, overlay: sidebarButton) : .infinity
        HStack(spacing: 0) {
            content(collapsed: false, sidebarButton: sidebarButton).frame(width: two ? cw : nil).frame(maxWidth: two ? nil : .infinity, maxHeight: .infinity)
            if two { Rectangle().fill(Color.sep).frame(width: 0.5); detail(collapsed: false).frame(maxWidth: .infinity, maxHeight: .infinity) }
        }
    }

    var body: some View {
        GeometryReader { geo in
            let w = geo.size.width
            let collapsed = w < railWidth
            let sw = sidebarWidth(w)
            ZStack {
                Color.grouped
                Group { if collapsed {
                    switch m.column {
                    case .sidebar: SidebarColumn(m: m, collapsed: true)
                    case .content: content(collapsed: true, sidebarButton: false)
                    case .detail: if m.section.twoTier { detail(collapsed: true) } else { content(collapsed: true, sidebarButton: false) }
                    }
                } else if w < 900 {
                    tier(window: w, sidebarButton: true)
                    if m.sidebarOverlay {
                        Color.black.opacity(0.4).ignoresSafeArea().onTapGesture { m.sidebarOverlay = false }
                        SidebarColumn(m: m, collapsed: false).frame(width: overlayWidth).compositingGroup().shadow(color: .black.opacity(0.3), radius: 20).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
                    }
                } else {
                    HStack(spacing: 0) {
                        SidebarColumn(m: m, collapsed: false).frame(width: sw)
                        Rectangle().fill(Color.sep).frame(width: 0.5)
                        tier(window: w, sidebarButton: false).frame(maxWidth: .infinity)
                    }
                } }
                .disabled(m.form != nil).accessibilityHidden(m.form != nil)
                overlays(w: w, compact: collapsed, geo: geo.size)
            }
            .onChange(of: collapsed || w >= 900) { _, hidden in if hidden { m.sidebarOverlay = false } }
        }
    }

    @ViewBuilder func overlays(w: CGFloat, compact: Bool, geo: CGSize) -> some View {
        if let f = m.form {
            Color.black.opacity(0.4).ignoresSafeArea()
            AddSheet(m: m, form: f).id("add").frame(maxWidth: min(540, geo.width - 32))
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: compact ? .top : .center).padding(.top, compact ? 24 : 0)
        }
        if m.discard, m.form != nil {
            if compact { Color.black.opacity(0.4).ignoresSafeArea() }
            else { Color.clear.contentShape(Rectangle()).onTapGesture { m.discard = false }.accessibilityHidden(true) }
            ActionSheet(title: "You have unsaved changes.", destructive: "Discard Changes", cancel: "Keep Editing", popover: !compact,
                        onDestructive: { m.discardAdd() }, onCancel: { m.discard = false })
                .compositingGroup().shadow(color: .black.opacity(compact ? 0 : 0.25), radius: 20, y: 8)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: compact ? .bottom : .topLeading)
                .padding(.top, compact ? 0 : max(0, (geo.height - 283) / 2) + 48).padding(.leading, compact ? 0 : max(12, (geo.width - min(540, geo.width - 32)) / 2 + 12))
        }
        if let t = m.toast {
            Group {
                if m.lastDeleted != nil, t.hasPrefix("Deleted") { UndoToast(text: t) { m.undoDelete() } } else { Toast(text: t) }
            }.frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottom).padding(.bottom, 24).padding(.horizontal, 16)
                .onAppear {
                    if !renderMode {
                        AccessibilityNotification.Announcement(t).post()
                        DispatchQueue.main.asyncAfter(deadline: .now() + (m.lastDeleted != nil ? 7 : 2)) { if m.toast == t { m.toast = nil; if t.hasPrefix("Deleted") { m.lastDeleted = nil } } }
                    }
                }
        }
    }
}

// MARK: - Self-test

@MainActor func selfTest() -> Bool {
    var ok = true, count = 0
    func check(_ name: String, _ c: Bool) { count += 1; print((c ? "PASS " : "FAIL ") + name); if !c { ok = false } }
    func agentErr<T>(_ r: Result<T, AgentError>) -> String? { if case .failure(let e) = r { return e.message }; return nil }
    // 003 names
    check("003 sorted by name then address", Model().sorted.map(\.id) == ["git.home|192.168.1.30", "home.lab|192.168.1.5", "nas.home|192.168.1.10", "plex.home|192.168.1.12", "plex.home|fd00::12", "printer.home|192.168.1.40", "router.home|192.168.1.1"])
    check("003 natural order: host2 before host10", { let m = Model(); m.records = [Record(name: "host10", address: "1.1.1.1"), Record(name: "host2", address: "1.1.1.2")]; return m.sorted.map(\.name) == ["host2", "host10"] }())
    check("003 count says names and addresses when they differ", Model().countText == "6 names, 7 addresses")
    check("003 count with one name", { let m = Model(); m.records = [sampleRecords[0]]; return m.countText == "1 name" }())
    check("003 tile index stable and in range", tileIndex("nas.home") == tileIndex("nas.home") && (0..<9).contains(tileIndex("git.home")) && Set(sampleRecords.map { tileIndex($0.name) }).count >= 4)
    // 004 add a name
    check("004 blank name is not an error", checkName("") == nil && checkName("   ") == nil)
    check("004 valid names", ["nas.home", "nas", "a-b.c-d.lab", "NAS.Home", "1.2.3.example", String(repeating: "a", count: 63)].allSatisfy { checkName($0) == nil })
    check("004 uppercase and a trailing dot are normalised", normalizeName(" NAS.Home. ") == "nas.home")
    check("004 an IPv4 address in the name field names the other field", checkName("192.168.1.10") == "This is an address: it goes in the other field.")
    check("004 an IPv6 address in the name field names the other field too", checkName("fd00::10") == "This is an address: it goes in the other field." && checkName("fd00::10", agent: true) == "The name is an address: it goes in the address field.")
    check("004 253 characters ok, 254 refused", checkName(([63, 63, 63, 61].map { String(repeating: "a", count: $0) }).joined(separator: ".")) == nil && checkName(String(repeating: "a.", count: 126) + "aa") == "A name is 253 characters at most.")
    check("004 characters other than letters digits hyphen dot", checkName("nas_home") == "Only letters, digits, hyphens and dots, like nas.home." && checkName("nas home") != nil && checkName("naß.home") != nil)
    check("004 empty label", checkName("a..b") == "There is nothing between two of its dots." && checkName(".a") != nil)
    check("004 label over 63", checkName(String(repeating: "a", count: 64)) == "A part between dots is 63 characters at most.")
    check("004 hyphen at an edge", checkName("-a.home") == "A part does not start or end with a hyphen." && checkName("a-.home") != nil)
    check("004 errors are one sentence", checkName("a..b_") == "Only letters, digits, hyphens and dots, like nas.home.")
    check("004 IPv4", ["0.0.0.0", "192.168.1.10", "255.255.255.255"].allSatisfy(isIPv4) && !["256.1.1.1", "1.2.3", "1.2.3.4.5", "a.b.c.d", "1..2.3", "01234.1.1.1", "192.168.001.010", "010.0.0.1"].contains(where: isIPv4))
    check("004 IPv6", ["::1", "::", "fd00::10", "2606:4700:4700::1111", "1:2:3:4:5:6:7:8", "FE80::1"].allSatisfy(isIPv6))
    check("004 IPv6 refused", !["1:2:3:4:5:6:7:8:9", "1::2::3", "fe80::1%en0", "::ffff:1.2.3.4", ":::", "12345::1", "g::1", "1:2:3:4:5:6:7::8"].contains(where: isIPv6))
    check("004 addresses are stored in one spelling", canonicalAddress(" FD00:0:0:0:0:0:0:12 ") == "fd00::12" && canonicalAddress("::1") == "::1" && canonicalAddress("::") == "::" && canonicalAddress("2001:DB8:0:0:1:0:0:1") == "2001:db8::1:0:0:1" && canonicalAddress("1:0:2:3:4:5:6:7") == "1:0:2:3:4:5:6:7" && canonicalAddress("1:0:0:0:0:0:0:0") == "1::" && canonicalAddress("192.168.1.10") == "192.168.1.10" && canonicalAddress("fd00::0012") == "fd00::12")
    check("004 two spellings of one address are one record", Model().addError(AddForm(name: "plex.home", address: "FD00:0:0:0:0:0:0:12")) == "plex.home has the address fd00::12 already.")
    check("004 address error names the form", checkAddress("192.168.1.300") == "Not an IP address, like 192.168.1.10 or fd00::10.")
    check("004 blank address is not an error", checkAddress("") == nil)
    let ma = Model(); ma.form = AddForm()
    check("004 Add disabled when both blank", !ma.canAdd(ma.form!))
    ma.form = AddForm(name: "pi.home", address: ""); check("004 Add disabled with no address", !ma.canAdd(ma.form!))
    ma.form = AddForm(name: "pi.home", address: "192.168.1.20"); check("004 Add enabled when both valid", ma.canAdd(ma.form!))
    ma.form = AddForm(name: "pi.home", address: "nope"); check("004 Add disabled with a bad address", !ma.canAdd(ma.form!))
    check("004 an error appears only for a field left behind", ma.addError(AddForm(name: "192.168.1.1", address: "")) == nil && ma.addError(AddForm(name: "192.168.1.1", address: "", nameTouched: true)) == "This is an address: it goes in the other field.")
    check("004 the first problem is the name's", ma.addError(AddForm(name: "a b", address: "x", nameTouched: true, addressTouched: true)) == "Only letters, digits, hyphens and dots, like nas.home.")
    check("004 duplicate pair refused with its own sentence", ma.addError(AddForm(name: "NAS.home.", address: "192.168.1.10")) == "nas.home has the address 192.168.1.10 already." && !ma.canAdd(AddForm(name: "nas.home", address: "192.168.1.10")))
    check("004 same name with another address is allowed", ma.canAdd(AddForm(name: "nas.home", address: "192.168.1.11")))
    let mfull = Model(); mfull.records = (0..<500).map { Record(name: "h\($0)", address: "10.0.0.1") }
    check("004 the 501st record is refused", mfull.addError(AddForm(name: "x", address: "1.1.1.1")) == "There can be 500 records at most." && !mfull.canAdd(AddForm(name: "x", address: "1.1.1.1")))
    ma.form = AddForm(name: "PI.home.", address: "FD00::20", wildcard: true); ma.commitAdd()
    check("004 adding stores the normalised record", ma.records.contains(Record(name: "pi.home", address: "fd00::20", wildcard: true)))
    check("004 the new name is selected in Names and the sheet closes", ma.selected == "pi.home|fd00::20" && ma.section == .names && ma.form == nil && ma.column == .detail)
    let mq = Model(); mq.apply(script: "search:nas"); mq.form = AddForm(name: "zeta.home", address: "1.1.1.1"); mq.commitAdd()
    check("004 adding clears a search that would hide it", mq.query == "" && mq.visible.map(\.name).contains("zeta.home"))
    check("004 a toast confirms", ma.toast == "Added pi.home")
    // 008 keep or discard
    let md = Model(); md.form = AddForm(); md.cancelAdd()
    check("008 cancel on an empty form leaves at once", md.form == nil && !md.discard)
    md.form = AddForm(name: "x"); md.cancelAdd(); check("008 cancel with typing asks", md.form != nil && md.discard)
    md.discard = false; check("008 keep editing keeps the typing", md.form?.name == "x")
    md.cancelAdd(); md.discardAdd(); check("008 discard leaves and adds nothing", md.form == nil && md.records == sampleRecords)
    md.form = AddForm(wildcard: true); md.cancelAdd(); check("008 a toggled switch counts as typing", md.discard)
    // 005 delete
    let mx = Model(); mx.choose("plex.home|fd00::12"); mx.deleteRecord("plex.home|fd00::12")
    check("005 deleting removes only that address", mx.records.contains(Record(name: "plex.home", address: "192.168.1.12")) && !mx.records.contains(Record(name: "plex.home", address: "fd00::12")))
    check("005 deleting closes the detail and says so", mx.selected == nil && mx.column == .content && mx.toast == "Deleted plex.home at fd00::12")
    check("005 deleting asks nothing", !mx.discard && mx.form == nil)
    mx.deleteRecord("nope|1"); check("005 deleting something already gone changes nothing", mx.records.count == 6)
    check("005 siblings list the other addresses of a name", Model().siblings(of: sampleRecords[2]).map(\.address) == ["fd00::12"] && Model().siblings(of: sampleRecords[0]).isEmpty)
    check("005 delete names the address", mx.toast == "Deleted plex.home at fd00::12")
    mx.undoDelete(); check("005 undo restores the record and opens it", mx.records.contains(Record(name: "plex.home", address: "fd00::12")) && mx.selected == "plex.home|fd00::12" && mx.toast == "Restored plex.home at fd00::12" && mx.lastDeleted == nil)
    mx.undoDelete(); check("005 a second undo does nothing", mx.records.count == 7)
    check("005 undo after the pair was added again does not duplicate", { let m = Model(); m.deleteRecord("git.home|192.168.1.30"); m.records.append(Record(name: "git.home", address: "192.168.1.30")); m.undoDelete(); return m.records.filter { $0.id == "git.home|192.168.1.30" }.count == 1 }())
    // 014 find
    let ms = Model(); ms.query = "PLEX"; check("014 by name, ignoring case", ms.visible.map(\.name) == ["plex.home", "plex.home"])
    ms.query = "192.168.1.4"; check("014 by address", ms.visible.map(\.name) == ["printer.home"])
    ms.query = "fd00"; check("014 by IPv6 address", ms.visible.count == 1)
    ms.query = "zzz"; check("014 no match", ms.visible.isEmpty)
    ms.query = "  "; check("014 blank restores all", ms.visible.count == 7)
    let mw = Model(); mw.choose("nas.home|192.168.1.10"); mw.query = "plex"; mw.normaliseSelection()
    check("014 a search leaves the open record open", mw.selected != nil)
    // 001/002 server
    check("001 off", Server().status(port: 53) == "Off" && Server().indicator == .off && Server().warning == nil)
    check("001 answering", Server(enabled: true, run: .running).status(port: 5353) == "Answering on port 5353" && Server(enabled: true, run: .running).warning == nil)
    check("001 older settings", Server(enabled: true, run: .running, current: false).status(port: 53) == "Running with older settings")
    check("001 restarting", Server(enabled: true, run: .restarting).status(port: 53) == "Restarting")
    check("001 not running for stopped and absent", Server(enabled: true, run: .stopped).status(port: 53) == "Not running" && Server(enabled: true, run: .absent).status(port: 53) == "Not running")
    check("001 busy states", Server(enabled: true, run: .running, busy: .turningOff).status(port: 53) == "Turning off" && Server(enabled: true, busy: .turningOn).status(port: 53) == "Working")
    check("006 no warning while the server is busy or off", Server(enabled: true, run: .absent, busy: .turningOn).warning == nil && Server(enabled: false, run: .stopped).warning == nil)
    check("006 warning titles", Server(enabled: true, run: .running, current: false).warning?.0 == "The server is running with older settings" && Server(enabled: true, run: .restarting).warning?.0 == "The server keeps restarting" && Server(enabled: true, run: .stopped).warning?.0 == "The server is not running")
    check("006 Docker's words win over the fallback", Server(enabled: true, run: .stopped, problem: "Port 53 is already in use on this machine.").warning?.1 == "Port 53 is already in use on this machine.")
    check("006 fallback reasons", Server(enabled: true, run: .absent).warning?.1 == "Its container is gone." && Server(enabled: true, run: .restarting).warning?.1 == "Its log says why." && Server(enabled: true, run: .stopped).warning?.1 == "Its container stopped.")
    let mo = Model(); mo.server = Server()
    mo.setEnabled(true); check("002 turning on answers", mo.server.answering && mo.server.status(port: 53) == "Answering on port 53")
    mo.setEnabled(false); check("002 turning off keeps the names and settings", !mo.server.enabled && mo.records.count == 7 && mo.upstreams == ["1.1.1.1", "1.0.0.1"] && mo.port == 53)
    let mc = Model(); mc.apply(script: "conflict"); check("006 a refusal is a state, not an error", mc.server.enabled && mc.server.warning != nil && mc.records.count == 7)
    mc.retry(); check("006 retry makes it answer", mc.server.answering && mc.server.warning == nil)
    let mbusy = Model(); mbusy.apply(script: "busy:on"); mbusy.setEnabled(false); check("002 a switch tapped during work does nothing", mbusy.server.busy == .turningOn && mbusy.server.enabled)
    check("002 the same value is not a change", { let m = Model(); m.setEnabled(true); return m.server.answering }())
    let mdd = Model(); mdd.apply(script: "dockerdown"); mdd.setEnabled(false); check("010 the switch does nothing without Docker", mdd.server.enabled)
    check("010 names stay editable without Docker", { mdd.form = AddForm(name: "a.home", address: "1.1.1.1"); mdd.commitAdd(); return mdd.records.count == 8 }())
    check("010 the sidebar says Docker is unreachable", mdd.dockerReachable == false)
    // 010 connect
    check("010 Docker address forms", ["tcp://docker.lan:2375", "ssh://me@docker.lan", "unix:///var/run/docker.sock", "10.0.0.5:2375"].allSatisfy { checkHost($0) == nil } && ["tcp://", "ssh://", "unix:///", "host:99999", "-x", "a b"].allSatisfy { checkHost($0) != nil })
    mdd.apply(script: "host-refused"); check("010 a refused connection has its own sentence", mdd.hostError == "Nothing answered at docker.lan. Check the address and that Docker is running.")
    mdd.connectRefused = nil
    check("010 host check", checkHost("") == nil && checkHost("192.168.1.5:2375") == nil && checkHost("docker.lan") == nil && checkHost("not a host!") == "The address is not one Docker can be reached at.")
    mdd.hostDraft = "bad host"; check("010 connect disabled for a bad address", !mdd.hostCanConnect)
    mdd.hostDraft = "docker.lan"; check("010 connect enabled for a good one", mdd.hostCanConnect)
    mdd.connect(); check("010 connecting reaches Docker and remembers the host", mdd.dockerReachable && mdd.dockerHost == "docker.lan" && mdd.dockerLabel == "docker.lan")
    mdd.hostDraft = ""; mdd.connect(); check("010 empty means this machine", mdd.dockerLabel == "This machine")
    check("003 the sidebar counts names, not addresses", Set(Model().records.map(\.name)).count == 6)
    // 007 settings
    check("007 port range", checkPort("1") == nil && checkPort("65535") == nil && checkPort("53") == nil && checkPort("0") != nil && checkPort("65536") != nil && checkPort("abc") != nil && checkPort("123456") != nil && checkPort("5 3") != nil && checkPort("-1") != nil)
    check("007 blank port gates Save only", checkPort("") == nil && { let m = Model(); m.portDraft = ""; return !m.portCanSave }())
    let mp = Model(); check("007 untouched port cannot save", !mp.portCanSave)
    mp.portDraft = "5353"; check("007 changed port can save", mp.portCanSave && mp.portDirty)
    mp.portDraft = "70000"; check("007 invalid port cannot save", !mp.portCanSave)
    mp.portDraft = "5353"; mp.savePort()
    check("007 saving remakes the server: older settings first", mp.server.status(port: mp.port) == "Running with older settings" && mp.server.warning != nil)
    mp.settle(); check("007 saving sets the port and the status follows", mp.port == 5353 && mp.server.status(port: mp.port) == "Answering on port 5353" && !mp.portDirty)
    mp.portDraft = "99"; mp.revertPort(); check("007 revert restores the saved port", mp.portDraft == "5353")
    let up = parseUpstreams("1.1.1.1, 1.0.0.1  2606:4700:4700::1111")
    check("007 upstream list is split on commas and spaces", up.list == ["1.1.1.1", "1.0.0.1", "2606:4700:4700::1111"] && up.error == nil)
    check("007 repeats collapse and order is kept", parseUpstreams("8.8.8.8, 1.1.1.1, 8.8.8.8").list == ["8.8.8.8", "1.1.1.1"])
    check("007 empty is allowed", parseUpstreams("").list.isEmpty && parseUpstreams("").error == nil)
    check("007 a bad server is named", parseUpstreams("1.1.1.1, dns.google").error == "dns.google is not an IP address, like 1.1.1.1 or 2606:4700:4700::1111.")
    check("007 nine servers refused, eight allowed", parseUpstreams((1...8).map { "10.0.0.\($0)" }.joined(separator: ",")).error == nil && parseUpstreams((1...9).map { "10.0.0.\($0)" }.joined(separator: ",")).error == "Eight servers at most.")
    check("007 nine servers that repeat are really one", parseUpstreams(String(repeating: "1.1.1.1,", count: 12)).error == nil)
    check("007 text over 400 characters refused", parseUpstreams(String(repeating: "1", count: 401)).error != nil)
    let mt = Model(); mt.upDraft = "1.1.1.1, 9"; mt.portDraft = "99999"
    check("007 errors show only after the field is left", !mt.upTouched && !mt.portTouched); mt.upTouched = true; mt.revertUpstreams(); check("007 revert clears the touched state", !mt.upTouched)
    let mu = Model(); check("007 unchanged upstreams cannot save", !mu.upCanSave)
    mu.upDraft = "9.9.9.9"; check("007 changed upstreams can save", mu.upCanSave)
    mu.upDraft = "9.9.9.9, nope"; check("007 an invalid list cannot save", !mu.upCanSave && mu.upDirty)
    mu.upDraft = ""; mu.saveUpstreams(); check("007 saving none is allowed and says what it means", mu.upstreams.isEmpty && mu.upstreamSummary == "None")
    mu.upDraft = "1.1.1.1"; mu.revertUpstreams(); check("007 revert restores the saved list", mu.upDraft == "")
    let ml = Model(); ml.toggleLogging(); check("007 logging toggles at once", !ml.logQueries); ml.toggleLogging(); check("007 and back", ml.logQueries)
    // 009 log
    let mg = Model(); check("009 log has questions when logging is on", mg.logLines.contains { $0.contains("query[A] nas.home") })
    mg.logQueries = false; check("009 log has only start-up when logging is off", !mg.logLines.contains { $0.contains("query[") } && mg.logLines.count == 4)
    mg.server = Server(); check("009 no container means the empty message", mg.logAbsent)
    mg.server = Server(enabled: true, run: .running); check("009 a running server has a log", !mg.logAbsent)
    // 011 to 013 agents
    let ag = Model(); ag.server = Server(); let l = ag.listRecords()
    check("011 list returns server, upstreams and sorted records", l.server == Model.AgentServer(enabled: false, state: "absent", current: true, docker: "reachable", port: 53, problem: nil) && l.upstreams == ["1.1.1.1", "1.0.0.1"] && l.records == ag.sorted)
    check("011 listing changes nothing", ag.records == sampleRecords && ag.server == Server())
    check("011 the state is one of four words", Set(["running", "stopped", "restarting", "absent"]).isSuperset(of: [Run.running, .stopped, .restarting, .absent].map(\.rawValue)))
    var r = ag.addRecord(name: "NAS2.Home.", address: "192.168.1.11")
    check("012 add normalises and defaults subdomains to false", agentErr(r) == nil && ag.records.contains(Record(name: "nas2.home", address: "192.168.1.11", wildcard: false)))
    check("012 add while the server is off keeps it off", ag.server == Server())
    _ = ag.addRecord(name: "wild.home", address: "10.0.0.9", subdomains: true); check("012 add with subdomains", ag.records.contains(Record(name: "wild.home", address: "10.0.0.9", wildcard: true)))
    check("012 add result carries the server", { if case .success(let s) = ag.addRecord(name: "z.home", address: "10.0.0.10") { return s.server.state == "absent" && s.record == Record(name: "z.home", address: "10.0.0.10") }; return false }())
    check("012 duplicate refused", agentErr(ag.addRecord(name: "nas.home", address: "192.168.1.10")) == "nas.home has the address 192.168.1.10 already.")
    check("012 bad name refused", agentErr(ag.addRecord(name: "a b", address: "1.1.1.1")) == "Only letters, digits, hyphens and dots, like nas.home.")
    check("012 an address as the name refused", agentErr(ag.addRecord(name: "10.0.0.1", address: "10.0.0.2")) == "The name is an address: it goes in the address field.")
    check("012 blank name refused", agentErr(ag.addRecord(name: " ", address: "1.1.1.1")) == "The name is blank.")
    check("012 bad address names the text", agentErr(ag.addRecord(name: "a.home", address: "999.1.1.1")) == "999.1.1.1 is not an IP address, like 192.168.1.10 or fd00::10.")
    check("012 limit", agentErr(mfull.addRecord(name: "x", address: "1.1.1.1")) == "There can be 500 records at most.")
    check("012 agents see Docker unreachable and the older-settings flag", { let m = Model(); m.apply(script: "dockerdown"); let s = m.agentServer; return s.docker == "unreachable" && s.problem == "Docker cannot be reached." }() && { let m = Model(); m.apply(script: "run:older"); return !m.agentServer.current && m.agentServer.state == "running" }())
    check("012 a running server is remade after an agent adds a name", { let m = Model(); _ = m.addRecord(name: "z.home", address: "1.1.1.1"); let older = !m.server.current; m.settle(); return older && m.server.answering }())
    check("013 remove accepts another spelling of the address", { let m = Model(); if case .success(let r) = m.removeRecord(name: "plex.home", address: "FD00:0:0:0:0:0:0:12") { return r.removed == 1 }; return false }())
    let n0 = ag.records.count
    if case .success(let rm) = ag.removeRecord(name: "PLEX.home") { check("013 remove by name removes every address", rm.removed == 2 && ag.records.count == n0 - 2) } else { check("013 remove by name removes every address", false) }
    if case .success(let rm) = ag.removeRecord(name: "nas.home", address: "192.168.1.10") { check("013 remove by name and address removes one", rm.removed == 1) } else { check("013 remove one", false) }
    check("013 nothing to remove refused", agentErr(ag.removeRecord(name: "nope.home")) == "There is no such record." && agentErr(ag.removeRecord(name: "git.home", address: "9.9.9.9")) == "There is no such record.")
    _ = r; r = .failure(AgentError(""))
    let mr = Model(); mr.choose("git.home|192.168.1.30"); _ = mr.removeRecord(name: "git.home")
    check("013 a window open on a removed record returns to the list", mr.selected == nil && mr.column == .content)
    let mr2 = Model(); mr2.choose("git.home|192.168.1.30"); _ = mr2.addRecord(name: "new.home", address: "1.1.1.1")
    check("012 a window open on a record keeps it when another is added", mr2.selected == "git.home|192.168.1.30")
    // keys and navigation
    let mk = Model(); mk.apply(script: "section:log"); check("keys section", mk.section == .log && mk.column == .detail)
    mk.chooseSection(.names); check("sidebar to a two-tier section lands on its list", mk.column == .content)
    mk.choose("nas.home|192.168.1.10"); mk.chooseSection(.settings); check("another section keeps the open name but shows its list", mk.column == .content && mk.selected != nil)
    let mq3 = Model(); mq3.apply(script: "search:nas"); mq3.chooseSection(.overview); check("leaving Names clears the search", mq3.query == "")
    check("004 sheet closes sidebar overlay", { let m = Model(); m.sidebarOverlay = true; m.form = AddForm(name: "a", address: "1.1.1.1"); m.commitAdd(); return !m.sidebarOverlay }())
    // contrast: text 4.5:1 on its real surface, graphics 3:1, both appearances
    for (n, a) in [("light", NSAppearance.Name.aqua), ("dark", NSAppearance.Name.darkAqua)] {
        for (i, tile) in Tok.palette.enumerated() { check("NFR \(n) tile \(i) glyph >= 3 (graphic)", contrast(Tok.glyph(on: tile, a), tile, a) >= 3) }
        let pairs: [(String, NSColor, NSColor)] = [
            ("label/grouped", Tok.label, Tok.bgGroupedElevated), ("label2/grouped", Tok.label2, Tok.bgGroupedElevated), ("label2/row", Tok.label2, Tok.bgGroupedElevated2),
            ("label2/elevated", Tok.label2, Tok.bgElevated), ("tint/grouped", Tok.tint, Tok.bgGroupedElevated), ("tint/row", Tok.tint, Tok.bgGroupedElevated2),
            ("red/row", Tok.red, Tok.bgGroupedElevated2), ("red/grouped", Tok.red, Tok.bgGroupedElevated), ("red/elevated", Tok.red, Tok.bgElevated),
            ("white/tint-fill", .white, Tok.tintFill),
            ("label2/search field", Tok.label2, flat(Tok.fill4, over: Tok.bgGroupedElevated, a)),
            ("warning glyph/row", Dot.warn, Tok.bgGroupedElevated2),
        ]
        for (name, fg, bg) in pairs {
            let c = contrast(fg, bg, a); print(String(format: "INFO %@ %@ %.2f", n, name, c))
            check("NFR \(n) \(name) >= \(name.hasPrefix("warning") ? 3 : 4.5)", c >= (name.hasPrefix("warning") ? 3 : 4.5))
        }
        for (name, ind) in [("on", Indicator.on), ("warn", .warn), ("bad", .bad), ("off", .off)] {
            let c = contrast(Dot.color(ind), Tok.bgGroupedElevated2, a); print(String(format: "INFO %@ status dot %@ %.2f", n, name, c))
            check("NFR \(n) status dot \(name) >= 3 (graphic)", c >= 3)
        }
        // The standard iPadOS look (no outline, no darker fill added for contrast): these are what Apple's own controls measure,
        // reported, not asserted. The thumb position and the "On" / "Off" value carry the state too.
        let swOn = contrast(Tok.switchOn, Tok.bgGroupedElevated2, a), swThumb = contrast(.white, Tok.switchOn, a)
        let swOff = contrast(flat(Tok.fill, over: Tok.bgGroupedElevated2, a), Tok.bgGroupedElevated2, a)
        print(String(format: "MEASURED known limit %@: switch on-track (system green) on row %.2f, thumb on on-track %.2f, off-track on row %.2f (graphics, 3:1 asked)", n, swOn, swThumb, swOff))
        let ring = Tok.palette.map { contrast($0, Tok.tintFill, a) }
        print(String(format: "MEASURED known limit %@: icon tile on the selected row's tint fill, no ring: lowest %.2f, highest %.2f over 9 tiles (graphic, 3:1 asked)", n, ring.min()!, ring.max()!))
    }
    // sizes
    check("LAYOUT column widths follow the shared spec: sidebar min(280, max(200, w * 0.286)), content min(300, max(220, w * 0.306))",
          sidebarWidth(980) == 280 && abs(contentWidth(980) - 299.88) < 0.01 && abs(sidebarWidth(700) - 200.2) < 0.01 && contentWidth(700) == 220 && sidebarWidth(1600) == 280 && contentWidth(1600) == 300 && sidebarWidth(500) == 200)
    check("LAYOUT the sidebar overlay is 280 and the list beside the detail below 900 is never narrower, so the overlay never cuts the detail", overlayWidth == 280 && (700..<900).allSatisfy { listWidth(CGFloat($0), overlay: true) >= 280 } && listWidth(980, overlay: false) == contentWidth(980))
    check("LAYOUT the detail column keeps at least 400 at the default window", 980 - sidebarWidth(980) - 0.5 - contentWidth(980) - 0.5 >= 399)
    print(ok ? "ALL PASS (\(count) checks)" : "SOME FAILED (\(count) checks)")
    return ok
}

// MARK: - Entry

func argument(_ name: String) -> String? {
    let a = CommandLine.arguments
    guard let i = a.firstIndex(of: name), i + 1 < a.count else { return nil }
    return a[i + 1]
}
let defaultKeys = "select:nas.home|192.168.1.10"

@MainActor func renderGrab(to path: String) -> Bool {
    let parts = (argument("--size") ?? "980x640").split(separator: "x").compactMap { Double($0) }
    guard parts.count == 2 else { return false }
    let view = DnsView(script: argument("--keys") ?? defaultKeys)
        .frame(width: parts[0], height: parts[1])
        .environment(\.colorScheme, argument("--appearance") == "dark" ? .dark : .light)
    let renderer = ImageRenderer(content: view)
    renderer.scale = 2
    guard let tiff = renderer.nsImage?.tiffRepresentation, let rep = NSBitmapImageRep(data: tiff),
          let png = rep.representation(using: .png, properties: [:]) else { return false }
    return (try? png.write(to: URL(fileURLWithPath: path))) != nil
}

@main
struct DnsApp: App {
    init() {
        if CommandLine.arguments.contains("--selftest") { exit(MainActor.assumeIsolated { selfTest() } ? 0 : 1) }
        if let out = argument("--render") { exit(MainActor.assumeIsolated { renderGrab(to: out) } ? 0 : 1) }
        autoSettle = true
        NSApplication.shared.setActivationPolicy(.regular)
        DispatchQueue.main.async { NSApplication.shared.activate(ignoringOtherApps: true) }
    }
    var body: some Scene {
        WindowGroup("DNS") {
            DnsView(script: argument("--keys") ?? defaultKeys).frame(minWidth: 360, minHeight: 420)
        }
        .defaultSize(width: 980, height: 640)
    }
}
