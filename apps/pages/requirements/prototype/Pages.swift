// Pages: a single-file SwiftUI prototype of the Pages window (designs/002-pages-window.md).
//
// Build and run (macOS 14 or later):
//   swiftc -parse-as-library -swift-version 5 -O Pages.swift -o /tmp/Pages && /tmp/Pages
// Check the story criteria without a window:
//   /tmp/Pages --selftest
// Render a screen grab at an exact size, with no window (used by the swift-prototypes capture script):
//   /tmp/Pages --render out.png --size 980x640 --appearance dark --keys 'many,select:Docs'
//
// `--keys` is a comma-separated script of states, applied in order. Tokens:
//   many (nine sample sites) | empty | alloff | allmissing | select:<site> | section:sites|settings|log
//   | col:sidebar|content|detail (narrow windows) | search:<text> | sidebar (intermediate widths)
//   | stale | stopped | restarting | rebuilding | turningoff | working:<site> | dockerdown | remote | loadfail
//   | add | add-error:<kind> | edit | edit-error | discard | remove | settings-error | settings-dirty
//   | logfail | nolog
//   add-error kinds: port | folder-missing | nothing | hostname | shared | clash | host-clash
//
// Built from the vault's stories, decisions and index, and the vos ui-styleguide (tokens, type ramp, rule ids in
// comments). Colours are the tokens in packages/ui/src/styles/tokens.css, written out here because SwiftUI cannot read
// CSS. Sizes are the type ramp in points. The vos font (Inter) is replaced by the system font. In --render, text
// fields and scroll views are static stand-ins (ImageRenderer cannot draw AppKit controls); the live window uses real
// TextField and ScrollView. The server, Docker and the disk are simulated by the engine; nothing is served.

import SwiftUI
import AppKit

// MARK: - Engine (no UI, so --selftest can drive it)

struct Site: Equatable, Identifiable { var id: Int; var name: String; var folder: String; var port: Int; var hostnames: [String]; var enabled: Bool }
enum ContainerState: String { case absent, running, restarting, stopped }
enum Field { case name, folder, port, hostnames }
struct Issue: Equatable { var field: Field; var message: String }
struct Input: Equatable { var name = ""; var folder = ""; var port = ""; var hostnames = "" }
struct Cleaned: Equatable { var name: String; var folder: String; var port: Int; var hostnames: [String] }

enum Limits { static let sites = 100, hostnames = 20, name = 80, folder = 1024, hostname = 253, label = 63 }
let machine = "studio.local"

func byName(_ a: Site, _ b: Site) -> Bool {
    let c = a.name.localizedCaseInsensitiveCompare(b.name)
    return c == .orderedSame ? a.id < b.id : c == .orderedAscending
}

/// "" is no port (0). Anything else must be a whole number from 1 to 65535.
func parsePort(_ raw: String) -> Int? {
    let t = raw.trimmingCharacters(in: .whitespaces)
    if t.isEmpty { return 0 }
    guard t.allSatisfy({ $0.isASCII && $0.isNumber }), let n = Int(t), (1...65535).contains(n) else { return nil }
    return n
}
let portMessage = "The port is a number from 1 to 65535, like 8081."

/// Lowercased, trailing dot trimmed, de-duplicated, sorted. Letters, digits, hyphens and dots only; a part cannot start or end with a hyphen.
func normalizeHostnames(_ raw: String) -> (list: [String], error: String?) {
    let parts = raw.split(whereSeparator: { $0 == "," || $0 == " " || $0 == "\n" || $0 == "\t" }).map(String.init)
    var out = Set<String>()
    for p in parts {
        var h = p.lowercased(); if h.hasSuffix(".") { h.removeLast() }
        let labels = h.split(separator: ".", omittingEmptySubsequences: false)
        let okChars = h.allSatisfy { $0.isASCII && ($0.isLetter || $0.isNumber || $0 == "-" || $0 == ".") }
        let okLabels = !h.isEmpty && !labels.contains { $0.isEmpty || $0.count > Limits.label || $0.hasPrefix("-") || $0.hasSuffix("-") }
        if okChars && h.count > Limits.hostname { return ([], "A hostname can be \(Limits.hostname) characters at most.") }
        if okChars && labels.contains(where: { $0.count > Limits.label }) { return ([], "Each part of a hostname can be \(Limits.label) characters at most.") }
        if !okChars || !okLabels { return ([], "“\(p)” is not a hostname. Use letters, digits, hyphens and dots, like blog.home.") }
        out.insert(h)
    }
    if out.count > Limits.hostnames { return ([], "Use \(Limits.hostnames) hostnames or fewer.") }
    return (out.sorted(), nil)
}

/// An absolute path, trailing slashes trimmed; the bare root and control characters are refused.
func normalizeFolder(_ raw: String) -> (path: String, error: String?) {
    var p = raw.trimmingCharacters(in: .whitespaces)
    if p.unicodeScalars.contains(where: { CharacterSet.controlCharacters.contains($0) }) { return (p, "The folder has a character that cannot be in a path.") }
    if !p.hasPrefix("/") { return (p, "Use the full path of a folder, like /Users/me/Sites/blog.") }
    if p.count > Limits.folder { return (p, "Use \(Limits.folder) characters or fewer for the folder.") }
    var parts: [Substring] = []
    for c in p.split(separator: "/") { if c == "." { continue }; if c == ".." { if !parts.isEmpty { parts.removeLast() }; continue }; parts.append(c) }
    p = "/" + parts.joined(separator: "/")
    while p.count > 1 && p.hasSuffix("/") { p.removeLast() }
    if p == "/" || p.isEmpty { return (p, "Choose a folder, not the root of the disk.") }
    if p.count > Limits.folder { return (p, "Use \(Limits.folder) characters or fewer for the folder.") }
    return (p, nil)
}

/// The checks that need only the typed values and the other sites. A blank is not an error (it gates the button, FORM-16).
/// One sentence, the first problem, with the field it is about.
func check(_ i: Input, editing id: Int?, sites: [Site], sharedPort: Int) -> (issue: Issue?, cleaned: Cleaned?) {
    let name = i.name.trimmingCharacters(in: .whitespacesAndNewlines)
    if name.count > Limits.name { return (Issue(field: .name, message: "Use \(Limits.name) characters or fewer for the name."), nil) }
    var folder = ""
    if !i.folder.trimmingCharacters(in: .whitespaces).isEmpty {
        let f = normalizeFolder(i.folder); if let e = f.error { return (Issue(field: .folder, message: e), nil) }; folder = f.path
    }
    guard let port = parsePort(i.port) else { return (Issue(field: .port, message: portMessage), nil) }
    let h = normalizeHostnames(i.hostnames)
    if let e = h.error { return (Issue(field: .hostnames, message: e), nil) }
    let others = sites.filter { $0.id != id }
    if port != 0 {
        if port == sharedPort { return (Issue(field: .port, message: "Port \(port) is the port for hostnames. Choose another."), nil) }
        if let o = others.first(where: { $0.port == port }) { return (Issue(field: .port, message: "Port \(port) is the own port of \(o.name)."), nil) }
    }
    for host in h.list { if let o = others.first(where: { $0.hostnames.contains(host) }) { return (Issue(field: .hostnames, message: "\(host) belongs to \(o.name) already."), nil) } }
    if id == nil && sites.count >= Limits.sites { return (Issue(field: .name, message: "There can be \(Limits.sites) sites at most."), nil) }
    let complete = !name.isEmpty && !folder.isEmpty && (port != 0 || !h.list.isEmpty)
    return (nil, complete ? Cleaned(name: name, folder: folder, port: port, hostnames: h.list) : nil)
}

/// "machine:port" for the site's own port, then each hostname on the shared port (left out when it is 80).
func addresses(of s: Site, sharedPort: Int) -> [String] {
    (s.port != 0 ? ["\(machine):\(s.port)"] : []) + s.hostnames.map { sharedPort == 80 ? $0 : "\($0):\(sharedPort)" }
}

enum Section: Equatable { case sites, settings, log }
enum Col { case sidebar, content, detail }
enum Light { case idle, green, orange, red }
struct Status: Equatable { var label: String; var light: Light; var spinner = false }
struct Problem: Equatable { var title: String; var detail: String }
enum SiteState: Equatable { case off, missing(String), applying, served }
enum Docker: Equatable { case thisMachine, remote(String) }
struct SiteForm: Equatable {
    var id: Int? = nil; var input = Input(); var original = Input(); var refusal: Issue? = nil; var refusedFolder = ""
    var dirty: Bool { input != original }
    var title: String { id == nil ? "New Site" : "Edit Site" }
    var confirm: String { id == nil ? "Add" : "Save" }
}
enum Alert: Equatable { case remove(Int) }

struct ServerInfo: Equatable { var state: String; var sharedPort: Int; var problem: String? }
struct AgentSite: Equatable { var id: Int; var served: Bool; var name: String; var folder: String; var port: Int; var hostnames: [String]; var enabled: Bool; var problem: String? }
struct RemoveOutcome: Equatable { var removed: Int; var server: ServerInfo }
enum AgentResult<T: Equatable>: Equatable { case ok(T), fail(String) }

let fsSample: [String: Bool] = ["/Users/me/Sites/blog": true, "/Users/me/Sites/docs": true, "/Users/me/Sites/photos": true, "/Users/me/Sites/status": true,
                                "/Users/me/Sites/shop": true, "/Users/me/Sites/wiki": true, "/Users/me/Sites/recipes": true, "/Users/me/Sites/demo": true,
                                "/Users/me/notes.txt": false]
func sample(_ many: Bool) -> [Site] {
    var s = [
        Site(id: 1, name: "Blog", folder: "/Users/me/Sites/blog", port: 8081, hostnames: ["blog.home"], enabled: true),
        Site(id: 2, name: "Docs", folder: "/Users/me/Sites/docs", port: 0, hostnames: ["docs.home", "handbook.home"], enabled: true),
        Site(id: 3, name: "Photos", folder: "/Users/me/Sites/photos", port: 8083, hostnames: [], enabled: false)]
    if many { s += [
        Site(id: 4, name: "Portfolio", folder: "/Users/me/Sites/portfolio", port: 8090, hostnames: [], enabled: true),
        Site(id: 5, name: "Status", folder: "/Users/me/Sites/status", port: 8084, hostnames: ["status.home"], enabled: true),
        Site(id: 6, name: "Shop", folder: "/Users/me/Sites/shop", port: 0, hostnames: ["shop.home"], enabled: false),
        Site(id: 7, name: "Wiki", folder: "/Users/me/Sites/wiki", port: 8086, hostnames: ["wiki.home"], enabled: true),
        Site(id: 8, name: "Recipes", folder: "/Users/me/Sites/recipes", port: 8087, hostnames: [], enabled: true),
        Site(id: 9, name: "Demo", folder: "/Users/me/Sites/demo", port: 8088, hostnames: [], enabled: false)] }
    return s
}
let sampleLog = [
    "192.168.1.24 - - [30/Nov/2026:09:14:02 +0000] \"GET / HTTP/1.1\" 200 5120 \"-\" \"Safari/17\"",
    "192.168.1.24 - - [30/Nov/2026:09:14:02 +0000] \"GET /style.css HTTP/1.1\" 200 2210 \"-\" \"Safari/17\"",
    "192.168.1.31 - - [30/Nov/2026:09:15:40 +0000] \"GET /favicon.ico HTTP/1.1\" 404 153 \"-\" \"Chrome/120\"",
    "192.168.1.24 - - [30/Nov/2026:09:16:11 +0000] \"GET /posts/hello/ HTTP/1.1\" 200 3894 \"-\" \"Safari/17\""]

@MainActor final class Model: ObservableObject {
    @Published var sites: [Site] = sample(false)
    @Published var nextId = 10
    @Published var sharedPort = 80
    @Published var draftPort = "80"
    @Published var container: ContainerState = .running
    @Published var current = true            // the running container matches the saved settings
    @Published var serverProblem: String? = nil
    @Published var rebuilding = false
    @Published var turningOff = false
    @Published var busy: Set<Int> = []
    @Published var docker: Docker = .thisMachine
    @Published var dockerDraft = ""
    @Published var dockerDown = false
    @Published var dockerAnswers = false   // simulated: whether Docker answers when the person tries again
    @Published var dockerError: String? = nil
    @Published var fs = fsSample
    @Published var log = sampleLog
    @Published var logFailed = false
    @Published var section: Section = .sites
    @Published var column: Col = .sidebar
    @Published var selected: Int?
    @Published var query = "" { didSet { if let s = selected, !visible.contains(where: { $0.id == s }) { selected = nil } } }
    @Published var sheet: SiteForm?
    @Published var alert: Alert?
    @Published var discard = false
    @Published var sidebarOverlay = false
    @Published var loadFailed = false
    @Published var opened: String?

    // MARK: derived state
    var sorted: [Site] { sites.sorted(by: byName) }
    func matches(_ s: Site) -> Bool {
        let q = query.trimmingCharacters(in: .whitespaces).lowercased()
        return q.isEmpty || s.name.lowercased().contains(q) || s.folder.lowercased().contains(q) || s.hostnames.contains { $0.contains(q) }
    }
    var visible: [Site] { sorted.filter(matches) }
    var site: Site? { sites.first { $0.id == selected } }
    var local: Bool { docker == .thisMachine }
    var dockerLabel: String { if case .remote(let a) = docker { return "Docker at \(a.replacingOccurrences(of: "tcp://", with: "").replacingOccurrences(of: "ssh://", with: ""))" }; return "Docker on this machine" }
    /// Only this machine's own Docker can be asked about folders (decision 007).
    func folderProblem(_ path: String) -> String? {
        guard local else { return nil }
        switch fs[path] { case nil: return "The folder is not there."; case false?: return "That is a file, not a folder."; default: return nil }
    }
    func state(of s: Site) -> SiteState {
        if !s.enabled { return .off }
        if let p = folderProblem(s.folder) { return .missing(p) }
        return container == .running && current && !rebuilding && !turningOff ? .served : .applying
    }
    var servable: [Site] { sites.filter { $0.enabled && folderProblem($0.folder) == nil } }
    var inFlight: Bool { !busy.isEmpty || rebuilding }

    var status: Status {
        if rebuilding { return Status(label: servable.isEmpty ? "Turning off" : "Restarting", light: .orange, spinner: true) }
        if turningOff { return Status(label: "Turning off", light: .orange, spinner: true) }
        if servable.isEmpty {
            if sites.isEmpty { return Status(label: "No sites yet", light: .idle) }
            if !sites.contains(where: { $0.enabled }) { return Status(label: "Every site is off", light: .idle) }
            return Status(label: "Nothing to serve", light: .orange)
        }
        switch container {
        case .running where current: return Status(label: "Serving \(servable.count) site\(servable.count == 1 ? "" : "s")", light: .green)
        case .running: return Status(label: "Running with older settings", light: .orange)
        case .restarting: return Status(label: "Keeps restarting", light: .orange)
        default: return Status(label: "Not running", light: .red)
        }
    }
    /// A warning only when sites should be served and the server is not serving them as configured (story 008).
    var problem: Problem? {
        if rebuilding || turningOff || servable.isEmpty { return nil }
        let because = serverProblem
        switch container {
        case .running where current: return nil
        case .running: return Problem(title: "The server is running with older settings", detail: because ?? "A change has not reached it yet.")
        case .restarting: return Problem(title: "The server keeps restarting", detail: because ?? "Its container stops as soon as it starts.")
        case .stopped: return Problem(title: "The server is not running", detail: because ?? "Its container stopped: exited (137).")
        case .absent: return Problem(title: "The server is not running", detail: because ?? "Its container is gone.")
        }
    }
    var banner: Problem? { dockerDown ? Problem(title: "Docker is not reachable", detail: "Your sites are kept. Try again, or connect to another Docker in Settings.") : problem }
    var serverInfo: ServerInfo { ServerInfo(state: rebuilding || turningOff ? "rebuilding" : container.rawValue, sharedPort: sharedPort, problem: dockerDown ? "Docker is not reachable." : problem?.detail) }

    // MARK: apply (every change rebuilds the server; the last site off removes it, decision 002)
    func apply() {
        guard !dockerDown else { current = false; return }
        if servable.isEmpty { container = .absent; current = true; log = [] } else {
            container = .running; current = true; serverProblem = nil
            if log.isEmpty { log = sampleLog }
        }
        rebuilding = false; turningOff = false; busy = []
    }
    func tryAgain() { serverProblem = nil; if dockerDown && dockerAnswers { dockerDown = false }; apply() }

    // MARK: sites
    func toggle(_ id: Int) {
        guard let i = sites.firstIndex(where: { $0.id == id }), !inFlight else { return }
        sites[i].enabled.toggle(); apply()
    }
    func remove(_ id: Int) {
        guard !inFlight else { return }
        sites.removeAll { $0.id == id }
        if selected == id { selected = nil; column = .content }
        alert = nil; apply()
    }
    func openAdd() { guard !inFlight, sites.count < Limits.sites else { return }; sheet = SiteForm() }
    func openEdit(_ s: Site) {
        let i = Input(name: s.name, folder: s.folder, port: s.port == 0 ? "" : String(s.port), hostnames: s.hostnames.joined(separator: ", "))
        sheet = SiteForm(id: s.id, input: i, original: i)
    }
    func issue(_ f: SiteForm) -> Issue? {
        if let r = f.refusal, f.input.folder == f.refusedFolder { return r }
        return check(f.input, editing: f.id, sites: sites, sharedPort: sharedPort).issue
    }
    func canSave(_ f: SiteForm) -> Bool { !inFlight && issue(f) == nil && check(f.input, editing: f.id, sites: sites, sharedPort: sharedPort).cleaned != nil && (f.id == nil || f.dirty) }
    /// Save: the typed checks passed; the disk is asked last and can refuse a folder (decision 007).
    func commit() {
        guard var f = sheet, canSave(f), let c = check(f.input, editing: f.id, sites: sites, sharedPort: sharedPort).cleaned else { return }
        if let p = folderProblem(c.folder) { f.refusal = Issue(field: .folder, message: p); f.refusedFolder = f.input.folder; sheet = f; return }
        if let id = f.id, !sites.contains(where: { $0.id == id }) { f.refusal = Issue(field: .name, message: "This site was removed elsewhere, so it can’t be saved."); f.refusedFolder = f.input.folder; sheet = f; return }
        if let id = f.id, let i = sites.firstIndex(where: { $0.id == id }) {
            sites[i].name = c.name; sites[i].folder = c.folder; sites[i].port = c.port; sites[i].hostnames = c.hostnames
        } else {
            sites.append(Site(id: nextId, name: c.name, folder: c.folder, port: c.port, hostnames: c.hostnames, enabled: true)); selected = nextId; nextId += 1
            query = ""; column = .detail
        }
        sheet = nil; discard = false; apply()
    }
    func cancelSheet() { if sheet?.dirty == true { discard = true } else { sheet = nil } }
    func closeSheet() { sheet = nil; discard = false }

    // MARK: settings
    var portError: String? {
        guard let p = parsePort(draftPort), p != 0 else { return draftPort.trimmingCharacters(in: .whitespaces).isEmpty ? nil : portMessage }
        if let o = sites.first(where: { $0.port == p }) { return "Port \(p) is the own port of \(o.name)." }
        return nil
    }
    var portDirty: Bool { draftPort.trimmingCharacters(in: .whitespaces) != String(sharedPort) }
    var canSavePort: Bool { !inFlight && portDirty && portError == nil && (parsePort(draftPort) ?? 0) != 0 }
    func savePort() { guard canSavePort, let p = parsePort(draftPort) else { return }; sharedPort = p; draftPort = String(p); apply() }
    func revertPort() { draftPort = String(sharedPort) }
    var dockerAddressError: String? {
        let t = dockerDraft.trimmingCharacters(in: .whitespaces)
        if t.isEmpty { return nil }
        return t.range(of: "^(tcp|ssh)://[A-Za-z0-9.-]+(:[0-9]{1,5})?$", options: .regularExpression) == nil ? "Use an address like tcp://192.168.1.20:2375." : nil
    }
    var canConnect: Bool { !inFlight && !dockerDraft.trimmingCharacters(in: .whitespaces).isEmpty && dockerAddressError == nil }
    func connect() { guard canConnect else { return }; docker = .remote(dockerDraft.trimmingCharacters(in: .whitespaces)); dockerDraft = ""; dockerDown = false; apply() }
    func useThisMachine() { docker = .thisMachine; dockerDraft = ""; if dockerAnswers { dockerDown = false }; apply() }

    // MARK: agents (decision 001): list, add, remove. Never refused because of Docker (decision 009).
    func agentList() -> (server: ServerInfo, sites: [AgentSite]) {
        (serverInfo, sorted.map { AgentSite(id: $0.id, served: state(of: $0) == .served, name: $0.name, folder: $0.folder, port: $0.port, hostnames: $0.hostnames, enabled: $0.enabled, problem: $0.enabled ? folderProblem($0.folder) : nil) })
    }
    func agentAdd(name: String, folder: String, port: Int?, hostnames: [String]) -> AgentResult<ServerInfo> {
        if name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty { return .fail("Give the site a name.") }
        if folder.trimmingCharacters(in: .whitespaces).isEmpty { return .fail("Give the full path of the folder.") }
        if let p = port, p != 0, !(1...65535).contains(p) { return .fail(portMessage) }
        let input = Input(name: name, folder: folder, port: (port ?? 0) == 0 ? "" : String(port!), hostnames: hostnames.joined(separator: ","))
        let r = check(input, editing: nil, sites: sites, sharedPort: sharedPort)
        if let i = r.issue { return .fail(i.message) }
        guard let c = r.cleaned else { return .fail("A site needs a port, a hostname, or both.") }
        if let p = folderProblem(c.folder) { return .fail(p) }
        sites.append(Site(id: nextId, name: c.name, folder: c.folder, port: c.port, hostnames: c.hostnames, enabled: true)); nextId += 1
        apply()
        return .ok(serverInfo)
    }
    func agentRemove(name: String) -> AgentResult<RemoveOutcome> {
        let n = sites.filter { $0.name == name }.count
        if n == 0 { return .fail("There is no such site.") }
        sites.removeAll { $0.name == name }
        if let s = selected, !sites.contains(where: { $0.id == s }) { selected = nil }
        apply(); return .ok(RemoveOutcome(removed: n, server: serverInfo))
    }

    // MARK: navigation
    func choose(_ id: Int) { selected = id; column = .detail; sidebarOverlay = false }
    func go(_ s: Section) { section = s; column = .content; sidebarOverlay = false }

    func apply(script: String) {
        for t in script.split(separator: ",").map(String.init) {
            let k = t.split(separator: ":", maxSplits: 1).first.map(String.init) ?? t
            let v = t.contains(":") ? String(t[t.index(after: t.firstIndex(of: ":")!)...]) : ""
            switch k {
            case "many": sites = sample(true); nextId = 20
            case "empty": sites = []; container = .absent; current = true; selected = nil
            case "alloff": for i in sites.indices { sites[i].enabled = false }; container = .absent; current = true
            case "allmissing": sites = [Site(id: 4, name: "Portfolio", folder: "/Users/me/Sites/portfolio", port: 8090, hostnames: [], enabled: true)]; container = .absent
            case "select": selected = sites.first { $0.name == v }?.id; column = .detail
            case "section": section = v == "settings" ? .settings : v == "log" ? .log : .sites; column = .content
            case "col": column = v == "sidebar" ? .sidebar : v == "content" ? .content : .detail
            case "search": query = v
            case "sidebar": sidebarOverlay = true
            case "stale": current = false
            case "stopped": container = .stopped
            case "restarting": container = .restarting; serverProblem = "Port 8081 is already in use on this machine."
            case "rebuilding": rebuilding = true
            case "turningoff": turningOff = true
            case "working": if let s = sites.first(where: { $0.name == v }) { busy.insert(s.id) }
            case "dockerdown": dockerDown = true; container = .absent; current = false
            case "remote": docker = .remote("tcp://192.168.1.20:2375")
            case "loadfail": loadFailed = true
            case "add": sheet = SiteForm()
            case "add-error":
                var f = SiteForm()
                switch v {
                case "port": f.input = Input(name: "Notes", folder: "/Users/me/Sites/blog", port: "80a", hostnames: "")
                case "folder-missing": f.input = Input(name: "Notes", folder: "/Users/me/Sites/notes", port: "8085", hostnames: ""); f.refusal = Issue(field: .folder, message: "The folder is not there."); f.refusedFolder = f.input.folder
                case "nothing": f.input = Input(name: "Notes", folder: "/Users/me/Sites/blog", port: "", hostnames: "")
                case "hostname": f.input = Input(name: "Notes", folder: "/Users/me/Sites/blog", port: "", hostnames: "notes_home")
                case "shared": f.input = Input(name: "Notes", folder: "/Users/me/Sites/blog", port: "80", hostnames: "")
                case "clash": f.input = Input(name: "Notes", folder: "/Users/me/Sites/blog", port: "8081", hostnames: "")
                default: f.input = Input(name: "Notes", folder: "/Users/me/Sites/blog", port: "8085", hostnames: "blog.home")
                }
                sheet = f
            case "edit": if let s = site { openEdit(s) }
            case "edit-error": if let s = site { openEdit(s); sheet?.input.port = "70000" }
            case "discard": if let s = site { openEdit(s); sheet?.input.name += " 2"; discard = true }
            case "remove": if let s = site { alert = .remove(s.id) }
            case "settings-error": section = .settings; column = .content; draftPort = "8081"
            case "settings-dirty": section = .settings; column = .content; draftPort = "8080"
            case "logfail": logFailed = true
            case "nolog": container = .absent; log = []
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
            bar(lead).frame(height: 50, alignment: .center)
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

// MARK: - Extra tokens for status (the --ios-* green and orange) and the controls the platform draws

extension Tok {
    static let green = dyn(rgb(0x248a3d), rgb(0x30d158))
    static let orange = dyn(rgb(0xa65b00), rgb(0xff9f0a))
    /// The switch's on colour: iPadOS system green, as Apple draws it (decision D1: no darker fill for contrast).
    static let switchOn = dyn(rgb(0x34c759), rgb(0x30d158))
}
extension Color {
    static let ok = Color(nsColor: Tok.green), warn = Color(nsColor: Tok.orange), switchOn = Color(nsColor: Tok.switchOn)
    static func light(_ l: Light) -> Color { switch l { case .idle: Color.label2; case .green: Color.ok; case .orange: Color.warn; case .red: Color.red } }
}

/// A spinner. `--render` draws a static arc because ImageRenderer cannot draw AppKit's indicator.
struct Spinner: View {
    var body: some View {
        if renderMode { Circle().trim(from: 0, to: 0.75).stroke(Color.label2, lineWidth: 2).frame(width: 16, height: 16).accessibilityLabel("Working") }
        else { ProgressView().controlSize(.small).accessibilityLabel("Working") }
    }
}

/// The on/off switch (51 by 31, a 44 pt target), drawn here so it renders; a spinner replaces it while the change is made.
struct Switch: View {
    var on: Bool; var working: Bool; var label: String; var enabled = true; var action: () -> Void
    var body: some View {
        Button(action: action) {
            ZStack {
                if working { Spinner() }
                else {
                    Capsule().fill(on ? Color.switchOn : Color.fill).frame(width: 51, height: 31)
                    Circle().fill(Color.white).frame(width: 27, height: 27).shadow(color: .black.opacity(0.25), radius: 2, y: 1)
                        .frame(width: 47, alignment: on ? .trailing : .leading)
                }
            }.frame(width: 51, height: 44).contentShape(Rectangle()).opacity(enabled || working ? 1 : 0.4)
        }.buttonStyle(.plain).disabled(!enabled || working)
        .accessibilityElement(children: .ignore).accessibilityLabel(label).accessibilityValue(working ? "Working" : on ? "On" : "Off").accessibilityAddTraits(.isButton)
    }
}

struct StatusDot: View {
    var status: Status
    var body: some View {
        Group { if status.spinner { Spinner() } else { Circle().fill(Color.light(status.light)).frame(width: 10, height: 10) } }.frame(width: 16, height: 16).accessibilityHidden(true)
    }
}

/// The server's status: a dot (or a spinner while the container is rebuilt) and a label. The label always says it, colour only repeats it (COLOR-18).
struct StatusCard: View {
    @ObservedObject var m: Model
    var body: some View {
        let s = m.status
        HStack(spacing: 10) {
            StatusDot(status: s)
            VStack(alignment: .leading, spacing: 1) {
                Text(s.label).font(T.headline).foregroundStyle(Color.label).lineLimit(2)
                Text(m.dockerLabel)
                    .font(T.foot).foregroundStyle(Color.label2).lineLimit(1).truncationMode(.middle)
            }
            Spacer(minLength: 0)
        }
        .padding(.horizontal, 16).padding(.vertical, 12).frame(maxWidth: .infinity, alignment: .leading)
        .background(Color.groupedRow, in: RoundedRectangle(cornerRadius: 10))
        .accessibilityElement(children: .combine).accessibilityLabel("Server status: \(s.label)")
    }
}

/// The status as one line, for widths where the sidebar is hidden.
struct StatusLine: View {
    @ObservedObject var m: Model
    var body: some View {
        let s = m.status
        HStack(spacing: 8) {
            StatusDot(status: s)
            Text(s.label).font(T.sub).foregroundStyle(Color.label)
            Spacer(minLength: 0)
        }.padding(.horizontal, 16).padding(.top, 10).accessibilityElement(children: .combine).accessibilityLabel("Server status: \(s.label)")
    }
}

/// A warning above the content: what is wrong, the reason, and one button (FEEDBACK banner; the button names what it does).
struct ProblemBanner: View {
    var problem: Problem; var button: String; var action: () -> Void
    var body: some View {
        HStack(alignment: .top, spacing: 10) {
            Image(systemName: "exclamationmark.triangle.fill").foregroundStyle(Color.warn).padding(.top, 12).accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 2) {
                Text(problem.title).font(T.bodyBold).foregroundStyle(Color.label).fixedSize(horizontal: false, vertical: true)
                Text(problem.detail).font(T.sub).foregroundStyle(Color.label2).fixedSize(horizontal: false, vertical: true)
            }.padding(.vertical, 10)
            Spacer(minLength: 8)
            Button(action: action) {
                Text(button).font(T.body).foregroundStyle(Color.tint).frame(minWidth: 44, minHeight: 44).contentShape(Rectangle())
            }.buttonStyle(.plain)
        }
        .padding(.leading, 14).padding(.trailing, 6).padding(.vertical, 2).frame(maxWidth: .infinity, alignment: .leading)
        .background(Color.groupedRow, in: RoundedRectangle(cornerRadius: 14))
        .overlay(RoundedRectangle(cornerRadius: 14).stroke(Color.sep, lineWidth: 0.5))
        .accessibilityElement(children: .combine).accessibilityLabel("Warning: \(problem.title). \(problem.detail)")
    }
}

/// A full-width text row of an inset-grouped section: a button that says what it does, dim when it cannot.
struct ButtonRow: View {
    var title: String; var enabled = true; var danger = false; var last = false; var action: () -> Void
    var body: some View {
        VStack(spacing: 0) {
            Button(action: action) {
                Text(title).font(T.body).foregroundStyle(!enabled ? Color.label3 : danger ? Color.red : Color.tint)
                    .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading).padding(.horizontal, 16).contentShape(Rectangle())
            }.buttonStyle(.plain).disabled(!enabled)
            if !last { Hairline() }
        }.accessibilityElement(children: .combine).accessibilityAddTraits(.isButton)
    }
}
struct FieldRow: View {
    var label: String; @Binding var text: String; var placeholder: String; var a11y: String; var invalid = false; var labelWidth: CGFloat = 96
    var body: some View {
        HStack(spacing: 12) {
            Text(label).font(T.body).foregroundStyle(invalid ? Color.red : Color.label).frame(width: labelWidth, alignment: .leading)
            if renderMode { Text(text.isEmpty ? placeholder : text).font(T.body).foregroundStyle(text.isEmpty ? Color.label2 : invalid ? Color.red : Color.label).lineLimit(1).truncationMode(.middle).frame(maxWidth: .infinity, alignment: .leading) }
            else { TextField(placeholder, text: $text).textFieldStyle(.plain).font(T.body).accessibilityLabel(a11y) }
            if invalid { Image(systemName: "exclamationmark.circle.fill").foregroundStyle(Color.red).accessibilityHidden(true) }
        }.padding(.horizontal, 16).frame(minHeight: 44)
    }
}
struct SearchField: View {
    @Binding var text: String
    var body: some View {
        HStack(spacing: 6) {
            Image(systemName: "magnifyingglass").foregroundStyle(Color.label2)
            if renderMode { Text(text.isEmpty ? "Search" : text).font(T.body).foregroundStyle(text.isEmpty ? Color.label2 : Color.label); Spacer() }
            else { TextField("Search", text: $text).textFieldStyle(.plain).font(T.body).accessibilityLabel("Search sites") }
            if !text.isEmpty {
                Button { text = "" } label: { Image(systemName: "xmark.circle.fill").frame(width: 44, height: 44).contentShape(Rectangle()) }
                    .buttonStyle(.plain).foregroundStyle(Color.label2).accessibilityLabel("Clear search")
            }
        }.padding(.leading, 8).frame(height: 36).background(Color.fill4, in: RoundedRectangle(cornerRadius: 10)).contentShape(Rectangle().inset(by: -4))
    }
}

// MARK: - Columns

/// The sidebar: the server's status, then Sites, Settings and Log (NAV-05, TYPE-13).
struct SidebarColumn: View {
    @ObservedObject var m: Model
    var collapsed: Bool
    func row(_ symbol: String, _ title: String, _ s: Section, count: Int? = nil) -> some View {
        let on = !collapsed && m.section == s
        return Button { m.go(s) } label: {
            HStack(spacing: 10) {
                Image(systemName: symbol).font(.system(size: 17)).frame(width: 24).foregroundStyle(on ? Color.white : Color.tint)
                Text(title).font(T.body).foregroundStyle(on ? Color.white : Color.label).lineLimit(1)
                Spacer(minLength: 4)
                if let c = count { Text("\(c)").font(T.body).monospacedDigit().foregroundStyle(on ? Color.white : Color.label2) }
                if collapsed { Image(systemName: "chevron.right").font(.system(size: 13, weight: .semibold)).foregroundStyle(Color.label3) }
            }
            .padding(.horizontal, 12).frame(minHeight: 44).contentShape(Rectangle())
            .background(on ? Color.tintFill : Color.clear, in: RoundedRectangle(cornerRadius: 10))
        }.buttonStyle(.plain).accessibilityElement(children: .ignore)
        .accessibilityLabel(count.map { "\(title), \($0) site\($0 == 1 ? "" : "s")" } ?? title)
        .accessibilityAddTraits(on ? [.isButton, .isSelected] : .isButton)
    }
    var body: some View {
        VStack(spacing: 0) {
            NavBar(title: "")
            Text("Pages").font(T.largeTitle).foregroundStyle(Color.label).frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, 24).padding(.bottom, 12).accessibilityAddTraits(.isHeader)
            StatusCard(m: m).padding(.horizontal, 16)
            VStack(spacing: 2) {
                row("globe", "Sites", .sites, count: m.sites.count)
                row("gearshape.fill", "Settings", .settings)
                row("text.alignleft", "Log", .log)
            }.padding(.horizontal, 12).padding(.top, 16)
            Spacer(minLength: 0)
        }.background(Color.grouped)
    }
}

/// The list of sites: name, folder, how it is reached, and its switch. A warning marks an enabled site whose folder is missing.
struct SitesColumn: View {
    @ObservedObject var m: Model
    var collapsed: Bool
    var sidebarButton = false
    func rowText(_ s: Site) -> String {
        switch m.state(of: s) { case .off: "Off"; case .missing(let p): p; case .applying: "Not served yet"; case .served: addresses(of: s, sharedPort: m.sharedPort).joined(separator: " · ") }
    }
    func siteRow(_ s: Site, last: Bool) -> some View {
        let on = !collapsed && m.selected == s.id
        let st = m.state(of: s)
        let warn: Bool = { if case .missing = st { return true }; return false }()
        return VStack(spacing: 0) {
            HStack(spacing: 0) {
                Button { m.choose(s.id) } label: {
                    HStack(alignment: .top, spacing: 10) {
                        VStack(alignment: .leading, spacing: 2) {
                            HStack(spacing: 6) {
                                Text(s.name).font(T.body).foregroundStyle(on ? Color.white : Color.label).lineLimit(1).truncationMode(.tail)
                                if warn { Image(systemName: "exclamationmark.triangle.fill").font(.system(size: 14)).foregroundStyle(on ? Color.white : Color.warn).accessibilityHidden(true) }
                            }
                            Text(s.folder).font(T.foot).foregroundStyle(on ? Color.white : Color.label2).lineLimit(1).truncationMode(.head)
                            Text(rowText(s)).font(T.foot).foregroundStyle(on ? Color.white : Color.label2).lineLimit(1).truncationMode(.tail)
                        }
                        Spacer(minLength: 0)
                    }
                    .padding(.leading, 16).padding(.vertical, 10).frame(minHeight: 44, alignment: .leading).contentShape(Rectangle())
                }.buttonStyle(.plain)
                Switch(on: s.enabled, working: m.busy.contains(s.id), label: s.name, enabled: !m.inFlight) { m.toggle(s.id) }.padding(.trailing, 16)
                if collapsed { Image(systemName: "chevron.right").font(.system(size: 13, weight: .semibold)).foregroundStyle(Color.label3).padding(.trailing, 16) }
            }
            .background(on ? Color.tintFill : Color.clear)
            if !last { Hairline() }
        }
    }
    var body: some View {
        VStack(spacing: 0) {
            NavBar(title: "Sites",
                   leading: collapsed ? [BarItem(title: "‹ Pages", label: "Pages", action: { m.column = .sidebar })] : sidebarButton ? [BarItem(symbol: "sidebar.leading", label: "Show sidebar", action: { m.sidebarOverlay = true })] : [],
                   trailing: m.loadFailed ? [] : [BarItem(symbol: "plus", label: "Add Site", enabled: !m.inFlight, shortcut: ("n", .command), action: { m.sidebarOverlay = false; m.openAdd() })])
            if m.loadFailed {
                EmptyState(symbol: "exclamationmark.triangle", title: "Pages Didn’t Load", message: "The host didn’t answer. Check that it is running, then try again.", action: ("Try Again", { m.loadFailed = false }))
            } else if m.sites.isEmpty {
                EmptyState(symbol: "globe", title: "No Sites", message: "Add a folder as a site to serve it on your network.", action: ("Add Site…", { m.openAdd() }))
            } else {
                SearchField(text: $m.query).padding(.horizontal, 16).padding(.bottom, 8)
                if m.visible.isEmpty {
                    EmptyState(symbol: "magnifyingglass", title: "No Results", message: "No site matches “\(m.query)”.")
                } else {
                    Scroller {
                        VStack(alignment: .leading, spacing: 8) {
                            Text("\(m.visible.count) site\(m.visible.count == 1 ? "" : "s")").font(T.foot).foregroundStyle(Color.label2).padding(.horizontal, 16)
                            VStack(spacing: 0) { ForEach(Array(m.visible.enumerated()), id: \.element.id) { i, s in siteRow(s, last: i == m.visible.count - 1) } }
                                .background(Color.groupedRow).clipShape(RoundedRectangle(cornerRadius: 10))
                        }.padding(.horizontal, 16).padding(.bottom, 24)
                    }
                }
            }
        }.background(Color.grouped)
    }
}

/// One site: whether it is on, every address as a button, its details, and Remove Site.
struct SiteDetail: View {
    @ObservedObject var m: Model
    var collapsed: Bool
    func stateText(_ s: Site) -> String {
        switch m.state(of: s) {
        case .off: "Off. Not served."
        case .missing(let p): "\(p) Not served."
        case .applying: "On. Not served yet."
        case .served: "On. Served."
        }
    }
    var body: some View {
        VStack(spacing: 0) {
            if let s = m.site { content(s) }
            else {
                NavBar(title: "", leading: collapsed ? [BarItem(title: "‹ Sites", label: "Sites", action: { m.column = .content })] : [])
                if m.sites.isEmpty { Color.clear.frame(maxHeight: .infinity) } else { EmptyState(symbol: "globe", title: "No Site Selected", message: "Choose a site to see its addresses.") }
            }
        }.background(Color.grouped)
    }
    func content(_ s: Site) -> some View {
        let addrs = addresses(of: s, sharedPort: m.sharedPort)
        let st = m.state(of: s)
        let missing: String? = { if case .missing(let p) = st { return p }; return nil }()
        return VStack(spacing: 0) {
            NavBar(title: s.name, leading: collapsed ? [BarItem(title: "‹ Sites", label: "Sites", action: { m.column = .content })] : [],
                   trailing: [BarItem(title: "Edit", label: "Edit", enabled: !m.inFlight, shortcut: ("e", .command), action: { m.openEdit(s) })])
            Scroller {
                VStack(alignment: .leading, spacing: 24) {
                    Section_(footer: missing.map { "\($0) The site is not served until the folder is back." } ?? stateText(s), footerError: missing != nil) {
                        HStack(spacing: 12) {
                            if missing != nil { Image(systemName: "exclamationmark.triangle.fill").foregroundStyle(Color.warn).accessibilityHidden(true) }
                            Text("Serve this site").font(T.body).foregroundStyle(Color.label)
                            Spacer()
                            Switch(on: s.enabled, working: m.busy.contains(s.id), label: "Serve \(s.name)", enabled: !m.inFlight) { m.toggle(s.id) }
                        }.padding(.leading, 16).padding(.trailing, 16).frame(minHeight: 44)
                    }
                    Section_(header: "Addresses", footer: missing != nil ? "Addresses work once the folder is back." : s.enabled ? "Each opens in your browser." : "Addresses work once the site is on.") {
                        ForEach(Array(addrs.enumerated()), id: \.offset) { i, a in
                            Row(symbol: "safari", title: a, chevron: false, last: i == addrs.count - 1, action: { open(a) })
                        }
                    }
                    Section_(header: "Details") {
                        PropertyRow(key: "Folder", value: s.folder)
                        PropertyRow(key: "Port", value: s.port == 0 ? "None" : String(s.port))
                        PropertyRow(key: "Hostnames", value: s.hostnames.isEmpty ? "None" : "", chips: s.hostnames, last: true)
                    }
                    Section_(footer: "The site is no longer served. Its folder is not touched.") {
                        ButtonRow(title: "Remove Site", enabled: !m.inFlight, danger: true, last: true) { m.alert = .remove(s.id) }
                    }
                }.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 24).frame(maxWidth: .infinity, alignment: .leading)
            }
        }
    }
    func open(_ address: String) {
        m.opened = address
        if !renderMode, let u = URL(string: "http://\(address)") { NSWorkspace.shared.open(u) }
    }
}

struct SettingsPane: View {
    @ObservedObject var m: Model
    var collapsed: Bool
    var sidebarButton = false
    var dockerValue: String { if case .remote(let a) = m.docker { return a }; return "This Machine" }
    var body: some View {
        VStack(spacing: 0) {
            NavBar(title: "Settings",
                   leading: collapsed ? [BarItem(title: "‹ Pages", label: "Pages", action: { m.column = .sidebar })] : sidebarButton ? [BarItem(symbol: "sidebar.leading", label: "Show sidebar", action: { m.sidebarOverlay = true })] : [])
            Scroller {
                VStack(alignment: .leading, spacing: 24) {
                    Section_(header: "Hostnames", footer: m.portError ?? "Sites with a hostname are served on this port. Port 80 is left out of their addresses.", footerError: m.portError != nil) {
                        FieldRow(label: "Port", text: $m.draftPort, placeholder: "80", a11y: "Port for hostnames", invalid: m.portError != nil)
                        Hairline()
                        ButtonRow(title: "Save", enabled: m.canSavePort) { m.savePort() }
                        ButtonRow(title: "Revert", enabled: m.portDirty, last: true) { m.revertPort() }
                    }
                    Section_(header: "Docker", footer: m.dockerAddressError ?? "The server runs in one container. It is removed when no site is on and rebuilt whenever anything changes.", footerError: m.dockerAddressError != nil) {
                        Row(symbol: nil, title: "Connected to", value: m.dockerDown ? "Not reachable" : dockerValue, last: false)
                        FieldRow(label: "Address", text: $m.dockerDraft, placeholder: "tcp://192.168.1.20:2375", a11y: "Docker address", invalid: m.dockerAddressError != nil)
                        Hairline()
                        ButtonRow(title: "Connect", enabled: m.canConnect, last: m.local) { m.connect() }
                        if !m.local { ButtonRow(title: "Use This Machine", enabled: !m.inFlight, last: true) { m.useThisMachine() } }
                    }
                }.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 24).frame(maxWidth: 640, alignment: .leading).frame(maxWidth: .infinity, alignment: .leading)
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
            NavBar(title: "Log",
                   leading: collapsed ? [BarItem(title: "‹ Pages", label: "Pages", action: { m.column = .sidebar })] : sidebarButton ? [BarItem(symbol: "sidebar.leading", label: "Show sidebar", action: { m.sidebarOverlay = true })] : [])
            if m.dockerDown {
                EmptyState(symbol: "shippingbox", title: "Docker Isn’t Reachable", message: "The log is read from the server’s container. Connect to Docker in Settings.", action: ("Open Settings", { m.go(.settings) }))
            } else if m.container == .absent || m.log.isEmpty {
                EmptyState(symbol: "text.alignleft", title: "No Log", message: "The server has no container. It writes here once a site is on.")
            } else {
                Scroller {
                    VStack(alignment: .leading, spacing: 8) {
                        if m.logFailed && m.banner == nil { ProblemBanner(problem: Problem(title: "The log could not be read", detail: "Docker did not answer."), button: "Retry") { m.logFailed = false } }
                        Text("Server log").font(T.foot).foregroundStyle(Color.label2).textCase(.uppercase).padding(.horizontal, 16)
                        VStack(alignment: .leading, spacing: 2) {
                            ForEach(Array(m.log.enumerated()), id: \.offset) { _, l in Text(l).font(T.monoSmall).foregroundStyle(Color.label).fixedSize(horizontal: false, vertical: true).frame(maxWidth: .infinity, alignment: .leading) }
                        }.textSelection(.enabled).padding(12).frame(maxWidth: .infinity, alignment: .leading).background(Color.groupedRow, in: RoundedRectangle(cornerRadius: 10))
                        Text("The end of the server’s log. It refreshes while the server runs.").font(T.foot).foregroundStyle(Color.label2).padding(.horizontal, 16)
                    }.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 24)
                }
            }
        }.background(Color.grouped)
    }
}

// MARK: - Sheet, alert, action sheet

struct SiteSheet: View {
    @ObservedObject var m: Model
    @State var form: SiteForm
    var compact: Bool
    init(m: Model, form: SiteForm, compact: Bool) { self.m = m; _form = State(initialValue: form); self.compact = compact }
    var body: some View {
        let issue = m.issue(form)
        let hint = "The folder holds the site’s index.html. A site needs a port, a hostname, or both. Separate hostnames with commas or spaces."
        VStack(spacing: 0) {
            NavBar(title: form.title, leading: [BarItem(title: "Cancel", label: "Cancel", shortcut: (.escape, []), action: { m.sheet = form; m.cancelSheet() })],
                   trailing: [BarItem(title: form.confirm, label: form.confirm, confirm: true, enabled: m.canSave(form), shortcut: (.return, []), action: { m.sheet = form; m.commit() })])
            Section_(footer: issue?.message ?? hint, footerError: issue != nil) {
                FieldRow(label: "Name", text: $form.input.name, placeholder: "Blog", a11y: "Site name", invalid: issue?.field == .name)
                Hairline()
                FieldRow(label: "Folder", text: $form.input.folder, placeholder: "/Users/me/Sites/blog", a11y: "Folder", invalid: issue?.field == .folder)
                Hairline()
                FieldRow(label: "Port", text: $form.input.port, placeholder: "None", a11y: "Port", invalid: issue?.field == .port)
                Hairline()
                FieldRow(label: "Hostnames", text: $form.input.hostnames, placeholder: "blog.home", a11y: "Hostnames", invalid: issue?.field == .hostnames)
            }.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 20).frame(maxWidth: .infinity, alignment: .leading)
        }
        .background(Color.grouped, in: RoundedRectangle(cornerRadius: 14)).shadow(color: .black.opacity(0.2), radius: 20, y: 10)
        .onChange(of: form) { _, f in m.sheet = f }
        .overlay(alignment: .topLeading) {   // a popover under Cancel at regular width (MODAL-15, MODAL-19)
            if m.discard && !compact {
                ActionSheet(title: "You have unsaved changes.", destructive: "Discard Changes", cancel: "Keep Editing", popover: true,
                            onDestructive: { m.closeSheet() }, onCancel: { m.discard = false })
                    .compositingGroup().shadow(color: .black.opacity(0.25), radius: 20, y: 8).padding(.top, 46).padding(.leading, 12)
            }
        }
    }
}

// MARK: - Root

/// Sidebar `min(280, max(200, w * 0.286))` (D6). The content column keeps `min(330, max(240, w * 0.32))`, not the spec's 300: at 300 a row's address line
/// truncates ("blog.ho…"), and story 002 says each row shows its addresses (LAYOUT-10, LAYOUT-13).
func columnWidths(_ w: CGFloat) -> (sidebar: CGFloat, content: CGFloat) { (min(280, max(200, w * 0.286)), min(330, max(240, w * 0.32))) }

struct PagesView: View {
    @StateObject var m: Model
    init(script: String) { let model = Model(); model.apply(script: script); _m = StateObject(wrappedValue: model) }

    func bannerView() -> some View {
        Group {
            if let b = m.banner {
                ProblemBanner(problem: b, button: "Try Again") { m.tryAgain() }
                    .padding(.horizontal, 16).padding(.vertical, 8)
            }
        }
    }
    @ViewBuilder func pane(collapsed: Bool, sidebarButton: Bool = false) -> some View {
        switch m.section {
        case .sites: SitesColumn(m: m, collapsed: collapsed, sidebarButton: sidebarButton)
        case .settings: SettingsPane(m: m, collapsed: collapsed, sidebarButton: sidebarButton)
        case .log: LogPane(m: m, collapsed: collapsed, sidebarButton: sidebarButton)
        }
    }
    @ViewBuilder func region(cw: CGFloat, sidebarButton: Bool) -> some View {
        VStack(spacing: 0) {
            if sidebarButton { StatusLine(m: m) }   // the sidebar is hidden here, so the status stays in view
            bannerView()
            if m.section == .sites {
                HStack(spacing: 0) {
                    SitesColumn(m: m, collapsed: false, sidebarButton: sidebarButton).frame(width: cw)
                    Rectangle().fill(Color.sep).frame(width: 0.5)
                    SiteDetail(m: m, collapsed: false).frame(maxWidth: .infinity)
                }
            } else { pane(collapsed: false, sidebarButton: sidebarButton) }
        }.background(Color.grouped)
    }

    var body: some View {
        GeometryReader { geo in
            let w = geo.size.width
            let collapsed = w < railWidth
            let (sw, cw) = columnWidths(w)
            ZStack {
                Color.grouped
                Group { if collapsed {
                    VStack(spacing: 0) {
                        if m.column != .sidebar { bannerView() }
                        switch m.column {
                        case .sidebar: SidebarColumn(m: m, collapsed: true)
                        case .content: pane(collapsed: true)
                        case .detail: if m.section == .sites { SiteDetail(m: m, collapsed: true) } else { pane(collapsed: true) }
                        }
                    }
                } else if w < 900 {
                    ZStack {
                        region(cw: 300, sidebarButton: true)
                        if m.sidebarOverlay {
                            Color.black.opacity(0.4).ignoresSafeArea().onTapGesture { m.sidebarOverlay = false }
                            SidebarColumn(m: m, collapsed: false).frame(width: 280).compositingGroup().shadow(color: .black.opacity(0.3), radius: 20)
                                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
                        }
                    }
                } else {
                    HStack(spacing: 0) {
                        SidebarColumn(m: m, collapsed: false).frame(width: sw)
                        Rectangle().fill(Color.sep).frame(width: 0.5)
                        region(cw: cw, sidebarButton: false)
                    }
                } }
                .disabled(m.sheet != nil || m.alert != nil).accessibilityHidden(m.sheet != nil || m.alert != nil)
                overlays(compact: collapsed, geo: geo.size)
            }
            .onChange(of: collapsed || w >= 900) { _, hidden in if hidden { m.sidebarOverlay = false } }
        }
    }

    @ViewBuilder func overlays(compact: Bool, geo: CGSize) -> some View {
        if let f = m.sheet {
            Color.black.opacity(0.4).ignoresSafeArea()
            SiteSheet(m: m, form: f, compact: compact).id(f.id ?? -1).frame(maxWidth: min(540, geo.width - 32))
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: compact ? .top : .center).padding(.top, compact ? 24 : 0)
        }
        if let a = m.alert, case .remove(let id) = a, let s = m.sites.first(where: { $0.id == id }) {
            Color.black.opacity(0.4).ignoresSafeArea()
            AlertView(title: "Remove “\(s.name)”?", message: "The site is no longer served. Its folder is not touched.", confirm: "Remove", cancel: { m.alert = nil }, perform: { m.remove(id) })
        }
        if m.discard {
            if compact {
                Color.black.opacity(0.4).ignoresSafeArea()
                ActionSheet(title: "You have unsaved changes.", destructive: "Discard Changes", cancel: "Keep Editing", popover: false,
                            onDestructive: { m.closeSheet() }, onCancel: { m.discard = false })
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottom)
            } else { Color.clear.contentShape(Rectangle()).onTapGesture { m.discard = false }.accessibilityHidden(true) }
        }
    }
}

// MARK: - Self-test

@MainActor func selfTest() -> Bool {
    var ok = true
    func test(_ name: String, _ c: Bool) { print((c ? "PASS " : "FAIL ") + name); if !c { ok = false } }
    func model(_ keys: String = "") -> Model { let m = Model(); m.apply(script: keys); return m }
    func add(_ m: Model, _ name: String, _ folder: String, _ port: String = "", _ hosts: String = "") -> Model {
        m.sheet = SiteForm(input: Input(name: name, folder: folder, port: port, hostnames: hosts)); m.commit(); return m
    }
    let blogForm = Input(name: "Notes", folder: "/Users/me/Sites/blog", port: "8085", hostnames: "")

    // 001 server status
    test("001 no sites: No sites yet", model("empty").status == Status(label: "No sites yet", light: .idle))
    test("001 every site off", model("alloff").status.label == "Every site is off")
    test("001 enabled but every folder missing: Nothing to serve", model("allmissing").status.label == "Nothing to serve")
    test("001 serving two sites (the third is off)", model().status == Status(label: "Serving 2 sites", light: .green))
    test("001 serving one site is singular", { let m = model(); m.toggle(2); return m.status.label == "Serving 1 site" }())
    test("001 older settings", model("stale").status == Status(label: "Running with older settings", light: .orange))
    test("001 a crash loop is called that", model("restarting").status.label == "Keeps restarting" && model("rebuilding").status.label == "Restarting")
    test("001 not running", model("stopped").status == Status(label: "Not running", light: .red))
    test("001 rebuilding shows a spinner", model("rebuilding").status == Status(label: "Restarting", light: .orange, spinner: true))
    test("001 turning off shows a spinner", model("turningoff").status.spinner && model("turningoff").status.label == "Turning off")
    test("001 rebuilding with nothing to serve says Turning off", { let m = model("alloff,rebuilding"); return m.status.label == "Turning off" }())
    test("001 healthy server has no warning", model().problem == nil)
    test("001 a site that is off never warns", model("alloff,stopped").problem == nil)
    test("001 older settings warns", model("stale").problem?.title == "The server is running with older settings")
    test("001 restarting warns with Docker's reason", model("restarting").problem == Problem(title: "The server keeps restarting", detail: "Port 8081 is already in use on this machine."))
    test("001 stopped warns with a fallback", model("stopped").problem == Problem(title: "The server is not running", detail: "Its container stopped: exited (137)."))
    test("001 gone container warns with a fallback", { let m = model(); m.container = .absent; return m.problem?.detail == "Its container is gone." }())
    test("001 warning is hidden while rebuilding", model("stopped,rebuilding").problem == nil)

    test("001 a site is not served while the server is rebuilt", { let m = model("rebuilding"); return m.state(of: m.sites[0]) == .applying && m.agentList().server.state == "rebuilding" && m.agentList().sites[0].served == false }())
    test("001 served sites say so to agents, with their ids", { let r = model().agentList(); return r.sites.map(\.served) == [true, true, false] && r.sites.map(\.id) == [1, 2, 3] }())
    // 002 browse
    test("002 sites listed by name, ignoring case", { let m = model("many"); m.sites.append(Site(id: 30, name: "alpha", folder: "/a", port: 9000, hostnames: [], enabled: false)); return m.sorted.first?.name == "alpha" && m.sorted.map(\.name).dropFirst().first == "Blog" }())
    test("002 addresses: own port then hostnames, port 80 left out", addresses(of: model().sites[0], sharedPort: 80) == ["studio.local:8081", "blog.home"])
    test("002 addresses: shared port other than 80 is shown", addresses(of: model().sites[1], sharedPort: 8080) == ["docs.home:8080", "handbook.home:8080"])
    test("002 a site with only a hostname has no machine address", addresses(of: model().sites[1], sharedPort: 80) == ["docs.home", "handbook.home"])
    test("014 search by name, folder or hostname", { let m = model("many"); m.query = "WIKI"; let a = m.visible.map(\.name); m.query = "sites/shop"; let b = m.visible.map(\.name); m.query = "handbook"; return a == ["Wiki"] && b == ["Shop"] && m.visible.map(\.name) == ["Docs"] }())
    test("014 a search that hides the open site closes it", { let m = model("many"); m.choose(2); m.query = "wiki"; return m.selected == nil }())
    test("014 blank search shows all", { let m = model("many"); m.query = "  "; return m.visible.count == 9 }())
    test("002 choosing a site opens its detail", { let m = model(); m.choose(2); return m.selected == 2 && m.column == .detail && m.site?.name == "Docs" }())

    // 003 add a site
    test("004 name is blank: Add unavailable, no error", { let f = SiteForm(input: Input(name: "", folder: "/Users/me/Sites/blog", port: "8085")); return !model().canSave(f) && model().issue(f) == nil }())
    test("004 needs a port or a hostname: Add unavailable, no error", { let f = SiteForm(input: Input(name: "N", folder: "/Users/me/Sites/blog")); return !model().canSave(f) && model().issue(f) == nil }())
    test("004 complete form can be added", model().canSave(SiteForm(input: blogForm)))
    test("004 port is checked as typed", model().issue(SiteForm(input: Input(name: "N", folder: "/x", port: "80a")))?.message == portMessage)
    test("004 ports 0, 65536 and negative are refused", ["0", "65536", "-1", "8o81", "8081.5"].allSatisfy { parsePort($0) == nil } && parsePort("1") == 1 && parsePort("65535") == 65535)
    test("004 blank port means none", parsePort("") == 0 && parsePort("  ") == 0)
    test("004 own port equal to the shared port refused", model().issue(SiteForm(input: Input(name: "N", folder: "/x", port: "80")))?.message == "Port 80 is the port for hostnames. Choose another.")
    test("004 own port used by another site names it", model().issue(SiteForm(input: Input(name: "N", folder: "/x", port: "8081")))?.message == "Port 8081 is the own port of Blog.")
    test("004 hostname used by another site names it", model().issue(SiteForm(input: Input(name: "N", folder: "/x", hostnames: "Blog.home.")))?.message == "blog.home belongs to Blog already.")
    test("004 error says which field", model().issue(SiteForm(input: Input(name: "N", folder: "/x", port: "80")))?.field == .port && model().issue(SiteForm(input: Input(name: "N", folder: "x")))?.field == .folder)
    test("004 adding: on from the start, selected, detail shown", { let m = add(model(), "Notes", "/Users/me/Sites/blog", "8085"); return m.sites.last?.enabled == true && m.site?.name == "Notes" && m.column == .detail && m.sheet == nil }())
    test("004 adding clears the search so the site shows", { let m = model(); m.query = "zzz"; _ = add(m, "Notes", "/Users/me/Sites/blog", "8085"); return m.visible.map(\.name).contains("Notes") }())
    test("004 adding rebuilds the server", { let m = model("stale"); _ = add(m, "Notes", "/Users/me/Sites/blog", "8085"); return m.current && m.container == .running }())
    test("004 the first site starts the server", { let m = model("empty"); _ = add(m, "Blog", "/Users/me/Sites/blog", "", "blog.home"); return m.container == .running && m.status.label == "Serving 1 site" }())
    test("004 a missing folder is refused on Save, in the folder field", { let m = model(); m.sheet = SiteForm(input: Input(name: "N", folder: "/Users/me/Sites/none", port: "8085")); m.commit(); return m.sheet?.refusal == Issue(field: .folder, message: "The folder is not there.") && m.sites.count == 3 && m.issue(m.sheet!)?.field == .folder }())
    test("004 a file is refused as a folder", { let m = model(); m.sheet = SiteForm(input: Input(name: "N", folder: "/Users/me/notes.txt", port: "8085")); m.commit(); return m.sheet?.refusal?.message == "That is a file, not a folder." }())
    test("004 the refusal clears when the folder changes", { let m = model(); m.sheet = SiteForm(input: Input(name: "N", folder: "/Users/me/Sites/none", port: "8085")); m.commit(); m.sheet!.input.folder = "/Users/me/Sites/blog"; return m.issue(m.sheet!) == nil && m.canSave(m.sheet!) }())
    test("004 another Docker does not check folders", { let m = model("remote"); _ = add(m, "N", "/srv/www/notes", "8085"); return m.sites.last?.folder == "/srv/www/notes" }())
    test("004 Add is unavailable while a change is in flight", { let m = model("rebuilding"); m.openAdd(); return m.sheet == nil }())
    test("004 a site is kept after normalising: trimmed folder, sorted hostnames", { let m = add(model(), "  Notes ", "/Users/me/Sites/blog///", "", "b.home, A.home a.home."); return m.sites.last?.name == "Notes" && m.sites.last?.folder == "/Users/me/Sites/blog" && m.sites.last?.hostnames == ["a.home", "b.home"] }())
    test("004 names need not be unique", { let m = add(model(), "Blog", "/Users/me/Sites/blog", "8085"); return m.sites.filter { $0.name == "Blog" }.count == 2 }())
    test("004 ids are never reused", { let m = model(); let id = m.nextId; _ = add(m, "N", "/Users/me/Sites/blog", "8085"); m.remove(id); _ = add(m, "M", "/Users/me/Sites/blog", "8086"); return m.sites.last?.id == id + 1 }())

    // 003 limits and normalisation
    test("004 name over 80 refused, 80 fine", check(Input(name: String(repeating: "n", count: 81), folder: "/x", port: "9000"), editing: nil, sites: [], sharedPort: 80).issue?.field == .name && check(Input(name: String(repeating: "n", count: 80), folder: "/x", port: "9000"), editing: nil, sites: [], sharedPort: 80).cleaned != nil)
    test("004 folder over 1024 refused", normalizeFolder("/" + String(repeating: "a", count: 1024)).error != nil && normalizeFolder("/" + String(repeating: "a", count: 1023)).error == nil)
    test("004 folder rules: relative, root, control character", normalizeFolder("Sites/blog").error != nil && normalizeFolder("/").error != nil && normalizeFolder("///").error != nil && normalizeFolder("/a\u{07}b").error != nil && normalizeFolder("/a/b/").path == "/a/b")
    test("004 hostnames: lowercase, dedupe, sort, trailing dot", normalizeHostnames("B.Home, a.home a.HOME b.home.").list == ["a.home", "b.home"])
    test("004 the disk root cannot be hidden behind . or ..", normalizeFolder("/.").error != nil && normalizeFolder("/Users/..").error != nil && normalizeFolder("/a/../b/").path == "/b")
    test("004 hostname limits have their own sentences", normalizeHostnames(String(repeating: "a", count: 64) + ".home").error == "Each part of a hostname can be 63 characters at most." && normalizeHostnames(Array(repeating: String(repeating: "a", count: 61), count: 5).joined(separator: ".")).error == "A hostname can be 253 characters at most.")
    test("004 a changed form cannot be saved while a change is in flight", { let m = model("rebuilding"); return !m.canSave(SiteForm(input: blogForm)) }())
    test("004 saving an edit to a site removed elsewhere is refused, not re-added", { let m = model(); m.openEdit(m.sites[0]); m.sheet!.input.name = "x"; m.sites.removeAll { $0.id == 1 }; m.commit(); return m.sites.count == 2 && m.sheet?.refusal?.message == "This site was removed elsewhere, so it can’t be saved." }())
    test("004 at 100 sites Add Site does not open", { let m = model(); for i in 100..<200 { m.sites.append(Site(id: i, name: "s\(i)", folder: "/x", port: 9000 + i, hostnames: [], enabled: false)) }; m.openAdd(); return m.sheet == nil }())
    test("004 hostnames: bad characters and hyphen edges refused", ["a_b", "-a.home", "a-.home", "a..home", "ü.home", "a/b"].allSatisfy { normalizeHostnames($0).error != nil } && normalizeHostnames("a-b.home").error == nil)
    test("004 hostname length: 253 total, 63 per part", normalizeHostnames(String(repeating: "a", count: 63) + ".home").error == nil && normalizeHostnames(String(repeating: "a", count: 64) + ".home").error != nil && normalizeHostnames(Array(repeating: String(repeating: "a", count: 61), count: 5).joined(separator: ".")).error != nil)
    test("004 20 hostnames fine, 21 refused", normalizeHostnames((1...20).map { "h\($0).home" }.joined(separator: " ")).error == nil && normalizeHostnames((1...21).map { "h\($0).home" }.joined(separator: " ")).error != nil)
    test("004 the 101st site is refused", { var s: [Site] = []; for i in 1...100 { s.append(Site(id: i, name: "s\(i)", folder: "/x", port: 9000 + i, hostnames: [], enabled: false)) }
        return check(Input(name: "N", folder: "/x", port: "8085"), editing: nil, sites: s, sharedPort: 80).issue?.message == "There can be 100 sites at most." }())

    // 004 edit a site
    test("005 editing starts clean: Save unavailable", { let m = model(); m.openEdit(m.sites[0]); return m.sheet?.dirty == false && !m.canSave(m.sheet!) }())
    test("005 a change makes Save available", { let m = model(); m.openEdit(m.sites[0]); m.sheet!.input.name = "The Blog"; return m.canSave(m.sheet!) }())
    test("005 a site keeps its own port and hostnames when saved", { let m = model(); m.openEdit(m.sites[0]); m.sheet!.input.name = "The Blog"; return m.issue(m.sheet!) == nil }())
    test("005 saving writes the change and rebuilds", { let m = model(); m.openEdit(m.sites[0]); m.sheet!.input.port = "8090"; m.commit(); return m.sites[0].port == 8090 && m.sheet == nil && m.sites[0].id == 1 }())
    test("005 clearing the port while keeping a hostname is fine", { let m = model(); m.openEdit(m.sites[0]); m.sheet!.input.port = ""; return m.issue(m.sheet!) == nil && m.canSave(m.sheet!) }())
    test("005 clearing both port and hostnames is refused by gating", { let m = model(); m.openEdit(m.sites[0]); m.sheet!.input.port = ""; m.sheet!.input.hostnames = ""; return !m.canSave(m.sheet!) }())
    test("005 editing does not change whether the site is on", { let m = model(); m.openEdit(m.sites[2]); m.sheet!.input.name = "Pics"; m.commit(); return m.sites[2].enabled == false }())
    test("005 an edit onto another site's port is refused", { let m = model(); m.openEdit(m.sites[0]); m.sheet!.input.port = "8083"; return m.issue(m.sheet!)?.message == "Port 8083 is the own port of Photos." }())

    // 005 turn a site on or off
    test("006 toggling off then on", { let m = model(); m.toggle(1); let off = m.sites[0].enabled; m.toggle(1); return !off && m.sites[0].enabled }())
    test("006 turning off the last enabled site removes the container, sites kept", { let m = model(); m.toggle(1); m.toggle(2); return m.container == .absent && m.sites.count == 3 && m.status.label == "Every site is off" }())
    test("006 turning a site on starts the server again", { let m = model(); m.toggle(1); m.toggle(2); m.toggle(3); return m.container == .running && m.status.label == "Serving 1 site" }())
    test("006 no toggling while a change is in flight", { let m = model("rebuilding"); m.toggle(1); return m.sites[0].enabled }())
    test("006 a site's switch shows working", { let m = model("working:Blog"); return m.busy.contains(1) && m.inFlight }())
    test("006 an enabled site is Served only when the server is current", model().state(of: model().sites[0]) == .served && model("stale").state(of: model().sites[0]) == .applying && model().state(of: model().sites[2]) == .off)

    // 006 remove a site
    test("007 remove deletes the site, not the folder", { let m = model(); let fs0 = m.fs; m.remove(1); return m.sites.map(\.id) == [2, 3] && m.fs == fs0 }())
    test("007 removing the open site clears the detail", { let m = model(); m.choose(1); m.remove(1); return m.selected == nil && m.column == .content }())
    test("007 removing the last enabled site removes the container", { let m = model(); m.remove(3); m.remove(1); m.remove(2); return m.container == .absent && m.status.label == "No sites yet" }())
    test("007 nothing is removed while a change is in flight", { let m = model("rebuilding"); m.remove(1); return m.sites.count == 3 }())
    test("007 Remove Site asks first", { let m = model(); m.choose(1); m.apply(script: "remove"); return m.alert == .remove(1) && m.sites.count == 3 }())

    // 007 keep or discard
    test("008 cancelling an untouched form leaves at once", { let m = model(); m.openAdd(); m.cancelSheet(); return m.sheet == nil && !m.discard }())
    test("008 cancelling a changed form asks", { let m = model(); m.openAdd(); m.sheet!.input.name = "x"; m.cancelSheet(); return m.sheet != nil && m.discard }())
    test("008 keep editing keeps the text", { let m = model(); m.openAdd(); m.sheet!.input.name = "x"; m.cancelSheet(); m.discard = false; return m.sheet?.input.name == "x" }())
    test("008 discard leaves with nothing saved", { let m = model(); m.openEdit(m.sites[0]); m.sheet!.input.name = "x"; m.cancelSheet(); m.closeSheet(); return m.sheet == nil && m.sites[0].name == "Blog" }())
    test("008 an edit put back to the original is clean", { let m = model(); m.openEdit(m.sites[0]); m.sheet!.input.name = "x"; m.sheet!.input.name = "Blog"; return !m.sheet!.dirty }())

    // 008 try again
    test("009 Try Again rebuilds and starts the container", { let m = model("stopped"); m.serverProblem = "x"; m.tryAgain(); return m.container == .running && m.current && m.problem == nil && m.serverProblem == nil }())
    test("009 Try Again with Docker still down keeps the warning", { let m = model("dockerdown"); m.tryAgain(); return m.banner?.title == "Docker is not reachable" }())
    test("009 Try Again when Docker answers applies the kept changes", { let m = model("dockerdown"); m.toggle(1); m.dockerAnswers = true; m.tryAgain(); return !m.dockerDown && m.current && m.container == .running && m.banner == nil }())

    // 009 the port for hostnames
    test("011 shared port defaults to 80", model().sharedPort == 80 && model().draftPort == "80")
    test("011 an untouched port cannot be saved or reverted", { let m = model(); return !m.canSavePort && !m.portDirty }())
    test("011 a valid new port can be saved, and rebuilds", { let m = model("stale"); m.draftPort = "8080"; let c = m.canSavePort; m.savePort(); return c && m.sharedPort == 8080 && m.current }())
    test("011 a port that is another site's own port is refused by name", model("settings-error").portError == "Port 8081 is the own port of Blog." && !model("settings-error").canSavePort)
    test("011 not a number, 0 and 65536 are refused", ["abc", "0", "65536", "80.5"].allSatisfy { let m = model(); m.draftPort = $0; return m.portError == portMessage && !m.canSavePort })
    test("011 a blank port gives no error but cannot be saved", { let m = model(); m.draftPort = ""; return m.portError == nil && !m.canSavePort }())
    test("011 revert restores the saved port", { let m = model(); m.draftPort = "9"; m.revertPort(); return m.draftPort == "80" && !m.portDirty }())
    test("011 the new port shows in addresses", { let m = model(); m.draftPort = "8080"; m.savePort(); return addresses(of: m.sites[0], sharedPort: m.sharedPort) == ["studio.local:8081", "blog.home:8080"] }())
    test("011 a site cannot take the new shared port", { let m = model(); m.draftPort = "8080"; m.savePort(); return m.issue(SiteForm(input: Input(name: "N", folder: "/x", port: "8080")))?.message == "Port 8080 is the port for hostnames. Choose another." }())

    // 010 docker
    test("012 default is this machine", model().local && model().dockerLabel == "Docker on this machine")
    test("012 Connect needs a valid address", { let m = model(); m.dockerDraft = "192.168.1.20"; let bad = m.dockerAddressError != nil && !m.canConnect; m.dockerDraft = "tcp://192.168.1.20:2375"; return bad && m.canConnect }())
    test("012 a blank address gives no error and cannot connect", { let m = model(); return m.dockerAddressError == nil && !m.canConnect }())
    test("012 connecting switches Docker, clears the field and rebuilds", { let m = model("dockerdown"); m.dockerDraft = "tcp://10.0.0.5:2375"; m.connect(); return m.docker == .remote("tcp://10.0.0.5:2375") && !m.dockerDown && m.container == .running && m.dockerDraft == "" }())
    test("012 Use This Machine returns", { let m = model("remote"); m.useThisMachine(); return m.local }())
    test("012 Docker unreachable shows a banner pointing to Settings and keeps the sites", { let m = model("dockerdown"); return m.banner?.title == "Docker is not reachable" && m.sites.count == 3 }())
    test("012 a change made while Docker is down is kept and not yet applied", { let m = model("dockerdown"); m.toggle(1); return !m.sites[0].enabled && !m.current }())

    // 011 log
    test("013 no container: nothing to read", model("nolog").log.isEmpty && model("nolog").container == .absent)
    test("013 the container's last site off clears the log view", { let m = model(); m.toggle(1); m.toggle(2); return m.log.isEmpty }())
    test("013 a server that starts again has a log", { let m = model("alloff"); m.toggle(1); return !m.log.isEmpty }())

    // 012 folder missing
    test("010 an enabled site with a missing folder is not served", { let m = model("allmissing"); return m.servable.isEmpty && m.state(of: m.sites[0]) == .missing("The folder is not there.") }())
    test("010 a disabled site with a missing folder is just off", { let m = model("allmissing"); m.toggle(4); return m.state(of: m.sites[0]) == .off }())
    test("010 a file in place of the folder is named", { let m = model(); m.sites[0].folder = "/Users/me/notes.txt"; return m.state(of: m.sites[0]) == .missing("That is a file, not a folder.") }())
    test("010 on another Docker folders are not checked", { let m = model("remote,allmissing"); return m.state(of: m.sites[0]) != .missing("The folder is not there.") && !m.servable.isEmpty }())
    test("010 one missing folder leaves the others served", { let m = model("many"); return m.servable.count == m.sites.filter { $0.enabled }.count - 1 }())

    // 013 recovery
    test("015 a failed load offers Try Again that recovers", { let m = model("loadfail"); m.loadFailed = false; return m.sites.count == 3 }())

    // 014-016 agents
    test("016 list is sorted and carries the server", { let r = model("many").agentList(); return r.sites.map(\.name) == r.sites.map(\.name).sorted { $0.localizedCaseInsensitiveCompare($1) == .orderedAscending } && r.server == ServerInfo(state: "running", sharedPort: 80, problem: nil) }())
    test("016 list never fails when Docker is down; the problem is in server", { let r = model("dockerdown").agentList(); return r.sites.count == 3 && r.server.problem == "Docker is not reachable." }())
    test("016 list is read-only", { let m = model(); let before = m.sites; _ = m.agentList(); return m.sites == before }())
    test("016 a missing folder shows as the site's problem, only when enabled", { let r = model("many").agentList(); return r.sites.first { $0.name == "Portfolio" }?.problem == "The folder is not there." && r.sites.first { $0.name == "Demo" }?.problem == nil }())
    test("016 port 0 means none", model().agentList().sites.first { $0.name == "Docs" }?.port == 0)
    test("017 add returns the server and the site is on", { let m = model(); let r = m.agentAdd(name: "Notes", folder: "/Users/me/Sites/blog", port: 8085, hostnames: []); return r == .ok(m.serverInfo) && m.sites.last?.enabled == true }())
    test("017 add with only hostnames", { let m = model(); if case .ok = m.agentAdd(name: "Notes", folder: "/Users/me/Sites/blog", port: nil, hostnames: ["Notes.home"]) { return m.sites.last?.hostnames == ["notes.home"] && m.sites.last?.port == 0 }; return false }())
    test("017 add refuses with plain sentences", { let m = model()
        return m.agentAdd(name: "", folder: "/x", port: 9000, hostnames: []) == .fail("Give the site a name.")
        && m.agentAdd(name: "N", folder: "", port: 9000, hostnames: []) == .fail("Give the full path of the folder.")
        && m.agentAdd(name: "N", folder: "/Users/me/Sites/blog", port: nil, hostnames: []) == .fail("A site needs a port, a hostname, or both.")
        && m.agentAdd(name: "N", folder: "/Users/me/Sites/blog", port: 70000, hostnames: []) == .fail(portMessage)
        && m.agentAdd(name: "N", folder: "/Users/me/Sites/blog", port: 8081, hostnames: []) == .fail("Port 8081 is the own port of Blog.")
        && m.agentAdd(name: "N", folder: "/Users/me/Sites/none", port: 9000, hostnames: []) == .fail("The folder is not there.")
        && m.agentAdd(name: "N", folder: "relative", port: 9000, hostnames: []) == .fail("Use the full path of a folder, like /Users/me/Sites/blog.")
        && m.sites.count == 3 }())
    test("017 a Docker problem does not fail add", { let m = model("dockerdown"); let r = m.agentAdd(name: "Notes", folder: "/Users/me/Sites/blog", port: 8085, hostnames: []); if case .ok(let s) = r { return s.problem == "Docker is not reachable." && m.sites.count == 4 }; return false }())
    test("018 remove by name returns the count and the server", { let m = model(); return m.agentRemove(name: "Photos") == .ok(RemoveOutcome(removed: 1, server: m.serverInfo)) && m.sites.count == 2 }())
    test("018 an unknown name fails", model().agentRemove(name: "Nope") == .fail("There is no such site."))
    test("018 names are matched exactly", model().agentRemove(name: "blog") == .fail("There is no such site."))
    test("018 every site with that name is removed", { let m = model(); _ = add(m, "Blog", "/Users/me/Sites/blog", "8085"); if case .ok(let o) = m.agentRemove(name: "Blog") { return o.removed == 2 && m.sites.count == 2 }; return false }())
    test("018 the folder is untouched", { let m = model(); let f = m.fs; _ = m.agentRemove(name: "Blog"); return m.fs == f }())

    // component sizes (the shared component spec)
    test("layout columns at 980 are sidebar 280 and content 313.6", { let c = columnWidths(980); return c.sidebar == 280 && abs(c.content - 313.6) < 0.01 }())
    test("layout columns stop at 200 and 240, and at 280 and 330", { let lo = columnWidths(500), hi = columnWidths(1400); return lo.sidebar == 200 && lo.content == 240 && hi.sidebar == 280 && hi.content == 330 }())

    // contrast (WCAG): text 4.5:1, graphics 3:1, on the surface each sits on, both appearances
    for (n, a) in [("light", NSAppearance.Name.aqua), ("dark", NSAppearance.Name.darkAqua)] {
        let text: [(String, NSColor, NSColor)] = [
            ("label/grouped", Tok.label, Tok.bgGroupedElevated), ("label2/grouped", Tok.label2, Tok.bgGroupedElevated),
            ("label2/row", Tok.label2, Tok.bgGroupedElevated2), ("label2/elevated", Tok.label2, Tok.bgElevated),
            ("tint/grouped", Tok.tint, Tok.bgGroupedElevated), ("tint/row", Tok.tint, Tok.bgGroupedElevated2),
            ("red/row", Tok.red, Tok.bgGroupedElevated2), ("red/grouped", Tok.red, Tok.bgGroupedElevated), ("red/elevated", Tok.red, Tok.bgElevated),
            ("white/tint-fill (selected row)", .white, Tok.tintFill),
            ("label2/search field", Tok.label2, flat(Tok.fill4, over: Tok.bgGroupedElevated, a)),
            ("label/log card", Tok.label, Tok.bgGroupedElevated2), ("label/chip", Tok.label, flat(Tok.fill3, over: Tok.bgGroupedElevated2, a)),
        ]
        for (name, fg, bg) in text {
            let r = contrast(fg, bg, a); print(String(format: "INFO %@ %@ %.2f", n, name, r)); test("NFR \(n) \(name) >= 4.5", r >= 4.5)
        }
        let graphics: [(String, NSColor, NSColor)] = [
            ("status dot green/grouped row", Tok.green, Tok.bgGroupedElevated2), ("status dot orange/grouped row", Tok.orange, Tok.bgGroupedElevated2),
            ("status dot red/grouped row", Tok.red, Tok.bgGroupedElevated2), ("status dot idle (label2)/grouped row", Tok.label2, Tok.bgGroupedElevated2),
            ("warning triangle orange/row", Tok.orange, Tok.bgGroupedElevated2), ("warning triangle orange/grouped", Tok.orange, Tok.bgGroupedElevated),
            ("white warning triangle/selected row", .white, Tok.tintFill),
        ]
        for (name, fg, bg) in graphics {
            let r = contrast(fg, bg, a); print(String(format: "INFO %@ %@ %.2f", n, name, r)); test("NFR \(n) \(name) >= 3", r >= 3)
        }
        // Standard-control limits (decision D1): drawn as Apple draws them, with no outline, darker fill or extra stroke. Measured, not asserted.
        let onTrack = contrast(Tok.switchOn, Tok.bgGroupedElevated2, a)
        print(String(format: "MEASURED KNOWN-LIMIT %@ switch on track (system green) on row %.2f (graphic, as Apple's own switch; not asserted)", n, onTrack))
        let off = contrast(flat(Tok.fill, over: Tok.bgGroupedElevated2, a), Tok.bgGroupedElevated2, a)
        print(String(format: "MEASURED KNOWN-LIMIT %@ switch off track on row %.2f (graphic, plain grey with no outline; the row's words say Off; not asserted)", n, off))
        let thumb = contrast(.white, Tok.switchOn, a)
        print(String(format: "MEASURED KNOWN-LIMIT %@ white thumb on the green track %.2f (the thumb's position and the row's words carry the state; not asserted)", n, thumb))
        let onSel = contrast(Tok.switchOn, Tok.tintFill, a)
        print(String(format: "MEASURED KNOWN-LIMIT %@ green track on the selected row's tint fill %.2f (graphic; not asserted)", n, onSel))
        let chev = contrast(Tok.label3, Tok.bgGroupedElevated2, a)
        print(String(format: "MEASURED KNOWN-LIMIT %@ chevron (label3) on row %.2f (graphic, below 3:1 as Apple's own chevron; not asserted)", n, chev))
        let orangeText = contrast(Tok.orange, Tok.bgGroupedElevated2, a)
        print(String(format: "INFO %@ orange as text/row %.2f", n, orangeText))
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
    let view = PagesView(script: argument("--keys") ?? "many,select:Docs")
        .frame(width: parts[0], height: parts[1])
        .environment(\.colorScheme, argument("--appearance") == "dark" ? .dark : .light)
    let renderer = ImageRenderer(content: view)
    renderer.scale = 2
    guard let tiff = renderer.nsImage?.tiffRepresentation, let rep = NSBitmapImageRep(data: tiff),
          let png = rep.representation(using: .png, properties: [:]) else { return false }
    return (try? png.write(to: URL(fileURLWithPath: path))) != nil
}

@main
struct PagesApp: App {
    init() {
        if CommandLine.arguments.contains("--selftest") { exit(MainActor.assumeIsolated { selfTest() } ? 0 : 1) }
        if let out = argument("--render") { exit(MainActor.assumeIsolated { renderGrab(to: out) } ? 0 : 1) }
        NSApplication.shared.setActivationPolicy(.regular)
        DispatchQueue.main.async { NSApplication.shared.activate(ignoringOtherApps: true) }
    }
    var body: some Scene {
        WindowGroup("Pages") {
            PagesView(script: argument("--keys") ?? "many,select:Docs").frame(minWidth: 360, minHeight: 420)
        }
        .defaultSize(width: 980, height: 640)
    }
}
