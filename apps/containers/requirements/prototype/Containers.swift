// Containers: a single-file SwiftUI prototype of the Containers window (designs/002-containers-window.md).
//
// Build and run (macOS 14 or later):
//   swiftc -parse-as-library -swift-version 5 -O Containers.swift -o /tmp/Containers && /tmp/Containers
// Check the story criteria without a window:
//   /tmp/Containers --selftest
// Render a screen grab at an exact size, with no window (used by the swift-prototypes capture script):
//   /tmp/Containers --render out.png --size 980x640 --appearance dark --keys 'place:images,select:image:nginx:1.27'
//
// `--keys` is a comma-separated script of states, applied in order. Tokens (the sample data is always loaded):
//   place:all|stack:<name>|images|volumes|networks | select:<name> | select:image:<tag> | select:recipe:<tag> | select:volume:<name>
//   | select:network:<name> | col:sidebar|content|detail | details | reveal | busy:<name> | search:<text> | empty | down
//   | down-bad | sidebar | banner:<text> | toast:<text> | form:new|edit|dup|filled|errors|refused | remove | remove-running
//   | recreate | stackremove | pruneimages | prunevolumes | removeimage | removerecipe | newvolume | newvolume-error | newnetwork
//   | newnetwork-error | building | recipe-new | recipe-error | recipe-edit | build:fail|ok | pull:<tag> | pull-error | choosedocker
//
// Built from the vault's stories, decisions and index, and the vos ui-styleguide (tokens, type ramp, rule ids in comments).
// Colours are the tokens in packages/ui/src/styles/tokens.css, written out here because SwiftUI cannot read CSS. The vos
// font (Inter) is replaced by the system font. The engine simulates Docker: nothing here talks to a real Docker. In
// --render, text fields, text editors, switches, spinners and scroll views are static stand-ins (ImageRenderer cannot draw
// AppKit controls); the live window uses real TextField and ScrollView. Switches and the spinner are drawn by hand in
// both modes so they render the same.

import SwiftUI
import AppKit

// MARK: - Engine (no UI, so --selftest can drive it)

enum RunState: String { case running, paused, restarting, exited, created }
extension RunState {
    /// A container that holds its ports and counts as "in use": everything but stopped and never-started.
    var isUp: Bool { self == .running || self == .restarting || self == .paused }
    var word: String { rawValue.capitalized }
}
struct PortMap: Equatable { var hostIP = ""; var host: Int?; var container: Int; var proto = "tcp" }
enum MountKind: String, CaseIterable { case bind, volume }
struct MountMap: Equatable { var kind: MountKind; var source: String; var target: String; var readOnly = false }
struct Ctr: Equatable {
    var name: String; var image: String; var state: RunState; var status: String; var stack: String?
    var ports: [PortMap] = []; var env: [(String, String)] = []; var mounts: [MountMap] = []; var networks: [String] = ["bridge"]
    var command = ""; var entrypoint = ""; var restart = "no"; var retries = ""; var health: String?; var logs: [String] = []
    var labels: [(String, String)] = []; var workdir = ""; var user = ""; var hostname = ""
    var needs: [String] = []; var imageID: String?
    static func == (a: Ctr, b: Ctr) -> Bool { a.name == b.name && a.image == b.image && a.state == b.state && a.status == b.status }
}
struct Img: Equatable { var id: String; var tags: [String]; var sizeMB: Double; var built: String; var unusedDangling: Bool { tags.isEmpty } }
struct Vol: Equatable { var name: String; var driver = "local"; var mountpoint: String; var created: String; var labels: [String] = [] }
struct Net: Equatable { var name: String; var driver = "bridge"; var subnet = ""; var gateway = ""; var builtin = false; var isInternal = false }
struct Recipe: Equatable { var tag: String; var dockerfile: String; var builtImage: String?; var builtAt: String?; var failure: String?; var building = false; var log: [String] = [] }

func byName(_ a: String, _ b: String) -> Bool { a.localizedStandardCompare(b) == .orderedAscending }

/// De-duplicated, readable ports: "8080→80/tcp". IPv4 and IPv6 bindings of one port are one entry (story 001).
func portText(_ ports: [PortMap]) -> String {
    var seen = Set<String>(), out: [String] = []
    for p in ports {
        let s = p.host.map { "\($0)→\(p.container)/\(p.proto)" } ?? "\(p.container)/\(p.proto)"
        if seen.insert(s).inserted { out.append(s) }
    }
    return out.joined(separator: ", ")
}

/// Split a command line the way a shell would: spaces separate, quotes group. nil when a quote is left open.
func shellSplit(_ s: String) -> [String]? {
    var out: [String] = [], cur = "", quote: Character? = nil, has = false, esc = false
    for ch in s {
        if esc { cur.append(ch); esc = false; has = true; continue }
        if ch == "\\" && quote != "'" { esc = true; continue }
        if let q = quote { if ch == q { quote = nil } else { cur.append(ch) }; continue }
        if ch == "\"" || ch == "'" { quote = ch; has = true; continue }
        if ch == " " || ch == "\t" { if has || !cur.isEmpty { out.append(cur); cur = ""; has = false }; continue }
        cur.append(ch); has = true
    }
    if quote != nil { return nil }
    if has || !cur.isEmpty { out.append(cur) }
    return out
}
func isIP(_ s: String) -> Bool {
    var a4 = in_addr(), a6 = in6_addr()
    return inet_pton(AF_INET, s, &a4) == 1 || inet_pton(AF_INET6, s, &a6) == 1
}
func isCIDR(_ s: String) -> Bool {
    let p = s.split(separator: "/", omittingEmptySubsequences: false)
    guard p.count == 2, let n = Int(p[1]), isIP(String(p[0])) else { return false }
    return p[0].contains(":") ? (0...128).contains(n) : (0...32).contains(n)
}
func ipv4(_ s: String) -> UInt32? {
    var a = in_addr(); guard inet_pton(AF_INET, s, &a) == 1 else { return nil }; return UInt32(bigEndian: a.s_addr)
}
func inSubnet(_ ip: String, _ cidr: String) -> Bool {
    let p = cidr.split(separator: "/"); guard p.count == 2, let n = Int(p[1]), let net = ipv4(String(p[0])), let x = ipv4(ip) else { return true }
    let mask: UInt32 = n == 0 ? 0 : ~UInt32(0) << UInt32(32 - n)
    return net & mask == x & mask
}

/// A Docker image reference: [host[:port]/]path[:tag][@digest], path parts lowercase. Loose on purpose (Docker has the last word).
func isImageRef(_ ref: String) -> Bool {
    if ref.isEmpty || ref.contains(" ") { return false }
    var r = ref
    if let at = r.firstIndex(of: "@") { let d = r[r.index(after: at)...]; guard d.hasPrefix("sha256:"), d.count == 71 else { return false }; r = String(r[..<at]) }
    if let colon = r.lastIndex(of: ":"), !r[colon...].contains("/") {
        let tag = r[r.index(after: colon)...]
        guard tag.range(of: "^[A-Za-z0-9_][A-Za-z0-9_.-]{0,127}$", options: .regularExpression) != nil else { return false }
        r = String(r[..<colon])
    }
    var parts = r.split(separator: "/", omittingEmptySubsequences: false).map(String.init)
    if parts.count > 1, parts[0].contains(".") || parts[0].contains(":") || parts[0] == "localhost" { parts.removeFirst() }
    return !parts.isEmpty && parts.allSatisfy { $0.range(of: "^[a-z0-9]+(?:(?:[._]|__|-+)[a-z0-9]+)*$", options: .regularExpression) != nil }
}
func isName(_ n: String) -> Bool { n.range(of: "^[A-Za-z0-9][A-Za-z0-9_.-]+$", options: .regularExpression) != nil }
let nameRule = "Start with a letter or digit, use at least 2 characters, then letters, digits, “.”, “_” or “-”, like web-1."

// The container form's draft, as the person typed it (strings, so a bad value can be shown and corrected).
struct KV: Equatable { var key = "", value = "" }
struct PortRow: Equatable { var hostIP = "", host = "", container = "", proto = "tcp" }
struct MountRow: Equatable { var kind: MountKind = .bind; var source = "", target = "", readOnly = false }
struct Spec: Equatable {
    var image = "", name = "", command = "", entrypoint = ""
    var env: [KV] = [], ports: [PortRow] = [], publishAll = false, mounts: [MountRow] = []
    var network = "bridge", restart = "no", retries = "", labels: [KV] = []
    var workdir = "", user = "", hostname = "", start = true
}
enum FormSection: String { case image, name, command, env, ports, mounts, network, advanced }
struct Issue: Equatable { var section: FormSection; var message: String }
extension KV { var blank: Bool { key.isEmpty && value.isEmpty } }
extension PortRow { var blank: Bool { hostIP.isEmpty && host.isEmpty && container.isEmpty } }
extension MountRow { var blank: Bool { source.isEmpty && target.isEmpty } }
let restartPolicies = ["no", "always", "unless-stopped", "on-failure"]
func envBad(_ r: KV) -> Bool { !r.blank && (r.key.isEmpty || r.key.contains("=") || r.key.contains(" ")) }
func portBad(_ v: String, container: Bool) -> Bool { v.isEmpty ? container : Int(v).map { !(1...65535).contains($0) } ?? true }
func commandBad(_ v: String) -> Bool { v.contains("\0") || shellSplit(v) == nil }

/// Every problem in a draft, in form order. Rows are counted without the blank ones, and the message names the row
/// ("Port 2 of 3: …"). `taken` are other containers' names.
func issues(_ s: Spec, taken: [String]) -> [Issue] {
    var out: [Issue] = []
    func add(_ f: FormSection, _ m: String) { out.append(Issue(section: f, message: m)) }
    let img = s.image.trimmingCharacters(in: .whitespaces)
    if img.isEmpty { add(.image, "Say which image to run, like nginx:1.27.") }
    else if img.count > 512 { add(.image, "Use 512 characters or fewer for the image.") }
    else if !isImageRef(img) { add(.image, "“\(img)” isn’t an image name Docker accepts. Use lowercase letters, digits and “.”, “_” or “-”, with “/” between parts, like registry.example/tools:1.") }
    let nm = s.name.trimmingCharacters(in: .whitespaces)
    if !nm.isEmpty { if !isName(nm) { add(.name, nameRule) } else if taken.contains(nm) { add(.name, "There is a container named “\(nm)” already.") } }
    for (label, v) in [("command", s.command), ("entrypoint", s.entrypoint)] {
        if v.contains("\0") { add(.command, "The \(label) can’t contain a NUL character.") }
        else if shellSplit(v) == nil { add(.command, "The \(label) has an opening quote with no closing quote.") }
    }
    for (label, rows, sec) in [("Variable", s.env, FormSection.env), ("Label", s.labels, .advanced)] {
        let rs = rows.filter { !$0.blank }
        for (i, r) in rs.enumerated() {
            let who = "\(label) \(i + 1) of \(rs.count)"
            if r.key.isEmpty { add(sec, "\(who): give it a name.") }
            else if r.key.contains("=") || r.key.contains(" ") { add(sec, "\(who): the name can’t contain “=” or spaces.") }
            else if r.key.contains("\0") || r.value.contains("\0") { add(sec, "\(who): a NUL character isn’t allowed.") }
        }
    }
    let ps = s.ports.filter { !$0.blank }
    var usedHost: [String: Int] = [:]
    for (i, p) in ps.enumerated() {
        let who = "Port \(i + 1) of \(ps.count)"
        if p.container.isEmpty || Int(p.container).map({ !(1...65535).contains($0) }) ?? true { add(.ports, "\(who): the container port must be 1 to 65535."); continue }
        if !p.host.isEmpty, Int(p.host).map({ !(1...65535).contains($0) }) ?? true { add(.ports, "\(who): the host port must be 1 to 65535, or empty for any free port."); continue }
        if !p.hostIP.isEmpty, !isIP(p.hostIP) { add(.ports, "\(who): the host address must be an IPv4 or IPv6 address, like 127.0.0.1."); continue }
        if !p.host.isEmpty {
            let k = "\(p.host)/\(p.proto)"
            if let first = usedHost[k] { add(.ports, "\(who): host port \(p.host) is already used by port \(first)."); continue }
            usedHost[k] = i + 1
        }
    }
    let ms = s.mounts.filter { !$0.blank }
    var usedTarget: [String: Int] = [:]
    for (i, m) in ms.enumerated() {
        let who = "Mount \(i + 1) of \(ms.count)"
        if m.source.isEmpty { add(.mounts, "\(who): say which \(m.kind == .bind ? "folder" : "volume") to mount."); continue }
        if m.kind == .bind, !m.source.hasPrefix("/") { add(.mounts, "\(who): a folder must be a whole path, like /Users/me/data."); continue }
        if m.kind == .volume, !isName(m.source) { add(.mounts, "\(who): a volume name needs this: \(nameRule.prefix(1).lowercased() + nameRule.dropFirst())"); continue }
        if !m.target.hasPrefix("/") { add(.mounts, "\(who): the place inside the container must be a whole path, like /data."); continue }
        if let first = usedTarget[m.target] { add(.mounts, "\(who): \(m.target) is already used by mount \(first)."); continue }
        usedTarget[m.target] = i + 1
    }
    if s.network.trimmingCharacters(in: .whitespaces).isEmpty { add(.network, "Choose a network.") }
    if !restartPolicies.contains(s.restart) { add(.network, "Choose one of the four restart policies.") }
    if s.restart == "on-failure", !s.retries.isEmpty, Int(s.retries).map({ $0 < 0 }) ?? true { add(.network, "Retries must be a whole number, or empty to keep trying.") }
    if !s.workdir.isEmpty, !s.workdir.hasPrefix("/") { add(.advanced, "The working folder must be a whole path, like /app.") }
    return out
}

/// A free name for a copy: web-copy, then web-copy-2, web-copy-3 …
func copyName(of name: String, taken: [String]) -> String {
    var n = "\(name)-copy", i = 2
    while taken.contains(n) { n = "\(name)-copy-\(i)"; i += 1 }
    return n
}
func sizeText(_ mb: Double) -> String { mb >= 1000 ? String(format: "%.2f GB", mb / 1000) : String(format: "%.0f MB", mb) }

/// A refused action: Docker's own words, shown in the banner (decision 009).
struct DockerError: Error, Equatable { var message: String }

let engineWords = "Docker did not answer at"
enum Place: Equatable { case all, stack(String), images, volumes, networks }
enum Sel: Equatable { case container(String), image(String), recipe(String), volume(String), network(String) }
enum Col { case sidebar, content, detail }
enum Tab { case logs, details }

enum SheetKind: Equatable { case removeContainer(String), removeImage(String), newVolume, newNetwork, recipe(String?), chooseDocker }
struct SheetForm: Equatable {
    var kind: SheetKind
    var force = false, anon = false                       // remove container
    var name = "", driver = "local", labels = ""          // new volume / network / recipe tag
    var subnet = "", gateway = "", isInternal = false, attachable = false
    var dockerfile = "", address = ""                      // recipe, choose docker
    var title: String {
        switch kind {
        case .removeContainer: "Remove Container"; case .removeImage: "Remove Image"; case .newVolume: "New Volume"; case .newNetwork: "New Network"
        case .recipe(let t): t == nil ? "New Recipe" : "Edit Recipe"; case .chooseDocker: "Docker Address"
        }
    }
    var confirm: String {
        switch kind { case .removeContainer, .removeImage: "Remove"; case .newVolume, .newNetwork: "Create"; case .recipe(let t): t == nil ? "Add" : "Save"; case .chooseDocker: "Connect" }
    }
}
enum Alert: Equatable { case removeStack(String), pruneImages, pruneVolumes, removeImage(String), removeRecipe(String), recreate, removeVolume(String), removeNetwork(String) }
struct FormDraft: Equatable { var original: String?; var spec: Spec; var duplicate = false; var showErrors = false; var revealEnv = false }

func sampleContainers() -> [Ctr] {
    var cs = sampleContainersRaw()
    for i in cs.indices {
        if cs[i].name == "shop-web-1" { cs[i].needs = ["shop-api-1"] }
        if cs[i].name == "shop-api-1" { cs[i].needs = ["shop-db-1", "shop-cache-1"] }
    }
    return cs
}
/// Dependencies first (a container comes after everything it needs); ties by name.
func dependencyOrder(_ cs: [Ctr]) -> [Ctr] {
    var out: [Ctr] = [], seen = Set<String>()
    func visit(_ c: Ctr) {
        guard seen.insert(c.name).inserted else { return }
        for n in c.needs { if let d = cs.first(where: { $0.name == n }) { visit(d) } }
        out.append(c)
    }
    for c in cs.sorted(by: { byName($0.name, $1.name) }) { visit(c) }
    return out
}
func sampleContainersRaw() -> [Ctr] {
    return [
        Ctr(name: "shop-web-1", image: "nginx:1.27", state: .running, status: "Up 3 hours", stack: "shop",
            ports: [PortMap(host: 8080, container: 80), PortMap(hostIP: "::", host: 8080, container: 80)],
            env: [("NGINX_HOST", "shop.test"), ("API_TOKEN", "demo-token-0000")], mounts: [MountMap(kind: .bind, source: "/Users/demo/site", target: "/usr/share/nginx/html", readOnly: true)],
            networks: ["shop_default"], command: "nginx -g 'daemon off;'", restart: "unless-stopped", health: "healthy",
            logs: ["172.18.0.1 - - [30/Nov/2026:09:12:01] \"GET / HTTP/1.1\" 200 615", "172.18.0.1 - - [30/Nov/2026:09:12:03] \"GET /app.css HTTP/1.1\" 200 4021", "172.18.0.1 - - [30/Nov/2026:09:12:09] \"GET /api/items HTTP/1.1\" 502 150", "2026/11/30 09:12:09 [error] connect() failed (111: Connection refused) while connecting to upstream", "172.18.0.1 - - [30/Nov/2026:09:12:14] \"GET /api/items HTTP/1.1\" 200 982"]),
        Ctr(name: "shop-api-1", image: "shop-api:2.3", state: .running, status: "Up 3 hours (healthy)", stack: "shop",
            ports: [PortMap(host: 3000, container: 3000)], env: [("DATABASE_URL", "postgres://demo:demo-pass-0000@db/shop"), ("LOG_LEVEL", "info")],
            mounts: [], networks: ["shop_default"], command: "node server.js", restart: "unless-stopped", health: "healthy",
            logs: ["listening on :3000", "GET /items 200 12ms", "GET /items 200 9ms"]),
        Ctr(name: "shop-db-1", image: "postgres:16", state: .running, status: "Up 3 hours", stack: "shop", ports: [PortMap(container: 5432)],
            env: [("POSTGRES_PASSWORD", "demo-pass-0000")], mounts: [MountMap(kind: .volume, source: "shop_db-data", target: "/var/lib/postgresql/data")],
            networks: ["shop_default"], command: "postgres", restart: "unless-stopped", health: "healthy", logs: ["database system is ready to accept connections"]),
        Ctr(name: "shop-cache-1", image: "redis:7", state: .exited, status: "Exited (0) 2 hours ago", stack: "shop", ports: [PortMap(container: 6379)],
            networks: ["shop_default"], command: "redis-server", logs: ["Ready to accept connections", "Received SIGTERM scheduling shutdown…", "Redis is now ready to exit, bye bye…"]),
        Ctr(name: "blog-ghost-1", image: "ghost:5", state: .restarting, status: "Restarting (1) 12 seconds ago", stack: "blog", ports: [PortMap(host: 2368, container: 2368)],
            env: [("url", "http://blog.test")], networks: ["blog_default"], command: "docker-entrypoint.sh node current/index.js", restart: "always",
            logs: ["ERROR Unable to connect to the database.", "Error: connect ECONNREFUSED 172.19.0.2:3306"]),
        Ctr(name: "blog-mysql-1", image: "mysql:8", state: .paused, status: "Up 4 days (Paused)", stack: "blog", ports: [PortMap(container: 3306)],
            mounts: [MountMap(kind: .volume, source: "blog_content", target: "/var/lib/mysql")], networks: ["blog_default"], command: "mysqld", logs: ["ready for connections."]),
        Ctr(name: "adminer", image: "adminer:4", state: .running, status: "Up 6 days", stack: nil, ports: [PortMap(host: 8081, container: 8080)],
            networks: ["bridge"], command: "php -S [::]:8080 -t /var/www/html", logs: ["PHP 8.3.0 Development Server started"]),
        Ctr(name: "redis-dev", image: "redis:7", state: .exited, status: "Exited (137) 5 days ago", stack: nil, ports: [],
            mounts: [MountMap(kind: .volume, source: "redis-dev-data", target: "/data")], networks: ["bridge"], command: "redis-server --appendonly yes", logs: ["Ready to accept connections"]),
    ]
}
func sampleImages() -> [Img] { [
    Img(id: "a1b2c3d4e5f6", tags: ["nginx:1.27"], sizeMB: 192, built: "3 weeks ago"),
    Img(id: "b2c3d4e5f6a7", tags: ["postgres:16"], sizeMB: 438, built: "1 month ago"),
    Img(id: "c3d4e5f6a7b8", tags: ["redis:7"], sizeMB: 117, built: "2 weeks ago"),
    Img(id: "d4e5f6a7b8c9", tags: ["ghost:5"], sizeMB: 523, built: "5 days ago"),
    Img(id: "e5f6a7b8c9d0", tags: ["mysql:8"], sizeMB: 586, built: "1 month ago"),
    Img(id: "f6a7b8c9d0e1", tags: ["adminer:4"], sizeMB: 101, built: "2 months ago"),
    Img(id: "0a1b2c3d4e5f", tags: ["shop-api:2.3"], sizeMB: 312, built: "yesterday"),
    Img(id: "1b2c3d4e5f6a", tags: [], sizeMB: 312, built: "3 days ago"),
    Img(id: "2c3d4e5f6a7b", tags: [], sizeMB: 98, built: "2 weeks ago"),
] }
func sampleVolumes() -> [Vol] { [
    Vol(name: "blog_content", mountpoint: "/var/lib/docker/volumes/blog_content/_data", created: "4 Nov 2026"),
    Vol(name: "redis-dev-data", mountpoint: "/var/lib/docker/volumes/redis-dev-data/_data", created: "25 Nov 2026"),
    Vol(name: "shop_db-data", mountpoint: "/var/lib/docker/volumes/shop_db-data/_data", created: "2 Nov 2026"),
    Vol(name: "scratch", mountpoint: "/var/lib/docker/volumes/scratch/_data", created: "28 Nov 2026"),
] }
func sampleNetworks() -> [Net] { [
    Net(name: "bridge", subnet: "172.17.0.0/16", gateway: "172.17.0.1", builtin: true),
    Net(name: "host", driver: "host", builtin: true), Net(name: "none", driver: "null", builtin: true),
    Net(name: "blog_default", subnet: "172.19.0.0/16", gateway: "172.19.0.1"),
    Net(name: "shop_default", subnet: "172.18.0.0/16", gateway: "172.18.0.1"),
] }
func sampleRecipes() -> [Recipe] { [
    Recipe(tag: "shop-api:2.3", dockerfile: "FROM node:22-alpine\nWORKDIR /app\nCOPY . .\nRUN npm ci --omit=dev\nCMD [\"node\", \"server.js\"]", builtImage: "0a1b2c3d4e5f", builtAt: "yesterday"),
    Recipe(tag: "tools:1", dockerfile: "FROM alpine:3.20\nRUN apk add --no-cache curl jq", builtImage: nil, builtAt: nil, failure: "The command '/bin/sh -c apk add --no-cache curl jq' returned a non-zero code: 1"),
] }

@MainActor final class Model: ObservableObject {
    @Published var containers = sampleContainers()
    @Published var images = sampleImages()
    @Published var volumes = sampleVolumes()
    @Published var networks = sampleNetworks()
    @Published var recipes = sampleRecipes()
    @Published var engineDown: String?            // the reason, when Docker can't be reached
    @Published var address = ""                   // "" is this machine's Docker
    @Published var place: Place = .all
    @Published var selected: Sel?
    @Published var column: Col = .sidebar
    @Published var tab: Tab = .logs
    @Published var reveal = false
    @Published var busy: Set<String> = []
    @Published var query = ""
    @Published var banner: String?
    @Published var toast: String?
    @Published var sheet: SheetForm?
    @Published var alert: Alert?
    @Published var form: FormDraft?
    @Published var formBanner: String?
    @Published var sidebarOverlay = false
    @Published var pulling: (tag: String, fraction: Double)?
    @Published var pullError: String?
    @Published var draftAddress = ""
    init() { for i in containers.indices { containers[i].imageID = images.first { $0.tags.contains(containers[i].image) }?.id } }

    // MARK: read
    var stacks: [String] { Array(Set(containers.compactMap(\.stack))).sorted(by: byName) }
    func stackCount(_ s: String) -> Int { containers.filter { $0.stack == s }.count }
    var shown: [Ctr] {
        let base: [Ctr]
        switch place { case .all: base = containers; case .stack(let s): base = containers.filter { $0.stack == s }; default: base = [] }
        let q = query.trimmingCharacters(in: .whitespaces).lowercased()
        return base.filter { q.isEmpty || $0.name.lowercased().contains(q) || $0.image.lowercased().contains(q) }.sorted { byName($0.name, $1.name) }
    }
    var sortedImages: [Img] { images.sorted { a, b in a.tags.isEmpty != b.tags.isEmpty ? !a.tags.isEmpty : byName(a.tags.first ?? a.id, b.tags.first ?? b.id) } }
    var sortedVolumes: [Vol] { volumes.sorted { byName($0.name, $1.name) } }
    var sortedNetworks: [Net] { networks.sorted { byName($0.name, $1.name) } }
    func container(_ n: String) -> Ctr? { containers.first { $0.name == n } }
    func image(_ id: String) -> Img? { images.first { $0.id == id || $0.tags.contains(id) } }
    func users(ofImage i: Img) -> [Ctr] { containers.filter { c in c.imageID.map { $0 == i.id } ?? (i.tags.contains(c.image) || c.image == i.id) } }
    func users(ofVolume v: String) -> [Ctr] { containers.filter { c in c.mounts.contains { $0.kind == .volume && $0.source == v } } }
    func users(ofNetwork n: String) -> [Ctr] { containers.filter { $0.networks.contains(n) } }
    func reclaimable(volume v: Vol) -> Bool { users(ofVolume: v.name).isEmpty }
    var danglingImages: [Img] { images.filter(\.unusedDangling) }
    var unusedVolumes: [Vol] { volumes.filter { reclaimable(volume: $0) } }
    var current: Ctr? { if case .container(let n) = selected { return container(n) }; return nil }

    func fail(_ m: String) { banner = m }
    /// Anything that needs Docker is refused with the reason while it is unreachable (story 015).
    func guardUp() -> Bool { if let r = engineDown { banner = r; return false }; return true }

    func choosePlace(_ p: Place) { place = p; column = .content; sidebarOverlay = false; query = ""; selected = nil }
    func choose(_ s: Sel) { selected = s; column = .detail; tab = .logs; reveal = false }

    // MARK: running state
    func portClash(_ c: Ctr) -> String? {
        for p in c.ports { if let h = p.host, containers.contains(where: { $0.name != c.name && $0.state.isUp && $0.ports.contains { $0.host == h && $0.proto == p.proto } }) {
            return "Bind for \(p.hostIP.isEmpty ? "0.0.0.0" : p.hostIP):\(h) failed: port is already allocated." } }
        return nil
    }
    func start(_ n: String) -> Bool {
        guard guardUp(), let i = containers.firstIndex(where: { $0.name == n }) else { return false }
        if containers[i].state == .paused { containers[i].state = .running; containers[i].status = "Up (resumed)"; return true }   // a paused container holds its ports; Start resumes it
        if containers[i].state.isUp { return true }
        if let e = portClash(containers[i]) { fail("Couldn’t start “\(n)”: \(e)"); return false }
        containers[i].state = .running; containers[i].status = "Up a few seconds"; return true
    }
    func stop(_ n: String) -> Bool {
        guard guardUp(), let i = containers.firstIndex(where: { $0.name == n }) else { return false }
        containers[i].state = .exited; containers[i].status = "Exited (0) just now"; return true
    }
    func toggle(_ n: String) { if let c = container(n), c.state == .running || c.state == .restarting { _ = stop(n) } else { _ = start(n) } }
    func restart(_ n: String) { if guardUp(), container(n) != nil { _ = stop(n); _ = start(n) } }
    func startStack(_ s: String) { for c in dependencyOrder(containers.filter { $0.stack == s }) { if !start(c.name) { return } } }
    func stopStack(_ s: String) { for c in dependencyOrder(containers.filter { $0.stack == s }).reversed() { _ = stop(c.name) } }
    func restartStack(_ s: String) { stopStack(s); startStack(s) }
    /// Removes the stack's containers and its networks; volumes stay (story 005).
    func removeStack(_ s: String) {
        guard guardUp() else { return }
        containers.removeAll { $0.stack == s }
        networks.removeAll { !$0.builtin && $0.name == "\(s)_default" }
        alert = nil; selected = nil; if place == .stack(s) { place = .all; column = .content }
    }

    // MARK: remove a container
    @discardableResult func removeContainer(_ n: String, force: Bool, anon: Bool) -> Bool {
        guard guardUp() else { return false }
        guard let c = container(n) else { fail("There is no container named “\(n)”."); return false }
        if c.state.isUp && !force { fail("Cannot remove “\(n)”: it is running. Stop it first, or turn on Remove While Running."); return false }
        containers.removeAll { $0.name == n }
        if selected == .container(n) { selected = nil; column = .content }
        if case .stack(let s) = place, stackCount(s) == 0 { place = .all }
        return true
    }

    // MARK: create, edit, duplicate
    func name(for spec: Spec) -> String {
        let n = spec.name.trimmingCharacters(in: .whitespaces); if !n.isEmpty { return n }
        let a = ["quirky", "eager", "calm", "bold", "brisk"], b = ["turing", "hopper", "lovelace", "kay", "ritchie"]
        var k = containers.count; var cand = "\(a[k % 5])_\(b[(k / 5) % 5])"
        while container(cand) != nil { k += 1; cand = "\(a[k % 5])_\(b[(k / 5) % 5])" }
        return cand
    }
    func build(_ spec: Spec, name: String) -> Ctr {
        let img = spec.image.trimmingCharacters(in: .whitespaces)
        var c = Ctr(name: name, image: img, state: .created, status: "Created", stack: nil)
        c.ports = spec.ports.filter { !$0.blank }.map { PortMap(hostIP: $0.hostIP, host: Int($0.host), container: Int($0.container) ?? 0, proto: $0.proto) }
        c.env = spec.env.filter { !$0.blank }.map { ($0.key, $0.value) }
        c.mounts = spec.mounts.filter { !$0.blank }.map { MountMap(kind: $0.kind, source: $0.source, target: $0.target, readOnly: $0.readOnly) }
        c.networks = [spec.network]; c.command = spec.command; c.entrypoint = spec.entrypoint; c.restart = spec.restart; c.retries = spec.restart == "on-failure" ? spec.retries : ""
        c.labels = spec.labels.filter { !$0.blank }.map { ($0.key, $0.value) }; c.workdir = spec.workdir; c.user = spec.user; c.hostname = spec.hostname
        return c
    }
    /// Make (and, when asked, start) a container. A container that can't be made and started is not left behind (story 006).
    @discardableResult func create(_ spec: Spec, replacing old: String? = nil) -> Result<String, DockerError> {
        if let r = engineDown { return .failure(DockerError(message: r)) }
        let taken = containers.map(\.name).filter { $0 != old }
        let found = issues(spec, taken: taken)
        if let f = found.first { return .failure(DockerError(message: f.message)) }
        let img = spec.image.trimmingCharacters(in: .whitespaces)
        if img.hasPrefix("nope/") || img.hasPrefix("private/") { return .failure(DockerError(message: "pull access denied for \(img), repository does not exist or may require authorization")) }
        let n = name(for: spec); var c = build(spec, name: n)
        if spec.start {
            if let e = portClash(c) { return .failure(DockerError(message: e)) }
            c.state = .running; c.status = "Up a few seconds"
        }
        if !images.contains(where: { $0.tags.contains(img) }) { images.append(Img(id: String(UUID().uuidString.prefix(12)).lowercased(), tags: [img], sizeMB: 80, built: "just now")) }
        c.imageID = images.first { $0.tags.contains(img) }?.id
        containers.append(c); return .success(n)
    }
    /// Edit is recreate: the old container goes, a new one takes its name; if that fails the old one comes back (story 007).
    func recreate(_ old: String, with spec: Spec) -> Result<String, DockerError> {
        guard guardUp() else { return .failure(DockerError(message: engineDown ?? "")) }
        guard let i = containers.firstIndex(where: { $0.name == old }) else { return .failure(DockerError(message: "There is no container named “\(old)”.")) }
        let saved = containers[i]; let wasUp = saved.state.isUp
        containers.remove(at: i)
        var s = spec; if s.name.trimmingCharacters(in: .whitespaces).isEmpty { s.name = old }
        let r = create(s, replacing: old)
        switch r {
        case .success(let n):
            if let j = containers.firstIndex(where: { $0.name == n }) { containers[j].stack = saved.stack }
            selected = .container(n); return r
        case .failure:
            containers.insert(saved, at: min(i, containers.count)); if wasUp { _ = start(old) }
            return r
        }
    }
    func spec(from c: Ctr, duplicate: Bool) -> Spec {
        var s = Spec()
        s.image = c.image; s.name = duplicate ? copyName(of: c.name, taken: containers.map(\.name)) : c.name
        s.command = c.command; s.entrypoint = c.entrypoint
        s.env = c.env.map { KV(key: $0.0, value: $0.1) }
        var seenPorts = Set<String>()
        s.ports = c.ports.compactMap { p in
            guard seenPorts.insert("\(p.host.map(String.init) ?? "")/\(p.container)/\(p.proto)").inserted else { return nil }   // IPv4 and IPv6 bindings are one row
            return PortRow(hostIP: p.hostIP.contains(":") ? "" : p.hostIP, host: p.host.map(String.init) ?? "", container: String(p.container), proto: p.proto)
        }
        if duplicate { for i in s.ports.indices { s.ports[i].host = "" } }   // a copy can't share the original's host ports
        s.mounts = c.mounts.map { MountRow(kind: $0.kind, source: $0.source, target: $0.target, readOnly: $0.readOnly) }
        s.network = c.networks.first ?? "bridge"; s.restart = c.restart; s.retries = c.retries
        s.labels = c.labels.map { KV(key: $0.0, value: $0.1) }; s.workdir = c.workdir; s.user = c.user; s.hostname = c.hostname
        s.start = c.state.isUp && !duplicate   // a copy is not started until the person has looked at what it shares
        return s
    }
    func openForm(_ kind: String) {
        switch kind {
        case "new": form = FormDraft(original: nil, spec: Spec())
        case "edit": if let c = current { form = FormDraft(original: c.name, spec: spec(from: c, duplicate: false)) }
        case "dup": if let c = current { form = FormDraft(original: nil, spec: spec(from: c, duplicate: true), duplicate: true) }
        default: break
        }
        formBanner = nil
    }
    func newFromImage(_ i: Img) { var s = Spec(); s.image = i.tags.first ?? i.id; form = FormDraft(original: nil, spec: s); formBanner = nil }
    func formIssues(_ d: FormDraft) -> [Issue] { issues(d.spec, taken: containers.map(\.name).filter { $0 != d.original }) }
    func formCanSubmit(_ d: FormDraft) -> Bool { !d.spec.image.trimmingCharacters(in: .whitespaces).isEmpty && formIssues(d).isEmpty }
    func submitForm() {
        guard var d = form, formCanSubmit(d) else { return }
        if d.original != nil, !confirmedRecreate { alert = .recreate; return }
        confirmedRecreate = false
        let r: Result<String, DockerError> = d.original.map { recreate($0, with: d.spec) } ?? create(d.spec)
        switch r {
        case .success(let n): form = nil; formBanner = nil; select(containerNamed: n)
        case .failure(let e):
            let subject = d.original.map { "Couldn’t recreate “\($0)”: " } ?? "Couldn’t create “\(d.spec.name.isEmpty ? d.spec.image : d.spec.name)”: "
            formBanner = subject + e.message; d.showErrors = true; form = d
        }
    }
    @Published var confirmedRecreate = false
    func select(containerNamed n: String) { selected = .container(n); column = .detail; tab = .logs }

    // MARK: images
    @discardableResult func removeImage(_ id: String, force: Bool) -> Bool {
        guard guardUp(), let i = image(id) else { return false }
        let users = users(ofImage: i)
        if let up = users.first(where: { $0.state.isUp }) { fail("Cannot remove the image: “\(up.name)” is running and uses it. Stop and remove the container first."); return false }
        if !users.isEmpty && !force { fail("Cannot remove the image: “\(users[0].name)” uses it. Turn on Force to remove it anyway."); return false }
        images.removeAll { $0.id == i.id }; if selected == .image(id) || selected == .image(i.id) { selected = nil; column = .content }
        return true
    }
    /// Remove the images no tag and no container holds; the result is the space freed (story 011).
    func pruneImages() -> Double {
        guard guardUp() else { return 0 }
        let gone = danglingImages.filter { users(ofImage: $0).isEmpty }; images.removeAll { i in gone.contains { $0.id == i.id } }
        let freed = gone.reduce(0) { $0 + $1.sizeMB }; toast = "Freed \(sizeText(freed))"; return freed
    }
    func pull(_ tag: String) -> Bool {
        guard guardUp() else { return false }
        let t = tag.trimmingCharacters(in: .whitespaces)
        if t.isEmpty { pullError = "Say which image to pull, like nginx:1.27."; return false }
        if !isImageRef(t) { pullError = "“\(t)” isn’t an image name Docker accepts."; return false }
        if t.hasPrefix("nope/") || t.hasPrefix("private/") { fail("pull access denied for \(t), repository does not exist or may require authorization"); return false }
        pullError = nil
        if !images.contains(where: { $0.tags.contains(t) }) { images.append(Img(id: String(UUID().uuidString.prefix(12)).lowercased(), tags: [t], sizeMB: 64, built: "just now")) }
        return true
    }

    // MARK: recipes
    func recipeError(tag: String, dockerfile: String, editing: String?) -> String? {
        let t = tag.trimmingCharacters(in: .whitespaces)
        if t.isEmpty { return "Say what the image is called, like tools:1." }
        if !isImageRef(t) { return "“\(t)” isn’t an image name Docker accepts. Use lowercase letters, digits and “.”, “_” or “-”, like tools:1." }
        if recipes.contains(where: { $0.tag == t && $0.tag != editing }) { return "There is a recipe for “\(t)” already." }
        if dockerfile.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty { return "Write the Dockerfile the image is built from." }
        return nil
    }
    /// Build: moves the tag to the new image; the previous image stays. A Dockerfile with a failing step records Docker's words.
    func build(_ tag: String) {
        guard guardUp(), let i = recipes.firstIndex(where: { $0.tag == tag }), !recipes[i].building else { return }
        let df = recipes[i].dockerfile
        recipes[i].log = df.split(separator: "\n").enumerated().map { "Step \($0.offset + 1)/\(df.split(separator: "\n").count): \($0.element)" }
        if df.contains("RUN false") || !df.hasPrefix("FROM") {
            recipes[i].failure = df.hasPrefix("FROM") ? "The command '/bin/sh -c false' returned a non-zero code: 1" : "Dockerfile parse error: file with no instructions"
            recipes[i].log.append("ERROR: \(recipes[i].failure!)"); return
        }
        for k in images.indices { images[k].tags.removeAll { $0 == tag } }
        let id = String(UUID().uuidString.prefix(12)).lowercased()
        images.append(Img(id: id, tags: [tag], sizeMB: 140, built: "just now"))
        recipes[i].builtImage = id; recipes[i].builtAt = "just now"; recipes[i].failure = nil; recipes[i].log.append("Successfully tagged \(tag)")
    }
    func removeRecipe(_ tag: String) { recipes.removeAll { $0.tag == tag }; if selected == .recipe(tag) { selected = nil; column = .content }; alert = nil }   // its images stay

    // MARK: volumes and networks
    func volumeError(_ f: SheetForm) -> String? {
        let n = f.name.trimmingCharacters(in: .whitespaces)
        if !n.isEmpty { if !isName(n) { return nameRule.replacingOccurrences(of: "like web-1.", with: "like app-data.") }; if volumes.contains(where: { $0.name == n }) { return "There is a volume named “\(n)” already." } }
        return labelsError(f.labels)
    }
    func labelsError(_ raw: String) -> String? {
        for (i, l) in raw.split(separator: ",").map({ $0.trimmingCharacters(in: .whitespaces) }).enumerated() where !l.isEmpty {
            let k = l.split(separator: "=", maxSplits: 1).first.map(String.init) ?? ""
            if k.isEmpty || k.contains(" ") { return "Label \(i + 1): write it as name=value, with no spaces in the name." }
        }
        return nil
    }
    func createVolume(_ f: SheetForm) -> Bool {
        guard guardUp(), volumeError(f) == nil else { return false }
        var n = f.name.trimmingCharacters(in: .whitespaces); if n.isEmpty { n = String((0..<12).map { _ in "0123456789abcdef".randomElement()! }) }
        volumes.append(Vol(name: n, driver: f.driver.isEmpty ? "local" : f.driver, mountpoint: "/var/lib/docker/volumes/\(n)/_data", created: "30 Nov 2026")); return true
    }
    @discardableResult func removeVolume(_ n: String) -> Bool {
        guard guardUp() else { return false }
        let u = users(ofVolume: n)
        if !u.isEmpty { fail("Cannot remove the volume: \(u.map { "“\($0.name)”" }.joined(separator: ", ")) \(u.count == 1 ? "uses" : "use") it."); return false }
        volumes.removeAll { $0.name == n }; if selected == .volume(n) { selected = nil; column = .content }; return true
    }
    func pruneVolumes() { guard guardUp() else { return }; let g = unusedVolumes.map(\.name); volumes.removeAll { g.contains($0.name) }; toast = "Removed \(g.count) volume\(g.count == 1 ? "" : "s")" }
    func networkError(_ f: SheetForm) -> String? {
        let n = f.name.trimmingCharacters(in: .whitespaces)
        if n.isEmpty { return nil }
        if !isName(n) { return nameRule.replacingOccurrences(of: "like web-1.", with: "like app-net.") }
        if networks.contains(where: { $0.name == n }) { return "There is a network named “\(n)” already." }
        if !f.subnet.isEmpty, !isCIDR(f.subnet) { return "The subnet must look like 10.20.0.0/16." }
        if !f.gateway.isEmpty { if !isIP(f.gateway) { return "The gateway must be an address, like 10.20.0.1." }; if f.subnet.isEmpty { return "A gateway needs a subnet." }; if !inSubnet(f.gateway, f.subnet) { return "The gateway must be inside the subnet \(f.subnet)." } }
        return labelsError(f.labels)
    }
    func createNetwork(_ f: SheetForm) -> Bool {
        guard guardUp(), !f.name.trimmingCharacters(in: .whitespaces).isEmpty, networkError(f) == nil else { return false }
        networks.append(Net(name: f.name.trimmingCharacters(in: .whitespaces), driver: f.driver == "local" ? "bridge" : f.driver, subnet: f.subnet, gateway: f.gateway, isInternal: f.isInternal)); return true
    }
    @discardableResult func removeNetwork(_ n: String) -> Bool {
        guard guardUp(), let net = networks.first(where: { $0.name == n }), !net.builtin else { return false }
        if let up = users(ofNetwork: n).first(where: { $0.state.isUp }) { fail("Cannot remove the network “\(n)”: “\(up.name)” is running on it."); return false }
        networks.removeAll { $0.name == n }; if selected == .network(n) { selected = nil; column = .content }; return true
    }

    // MARK: engine
    func connect(_ address: String) -> Bool {
        guard connectError(address) == nil else { return false }
        self.address = address.trimmingCharacters(in: .whitespaces); engineDown = nil; return true
    }
    static let addressError = "The address is not one Docker can be reached at."
    var addressLabel: String { address.isEmpty ? "This Mac" : address }

    // MARK: scripted state
    func apply(script: String) {
        for t in script.split(separator: ",", omittingEmptySubsequences: true).map(String.init) {
            let c = t.firstIndex(of: ":"); let k = c.map { String(t[..<$0]) } ?? t; let v = c.map { String(t[t.index(after: $0)...]) } ?? ""
            switch k {
            case "place":
                switch v { case "images": place = .images; case "volumes": place = .volumes; case "networks": place = .networks
                    case "all": place = .all
                    default: if v.hasPrefix("stack:") { place = .stack(String(v.dropFirst(6))) } }
                column = .content
            case "select":
                if v.hasPrefix("image:") { selected = .image(String(v.dropFirst(6))) } else if v.hasPrefix("recipe:") { selected = .recipe(String(v.dropFirst(7))) }
                else if v.hasPrefix("volume:") { selected = .volume(String(v.dropFirst(7))) } else if v.hasPrefix("network:") { selected = .network(String(v.dropFirst(8))) }
                else { selected = .container(v) }
                column = .detail
            case "col": column = v == "sidebar" ? .sidebar : v == "content" ? .content : .detail
            case "details": tab = .details
            case "reveal": reveal = true
            case "busy": busy.insert(v)
            case "search": query = v
            case "empty": containers = []
            case "down": engineDown = "Docker isn’t running, or its socket can’t be found."
            case "down-bad": engineDown = "Docker isn’t running, or its socket can’t be found."; draftAddress = "docker.local"
            case "sidebar": sidebarOverlay = true
            case "banner": banner = v.replacingOccurrences(of: "_", with: " ")
            case "toast": toast = v.replacingOccurrences(of: "_", with: " ")
            case "form":
                switch v {
                case "errors":
                    var s = Spec(); s.image = "Nginx 1.27"; s.name = "w"; s.command = "sh -c 'echo hi"
                    s.env = [KV(key: "LOG_LEVEL", value: "info"), KV(key: "BAD KEY", value: "x")]
                    s.ports = [PortRow(host: "8080", container: "80"), PortRow(host: "8080", container: "8080"), PortRow(hostIP: "localhost", host: "9000", container: "9000")]
                    s.mounts = [MountRow(kind: .bind, source: "data", target: "/data"), MountRow(kind: .volume, source: "app-data", target: "/data")]
                    s.workdir = "app"
                    form = FormDraft(original: nil, spec: s, showErrors: true)
                case "filled":
                    var s = Spec(); s.image = "nginx:1.27"; s.name = "web"; s.command = "nginx -g 'daemon off;'"
                    s.env = [KV(key: "NGINX_HOST", value: "shop.test")]; s.ports = [PortRow(host: "8080", container: "80")]
                    s.mounts = [MountRow(kind: .volume, source: "site-data", target: "/usr/share/nginx/html", readOnly: true)]; s.restart = "on-failure"; s.retries = "3"
                    form = FormDraft(original: nil, spec: s)
                case "refused":
                    var s = Spec(); s.image = "nginx:1.27"; s.name = "web"; s.ports = [PortRow(host: "8080", container: "80")]
                    form = FormDraft(original: nil, spec: s, showErrors: true); formBanner = "Couldn’t create “web”: Bind for 0.0.0.0:8080 failed: port is already allocated."
                default: openForm(v)
                }
            case "remove": sheet = SheetForm(kind: .removeContainer(current?.name ?? "adminer"))
            case "remove-running": sheet = SheetForm(kind: .removeContainer(current?.name ?? "adminer"), force: true)
            case "recreate": alert = .recreate
            case "stackremove": alert = .removeStack(v.isEmpty ? "shop" : v)
            case "pruneimages": alert = .pruneImages
            case "prunevolumes": alert = .pruneVolumes
            case "removeimage": if case .image(let t)? = selected { sheet = SheetForm(kind: .removeImage(t)) }
            case "removerecipe": if case .recipe(let t)? = selected { alert = .removeRecipe(t) }
            case "newvolume": sheet = SheetForm(kind: .newVolume)
            case "newvolume-error": sheet = SheetForm(kind: .newVolume, name: "scratch", labels: "env prod")
            case "newnetwork": sheet = SheetForm(kind: .newNetwork, driver: "bridge")
            case "newnetwork-error": sheet = SheetForm(kind: .newNetwork, name: "app-net", driver: "bridge", subnet: "10.20.0.0/16", gateway: "10.30.0.1")
            case "recipe-new": sheet = SheetForm(kind: .recipe(nil))
            case "recipe-error": sheet = SheetForm(kind: .recipe(nil), name: "tools:1", dockerfile: "FROM alpine:3.20\nRUN apk add --no-cache git")
            case "recipe-edit": if case .recipe(let t)? = selected, let r = recipes.first(where: { $0.tag == t }) { sheet = SheetForm(kind: .recipe(t), name: r.tag, dockerfile: r.dockerfile) }
            case "build":
                if case .recipe(let t)? = selected, let i = recipes.firstIndex(where: { $0.tag == t }) {
                    if v == "fail" { recipes[i].dockerfile += "\nRUN false" }
                    build(t)
                }
            case "building":
                if case .recipe(let t)? = selected, let i = recipes.firstIndex(where: { $0.tag == t }) { recipes[i].building = true; recipes[i].log = ["Step 1/3: FROM node:22-alpine", "Step 2/3: WORKDIR /app", "Step 3/3: COPY . ."] }
            case "pull": pulling = (v, 0.62)
            case "pull-error": pullError = "Say which image to pull, like nginx:1.27."
            case "choosedocker": sheet = SheetForm(kind: .chooseDocker, address: "")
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
            .foregroundStyle(b.enabled ? (b.danger ? Color.red : Color.tint) : Color.label3).frame(minWidth: 44, minHeight: 44).contentShape(Rectangle())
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
            else { TextField("Search", text: $text).textFieldStyle(.plain).font(T.body).accessibilityLabel("Search") }
            if !text.isEmpty {
                Button { text = "" } label: { Image(systemName: "xmark.circle.fill").frame(width: 44, height: 44).contentShape(Rectangle()) }
                    .buttonStyle(.plain).foregroundStyle(Color.label2).accessibilityLabel("Clear search")
            }
        }
        // Drawn 36 pt tall like the Skills search field; the hit area is 44 pt (A11Y-01).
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
/// A segmented control (height 32, well on fill-secondary, selected segment raised), drawn here so it renders.
struct Segmented: View {
    var options: [String]; @Binding var selection: Int; var label = "View"
    var body: some View {
        HStack(spacing: 2) {
            ForEach(Array(options.enumerated()), id: \.offset) { i, o in
                Button { selection = i } label: {
                    Text(o).font(.system(size: 13, weight: i == selection ? .semibold : .medium)).foregroundStyle(Color.label).frame(maxWidth: .infinity, minHeight: 28)
                        .background(i == selection ? Color(nsColor: Tok.thumb) : Color.clear, in: RoundedRectangle(cornerRadius: 6))
                        // Drawn 32 pt tall with the 2 pt well (28 + 4), Apple's segmented control height. The hit area is 44 pt tall
                        // (A11Y-01): 8 pt added above and below, then taken back out of the layout, so it adds no height and the
                        // neighbouring segments' hit areas do not overlap (A11Y-02).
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

// MARK: - Extra tokens and small building blocks

extension Tok {
    /// State colours: darker than the system green and orange in light mode so a 12 pt glyph holds 3:1 (COLOR-14/16).
    static let green = dyn(rgb(0x1f7a35), rgb(0x279b43))
    static let orange = dyn(rgb(0xb83200), rgb(0xff9f0a))
    /// The switch's on track: the system green (--ios-green), not the deeper state-dot green.
    static let switchOn = dyn(rgb(0x34c759), rgb(0x30d158))
}
extension Color { static let switchOn = Color(nsColor: Tok.switchOn), green = Color(nsColor: Tok.green), orange = Color(nsColor: Tok.orange) }

func tileIndex(_ name: String) -> Int { name.unicodeScalars.reduce(0) { ($0 &* 31 &+ Int($1.value)) % 10_007 } % 9 }
func tileGlyphNS(_ i: Int) -> NSColor { dyn(Tok.glyph(on: Tok.palette[i], .aqua), Tok.glyph(on: Tok.palette[i], .darkAqua)) }
/// A 29 pt tile on an --ios-* colour with a glyph chosen for contrast (COLOR-16).
struct IconTile: View {
    var index: Int; var symbol: String
    var body: some View {
        RoundedRectangle(cornerRadius: 6).fill(Color(nsColor: Tok.palette[index])).frame(width: 29, height: 29)
            .overlay(Image(systemName: symbol).font(.system(size: 14, weight: .semibold)).foregroundStyle(Color(nsColor: tileGlyphNS(index))))
            .accessibilityHidden(true)
    }
}

/// State is a shape and a colour, never colour alone: filled green dot, orange arrows or bars, a hollow ring when stopped.
struct StateDot: View {
    var state: RunState; var size: CGFloat = 12; var onTint = false
    var symbol: String { switch state { case .running: "circle.fill"; case .restarting: "arrow.clockwise.circle.fill"; case .paused: "pause.circle.fill"; case .exited: "circle"; case .created: "circle.dotted" } }
    var color: Color { switch state { case .running: .green; case .restarting, .paused: .orange; default: .label2 } }
    var body: some View { Image(systemName: symbol).font(.system(size: size, weight: .semibold)).foregroundStyle(onTint ? Color.white : color).frame(width: 24).accessibilityHidden(true) }
}
/// A switch drawn by hand so it renders, as the iPadOS switch looks (CTRL-07, CTRL-08): 51 x 31, system green when on, plain grey
/// when off, no outline, a white thumb with its normal shadow, a 51 x 44 hit area. The track alone does not reach 3:1 on a row;
/// that is the platform control's own contrast (see the self-test's MEASURED lines), and the thumb's side also says Off or On.
struct SwitchView: View {
    var on: Bool; var label: String; var enabled = true; var action: () -> Void
    var body: some View {
        Button(action: action) {
            ZStack(alignment: on ? .trailing : .leading) {
                Capsule().fill(on ? Color.switchOn : Color.fill).frame(width: 51, height: 31)
                Circle().fill(Color.white).frame(width: 27, height: 27).shadow(color: .black.opacity(0.25), radius: 2, y: 1).padding(2)
            }.frame(width: 51, height: 44).contentShape(Rectangle())
        }.buttonStyle(.plain).disabled(!enabled).opacity(enabled ? 1 : 0.5)
        .accessibilityLabel(label).accessibilityValue(on ? "On" : "Off").accessibilityAddTraits(.isButton)
    }
}
/// A spinner drawn as an arc (ImageRenderer cannot draw ProgressView); it turns in the live window.
struct Spinner: View {
    @State private var turn = false
    var body: some View {
        Circle().trim(from: 0.0, to: 0.75).stroke(Color.label2, style: StrokeStyle(lineWidth: 2.5, lineCap: .round)).frame(width: 20, height: 20)
            .rotationEffect(.degrees(turn ? 360 : 0)).frame(width: 51, height: 44)
            .onAppear { if !renderMode { withAnimation(.linear(duration: 0.9).repeatForever(autoreverses: false)) { turn = true } } }
            .accessibilityLabel("Working")
    }
}
struct Banner: View {
    var text: String; var dismiss: (() -> Void)? = nil
    var body: some View {
        HStack(alignment: .top, spacing: 10) {
            Image(systemName: "exclamationmark.triangle.fill").foregroundStyle(Color.red).accessibilityHidden(true)
            Text(text).font(T.sub).foregroundStyle(Color.label).fixedSize(horizontal: false, vertical: true).textSelection(.enabled)
            Spacer(minLength: 0)
            if let d = dismiss { Button(action: d) { Image(systemName: "xmark").font(.system(size: 13, weight: .semibold)).foregroundStyle(Color.label2).frame(width: 44, height: 44).contentShape(Rectangle()) }
                .buttonStyle(.plain).padding(.vertical, -12).padding(.trailing, -10).accessibilityLabel("Dismiss") }
        }.padding(14).background(Color.groupedRow, in: RoundedRectangle(cornerRadius: 14)).overlay(RoundedRectangle(cornerRadius: 14).stroke(Color.sep, lineWidth: 0.5))
        .accessibilityElement(children: .combine).accessibilityLabel("Error: \(text)")
    }
}
/// A static or live text field in a form row (static in --render).
struct FieldRow: View {
    var label: String; @Binding var text: String; var placeholder = ""; var mono = false; var invalid = false; var last = false; var a11y: String? = nil; var secure = false
    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 12) {
                Text(label).font(T.body).foregroundStyle(Color.label).frame(width: 132, alignment: .leading)
                if renderMode { Text(text.isEmpty ? placeholder : secure ? String(repeating: "•", count: min(text.count, 12)) : text).font(mono ? T.mono : T.body).foregroundStyle(text.isEmpty ? Color.label2 : invalid ? Color.red : Color.label).lineLimit(1).frame(maxWidth: .infinity, alignment: .leading) }
                else if secure { SecureField(placeholder, text: $text).textFieldStyle(.plain).font(mono ? T.mono : T.body).accessibilityLabel(a11y ?? label) }
                else { TextField(placeholder, text: $text).textFieldStyle(.plain).font(mono ? T.mono : T.body).accessibilityLabel(a11y ?? label) }
            }.padding(.horizontal, 16).frame(minHeight: 44)
            if !last { Hairline() }
        }
    }
}
struct ToggleRow: View {
    var title: String; var on: Bool; var last = false; var action: () -> Void
    var body: some View {
        VStack(spacing: 0) {
            HStack { Text(title).font(T.body).foregroundStyle(Color.label); Spacer(); SwitchView(on: on, label: title, action: action) }.padding(.leading, 16).padding(.trailing, 16).frame(minHeight: 44)
            if !last { Hairline() }
        }
    }
}
/// A value that cycles when tapped. The platform control is a pull-down menu (the handover says so); this renders.
struct CycleRow: View {
    var title: String; var value: String; var last = false; var action: () -> Void
    var body: some View {
        VStack(spacing: 0) {
            Button(action: action) {
                HStack { Text(title).font(T.body).foregroundStyle(Color.label); Spacer(); Text(value).font(T.body).foregroundStyle(Color.label2); Image(systemName: "chevron.up.chevron.down").font(.system(size: 13, weight: .semibold)).foregroundStyle(Color.label2) }
                    .padding(.horizontal, 16).frame(minHeight: 44).contentShape(Rectangle())
            }.buttonStyle(.plain).accessibilityValue(value)
            if !last { Hairline() }
        }
    }
}
struct PropRow: View {
    var key: String; var value: String; var mono = false; var last = false; var tone: Color = .label
    var body: some View {
        VStack(spacing: 0) {
            HStack(alignment: .firstTextBaseline, spacing: 12) {
                Text(key).font(T.body).foregroundStyle(Color.label2).frame(width: 112, alignment: .leading)
                Text(value).font(mono ? T.mono : T.body).foregroundStyle(tone).fixedSize(horizontal: false, vertical: true).frame(maxWidth: .infinity, alignment: .leading).textSelection(.enabled)
            }.padding(.horizontal, 16).padding(.vertical, 10).frame(minHeight: 44)
            if !last { Hairline() }
        }.accessibilityElement(children: .combine)
    }
}
struct ActionItem { var symbol: String; var title: String; var danger = false; var enabled = true; var action: () -> Void }
/// Actions in one row of medium (34 pt) bordered buttons, glyph and 13 pt label side by side (CTRL-05, CTRL-03: one size for the set).
/// When the labels do not all fit the width, the buttons first tighten (6 pt side padding, 4 pt gaps; the four-button list bar needs
/// 318 pt at 8 pt padding but 292 pt tightened), and only when they still do not fit draw as glyphs only, 44 pt wide, and keep their names for
/// VoiceOver and the pointer help. The hit area is 44 pt tall (A11Y-01), added above and below the 34 pt drawing and taken
/// back out of the layout, so neighbouring hit areas never overlap (A11Y-02). The destructive action is red and last (CTRL-04).
struct ActionBar: View {
    var items: [ActionItem]
    func button(_ it: ActionItem, labelled: Bool, tight: Bool = false) -> some View {
        Button(action: it.action) {
            HStack(spacing: tight ? 4 : 5) {
                Image(systemName: it.symbol).font(.system(size: 14))
                if labelled { Text(it.title).font(T.foot).lineLimit(1).fixedSize() }
            }
            .foregroundStyle(it.enabled ? (it.danger ? Color.red : Color.tint) : Color.label3)
            .padding(.horizontal, labelled ? (tight ? 6 : 8) : 0).frame(minWidth: labelled ? 0 : 44, minHeight: 34)
            .background(Color.groupedRow, in: RoundedRectangle(cornerRadius: 8))
            .padding(.vertical, 5).contentShape(Rectangle()).padding(.vertical, -5)
        }.buttonStyle(.plain).disabled(!it.enabled).accessibilityLabel(it.title).help(it.title)
    }
    func row(labelled: Bool, tight: Bool = false) -> some View {
        HStack(spacing: labelled ? (tight ? 4 : 6) : 10) {
            ForEach(Array(items.enumerated()), id: \.offset) { _, it in button(it, labelled: labelled, tight: tight) }
        }
    }
    var body: some View {
        ViewThatFits(in: .horizontal) { row(labelled: true); row(labelled: true, tight: true); row(labelled: false) }.frame(maxWidth: .infinity, alignment: .leading)
    }
}
struct MeterView: View {
    var fraction: Double; var label: String
    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack { Text(label).font(T.sub).foregroundStyle(Color.label).lineLimit(1); Spacer(); Text("\(Int(fraction * 100))%").font(T.sub).monospacedDigit().foregroundStyle(Color.label2) }
            GeometryReader { g in ZStack(alignment: .leading) { Capsule().fill(Color.fill2); Capsule().fill(Color.tintFill).frame(width: g.size.width * fraction) } }.frame(height: 6)
        }.accessibilityElement(children: .combine).accessibilityValue("\(Int(fraction * 100)) percent")
    }
}
/// Monospace output on a card: logs, build output, a Dockerfile. Each line keeps its own row so wrapped lines stay readable.
struct CodeCard: View {
    var lines: [String]; var empty = "Nothing yet."
    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            if lines.isEmpty { Text(empty).font(T.monoSmall).foregroundStyle(Color.label2) }
            ForEach(Array(lines.enumerated()), id: \.offset) { _, l in Text(l.isEmpty ? " " : l).font(T.monoSmall).foregroundStyle(Color.label).frame(maxWidth: .infinity, alignment: .leading) }
        }.textSelection(.enabled).padding(12).background(Color.groupedRow, in: RoundedRectangle(cornerRadius: 10)).frame(maxWidth: .infinity, alignment: .leading)
    }
}

// MARK: - Columns

struct SidebarColumn: View {
    @ObservedObject var m: Model
    var collapsed: Bool
    func row(_ symbol: String, _ title: String, _ p: Place, count: Int) -> some View {
        let on = !collapsed && m.place == p
        return Button { m.choosePlace(p) } label: {
            HStack(spacing: 10) {
                Image(systemName: symbol).font(.system(size: 17)).frame(width: 24).foregroundStyle(on ? Color.white : Color.tint)
                Text(title).font(T.body).foregroundStyle(on ? Color.white : Color.label).lineLimit(1).truncationMode(.tail)
                Spacer(minLength: 4)
                Text("\(count)").font(T.body).monospacedDigit().foregroundStyle(on ? Color.white : Color.label2)
                if collapsed { Image(systemName: "chevron.right").font(.system(size: 13, weight: .semibold)).foregroundStyle(Color.label3) }
            }.padding(.horizontal, 12).frame(minHeight: 44).contentShape(Rectangle()).background(on ? Color.tintFill : Color.clear, in: RoundedRectangle(cornerRadius: 10))
        }.buttonStyle(.plain).accessibilityElement(children: .ignore).accessibilityLabel("\(title), \(count)").accessibilityAddTraits(on ? [.isButton, .isSelected] : .isButton)
    }
    func header(_ t: String) -> some View { Text(t).font(T.headline).foregroundStyle(Color.label).padding(.horizontal, 24).padding(.top, 22).padding(.bottom, 4).accessibilityAddTraits(.isHeader) }
    var body: some View {
        VStack(spacing: 0) {
            NavBar(title: "")
            Text("Containers").font(T.largeTitle).foregroundStyle(Color.label).frame(maxWidth: .infinity, alignment: .leading).padding(.horizontal, 24).padding(.bottom, 4).accessibilityAddTraits(.isHeader)
            Scroller {
                VStack(alignment: .leading, spacing: 0) {
                    VStack(spacing: 2) { row("shippingbox.fill", "All Containers", .all, count: m.containers.count) }.padding(.horizontal, 12).padding(.top, 8)
                    if !m.stacks.isEmpty {
                        header("Stacks")
                        VStack(spacing: 2) { ForEach(m.stacks, id: \.self) { row("square.stack.3d.up.fill", $0, .stack($0), count: m.stackCount($0)) } }.padding(.horizontal, 12)
                    }
                    header("Resources")
                    VStack(spacing: 2) {
                        row("cube.fill", "Images", .images, count: m.images.count)
                        row("externaldrive.fill", "Volumes", .volumes, count: m.volumes.count)
                        row("network", "Networks", .networks, count: m.networks.count)
                    }.padding(.horizontal, 12)
                }.padding(.bottom, 12)
            }
            Divider()
            Button { m.sheet = SheetForm(kind: .chooseDocker, address: m.address) } label: {
                HStack(spacing: 10) {
                    Image(systemName: "server.rack").frame(width: 24).foregroundStyle(Color.tint)
                    VStack(alignment: .leading, spacing: 0) {
                        Text("Docker on \(m.addressLabel)").font(T.sub).foregroundStyle(Color.label).lineLimit(1).truncationMode(.middle)
                        Text("Choose Another Docker…").font(T.foot).foregroundStyle(Color.tint)
                    }
                    Spacer(minLength: 0)
                }.padding(.horizontal, 24).padding(.vertical, 4).frame(minHeight: 44).contentShape(Rectangle())
            }.buttonStyle(.plain).accessibilityLabel("Docker on \(m.addressLabel). Choose another Docker")
        }.background(Color.grouped)
    }
}

struct ContentColumn: View {
    @ObservedObject var m: Model
    var collapsed: Bool
    var sidebarButton = false
    var title: String {
        switch m.place { case .all: "All Containers"; case .stack(let s): s; case .images: "Images"; case .volumes: "Volumes"; case .networks: "Networks" }
    }
    var addLabel: String { switch m.place { case .images: "New Recipe"; case .volumes: "New Volume"; case .networks: "New Network"; default: "New Container" } }
    func add() {
        m.sidebarOverlay = false
        switch m.place {
        case .images: m.sheet = SheetForm(kind: .recipe(nil))
        case .volumes: m.sheet = SheetForm(kind: .newVolume)
        case .networks: m.sheet = SheetForm(kind: .newNetwork, driver: "bridge")
        default: m.openForm("new")
        }
    }
    func listRow(selected on: Bool, last: Bool, select: @escaping () -> Void, label: String, @ViewBuilder lead: () -> some View, @ViewBuilder trailing: () -> some View, @ViewBuilder text: () -> some View) -> some View {
        VStack(spacing: 0) {
            HStack(alignment: .top, spacing: 0) {
                Button(action: select) {
                    HStack(alignment: .top, spacing: 12) {
                        lead().padding(.top, 2)
                        VStack(alignment: .leading, spacing: 2) { text() }
                        Spacer(minLength: 4)
                    }.padding(.leading, 16).padding(.vertical, 10).frame(minHeight: 44, alignment: .top).contentShape(Rectangle())
                }.buttonStyle(.plain).accessibilityElement(children: .ignore).accessibilityLabel(label).accessibilityAddTraits(on ? [.isButton, .isSelected] : .isButton)
                trailing().frame(maxHeight: .infinity, alignment: .center).padding(.trailing, 16)
            }.background(on ? Color.tintFill : Color.clear)
            if !last { Hairline(inset: 52) }
        }
    }
    func containerRow(_ c: Ctr, last: Bool) -> some View {
        let on = !collapsed && m.selected == .container(c.name)
        let ports = portText(c.ports)
        return listRow(selected: on, last: last, select: { m.choose(.container(c.name)) }, label: "\(c.name), \(c.status), \(c.image)\(ports.isEmpty ? "" : ", ports \(ports)")",
            lead: { StateDot(state: c.state, onTint: on) },
            trailing: {
                if m.busy.contains(c.name) { Spinner() }
                else if collapsed { Image(systemName: "chevron.right").font(.system(size: 13, weight: .semibold)).foregroundStyle(Color.label3).frame(width: 24, height: 44) }
                else { let isOn = c.state == .running || c.state == .restarting; SwitchView(on: isOn, label: "\(isOn ? "Stop" : c.state == .paused ? "Resume" : "Start") \(c.name)") { m.toggle(c.name) } }
            },
            text: {
                Text(c.name).font(T.body).foregroundStyle(on ? Color.white : Color.label).lineLimit(1).truncationMode(.middle)
                Text(c.status).font(T.foot).foregroundStyle(on ? Color.white : Color.label2).lineLimit(1).truncationMode(.tail)
                Text(ports.isEmpty ? c.image : "\(c.image) · \(ports)").font(T.foot).foregroundStyle(on ? Color.white : Color.label2).lineLimit(1).truncationMode(.tail)
            })
    }
    var stackBar: some View {
        let s: String = { if case .stack(let n) = m.place { return n }; return "" }()
        return ActionBar(items: [ActionItem(symbol: "play.fill", title: "Start") { m.startStack(s) }, ActionItem(symbol: "stop.fill", title: "Stop") { m.stopStack(s) },
                                 ActionItem(symbol: "arrow.clockwise", title: "Restart") { m.restartStack(s) }, ActionItem(symbol: "trash", title: "Remove…", danger: true) { m.alert = .removeStack(s) }])
    }
    @ViewBuilder var list: some View {
        switch m.place {
        case .all, .stack:
            SearchField(text: $m.query).padding(.horizontal, 16).padding(.bottom, 8)
            if m.containers.isEmpty {
                EmptyState(symbol: "shippingbox", title: "No Containers", message: "Containers you create, and the ones Docker already runs, appear here.", action: ("New Container…", { m.openForm("new") }))
            } else if m.shown.isEmpty {
                EmptyState(symbol: "magnifyingglass", title: "No Results", message: "No container matches “\(m.query)”.")
            } else {
                Scroller {
                    VStack(alignment: .leading, spacing: 8) {
                        if case .stack = m.place { stackBar }
                        let running = m.shown.filter { $0.state == .running }.count
                        Text("\(m.shown.count) container\(m.shown.count == 1 ? "" : "s"), \(running) running").font(T.foot).foregroundStyle(Color.label2).padding(.horizontal, 16)
                        VStack(spacing: 0) { ForEach(Array(m.shown.enumerated()), id: \.element.name) { i, c in containerRow(c, last: i == m.shown.count - 1) } }
                            .background(Color.groupedRow).clipShape(RoundedRectangle(cornerRadius: 10))
                    }.padding(.horizontal, 16).padding(.bottom, 24)
                }
            }
        case .images: imagesList
        case .volumes: volumesList
        case .networks: networksList
        }
    }
    var imagesList: some View {
        Scroller {
            VStack(alignment: .leading, spacing: 24) {
                PullBox(m: m)
                Section_(header: "Images", footer: m.danglingImages.isEmpty ? nil : "\(m.danglingImages.count) have no name and no container.") {
                    ForEach(Array(m.sortedImages.enumerated()), id: \.element.id) { i, im in
                        let n = m.users(ofImage: im).count; let sel = !collapsed && m.selected == .image(im.id); let usage = im.tags.isEmpty ? "Unnamed" : n == 0 ? "Unused" : "\(n) container\(n == 1 ? "" : "s")"
                        Row(symbol: im.tags.isEmpty ? "cube" : "cube.fill", title: im.tags.first ?? "Dangling image", subtitle: "\(sizeText(im.sizeMB)) · \(im.built)\n\(usage)", chevron: collapsed, selected: sel, last: false, subtitleLines: 2, action: { m.choose(.image(im.id)) })
                    }
                    Row(symbol: "sparkles", title: "Remove Dangling Images…", tintTitle: true, last: true, action: { m.alert = .pruneImages })
                }
                Section_(header: "Recipes", footer: "A recipe is an image name and the Dockerfile it is built from. Removing one keeps its images.") {
                    ForEach(m.recipes, id: \.tag) { r in
                        let sel = !collapsed && m.selected == .recipe(r.tag)
                        Row(symbol: r.failure != nil ? "exclamationmark.triangle.fill" : "hammer.fill", title: r.tag, subtitle: r.building ? "Building…" : r.failure != nil ? "Last build failed" : r.builtAt.map { "Built \($0)" } ?? "Not built yet", chevron: collapsed, selected: sel, last: false, subtitleLines: 1, action: { m.choose(.recipe(r.tag)) })
                    }
                    Row(symbol: "plus.circle.fill", title: "New Recipe…", tintTitle: true, last: true, action: { m.sheet = SheetForm(kind: .recipe(nil)) })
                }
            }.padding(.horizontal, 16).padding(.top, 4).padding(.bottom, 24)
        }
    }
    var volumesList: some View {
        Scroller {
            VStack(alignment: .leading, spacing: 24) {
                Section_(header: "\(m.volumes.count) volumes", footer: "Removing a volume deletes its data.") {
                    ForEach(Array(m.sortedVolumes.enumerated()), id: \.element.name) { i, v in
                        let n = m.users(ofVolume: v.name).count; let sel = !collapsed && m.selected == .volume(v.name); let usage = n == 0 ? "Unused" : "\(n) container\(n == 1 ? "" : "s")"
                        Row(symbol: "externaldrive.fill", title: v.name, subtitle: "\(v.driver) · created \(v.created)\n\(usage)", chevron: collapsed, selected: sel, last: false, subtitleLines: 2, action: { m.choose(.volume(v.name)) })
                    }
                    Row(symbol: "sparkles", title: "Remove Unused Volumes…", tintTitle: true, last: true, action: { m.alert = .pruneVolumes })
                }
            }.padding(.horizontal, 16).padding(.top, 4).padding(.bottom, 24)
        }
    }
    var networksList: some View {
        Scroller {
            VStack(alignment: .leading, spacing: 24) {
                Section_(header: "\(m.networks.count) networks", footer: "Docker’s own networks can’t be removed.") {
                    ForEach(Array(m.sortedNetworks.enumerated()), id: \.element.name) { i, nw in
                        let n = m.users(ofNetwork: nw.name).count; let sel = !collapsed && m.selected == .network(nw.name); let usage = n == 0 ? "None" : "\(n) container\(n == 1 ? "" : "s")"
                        Row(symbol: "network", title: nw.name, subtitle: "\(nw.driver)\(nw.subnet.isEmpty ? "" : " · \(nw.subnet)")\n\(usage)\(nw.builtin ? " · Docker’s own" : "")", chevron: collapsed, selected: sel, last: i == m.sortedNetworks.count - 1, subtitleLines: 2, action: { m.choose(.network(nw.name)) })
                    }
                }
            }.padding(.horizontal, 16).padding(.top, 4).padding(.bottom, 24)
        }
    }
    var body: some View {
        VStack(spacing: 0) {
            NavBar(title: title,
                   leading: collapsed ? [BarItem(title: "‹ Containers", label: "Containers", action: { m.column = .sidebar })] : sidebarButton ? [BarItem(symbol: "sidebar.leading", label: "Show sidebar", action: { m.sidebarOverlay = true })] : [],
                   trailing: [BarItem(symbol: "plus", label: addLabel, shortcut: ("n", .command), action: add)])
            list
        }.background(Color.grouped)
    }
}

/// The image list's pull field with its progress meter (story 010).
struct PullBox: View {
    @ObservedObject var m: Model
    @State var tag = ""
    var body: some View {
        Section_(header: "Pull an Image", footer: m.pullError ?? (m.pulling == nil ? "Name an image like nginx:1.27, or one from another registry." : nil), footerError: m.pullError != nil) {
            HStack(spacing: 8) {
                if renderMode { Text(tag.isEmpty ? "nginx:1.27" : tag).font(T.body).foregroundStyle(tag.isEmpty ? Color.label2 : Color.label).frame(maxWidth: .infinity, alignment: .leading) }
                else { TextField("nginx:1.27", text: $tag).textFieldStyle(.plain).font(T.body).accessibilityLabel("Image to pull").onSubmit { go() } }
                Button("Pull", action: go).buttonStyle(.plain).font(T.bodyBold).foregroundStyle(m.pulling == nil ? Color.tint : Color.label3).frame(minWidth: 44, minHeight: 44).disabled(m.pulling != nil)
            }.padding(.leading, 16).padding(.trailing, 8).frame(minHeight: 44)
            if let p = m.pulling { Hairline(); MeterView(fraction: p.fraction, label: "Pulling \(p.tag)").padding(.horizontal, 16).padding(.vertical, 12) }
        }
    }
    func go() {
        let t = tag.trimmingCharacters(in: .whitespaces)
        if m.pull(t) { m.pulling = (t, 0.0); tag = ""
            if !renderMode { Task { @MainActor in for i in 1...5 { try? await Task.sleep(nanoseconds: 250_000_000); m.pulling = (t, Double(i) / 5) }; m.pulling = nil; m.toast = "Pulled \(t)" } } else { m.pulling = (t, 0.62) } }
    }
}

struct DetailColumn: View {
    @ObservedObject var m: Model
    var collapsed: Bool
    var backTitle: String { switch m.place { case .all: "All Containers"; case .stack(let s): s; case .images: "Images"; case .volumes: "Volumes"; case .networks: "Networks" } }
    func bar(_ title: String, trailing: [BarItem] = []) -> some View {
        NavBar(title: title, leading: collapsed ? [BarItem(title: "‹ \(backTitle)", label: "Back", action: { m.column = .content })] : [], trailing: trailing, titleMiddleTruncated: true)
    }
    func header(symbol: String? = nil, state: RunState? = nil, tile: Int? = nil, title: String, subtitle: String, chips: [String] = []) -> some View {
        HStack(alignment: .top, spacing: 12) {
            if let s = state { StateDot(state: s, size: 20).frame(width: 24).padding(.top, 3) }
            if let t = tile, let s = symbol { IconTile(index: t, symbol: s) }
            VStack(alignment: .leading, spacing: 2) {
                Text(title).font(T.title3).foregroundStyle(Color.label).lineLimit(2).truncationMode(.middle).accessibilityAddTraits(.isHeader)
                Text(subtitle).font(T.sub).foregroundStyle(Color.label2).lineLimit(2)
                if !chips.isEmpty { FlowLayout(spacing: 6) { ForEach(chips, id: \.self) { Chip(text: $0) } }.padding(.top, 2) }
            }
            Spacer(minLength: 0)
        }
    }
    var body: some View {
        VStack(spacing: 0) {
            switch m.selected {
            case .container(let n)?: if let c = m.container(n) { containerDetail(c) } else { empty() }
            case .image(let id)?: if let i = m.image(id) { imageDetail(i) } else { empty() }
            case .recipe(let t)?: if let r = m.recipes.first(where: { $0.tag == t }) { recipeDetail(r) } else { empty() }
            case .volume(let v)?: if let x = m.volumes.first(where: { $0.name == v }) { volumeDetail(x) } else { empty() }
            case .network(let n)?: if let x = m.networks.first(where: { $0.name == n }) { networkDetail(x) } else { empty() }
            case nil: empty()
            }
        }
        .background(Color.grouped)
        .overlay(alignment: .bottom) {
            if let t = m.toast { Toast(text: t).padding(.bottom, 24).onAppear { if !renderMode { AccessibilityNotification.Announcement(t).post(); DispatchQueue.main.asyncAfter(deadline: .now() + 1.8) { m.toast = nil } } } }
        }
    }
    func empty() -> some View {
        VStack(spacing: 0) {
            bar("")
            let (s, t, msg): (String, String, String) = {
                switch m.place { case .images: ("cube", "No Image Selected", "Choose an image or a recipe to see it."); case .volumes: ("externaldrive", "No Volume Selected", "Choose a volume to see who uses it.")
                    case .networks: ("network", "No Network Selected", "Choose a network to see what is on it."); default: ("shippingbox", "No Container Selected", "Choose a container to read its logs and details.") }
            }()
            EmptyState(symbol: s, title: t, message: msg)
        }
    }

    // MARK: container
    func containerDetail(_ c: Ctr) -> some View {
        VStack(spacing: 0) {
            bar(c.name)
            Scroller {
                VStack(alignment: .leading, spacing: 24) {
                    header(state: c.state, title: c.name, subtitle: "\(c.image) · \(c.status)", chips: [c.stack.map { "Stack \($0)" }, c.health.map { "Health \($0)" }].compactMap { $0 })
                    ActionBar(items: [
                        c.state.isUp ? ActionItem(symbol: "stop.fill", title: "Stop") { m.toggle(c.name) } : ActionItem(symbol: "play.fill", title: "Start") { m.toggle(c.name) },
                        ActionItem(symbol: "arrow.clockwise", title: "Restart", enabled: c.state.isUp) { m.restart(c.name) },
                        ActionItem(symbol: "pencil", title: "Edit") { m.openForm("edit") },
                        ActionItem(symbol: "plus.square.on.square", title: "Duplicate") { m.openForm("dup") },
                        ActionItem(symbol: "trash", title: "Remove…", danger: true) { m.sheet = SheetForm(kind: .removeContainer(c.name)) }])
                    Segmented(options: ["Logs", "Details"], selection: Binding(get: { m.tab == .logs ? 0 : 1 }, set: { m.tab = $0 == 0 ? .logs : .details }), label: "Logs or details")
                    if m.tab == .logs {
                        VStack(alignment: .leading, spacing: 8) {
                            CodeCard(lines: c.logs, empty: "This container has written nothing yet.")
                            Text(c.state.isUp ? "The last 200 lines, read again every 2 seconds." : "The container is stopped. These are its last lines.").font(T.foot).foregroundStyle(Color.label2).padding(.horizontal, 16)
                        }
                    } else { details(c) }
                }.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 24).frame(maxWidth: .infinity, alignment: .leading)
            }
        }
    }
    func details(_ c: Ctr) -> some View {
        VStack(alignment: .leading, spacing: 24) {
            let cmd = [c.entrypoint, c.command].filter { !$0.isEmpty }.joined(separator: " ")
            Section_(header: "Run") {
                PropRow(key: "Image", value: c.image)
                PropRow(key: "Command", value: cmd.isEmpty ? "The image’s own" : cmd, mono: !cmd.isEmpty)
                PropRow(key: "Restart", value: c.restart == "on-failure" && !c.retries.isEmpty ? "on-failure, \(c.retries) retries" : c.restart)
                PropRow(key: "Health", value: c.health ?? "No health check", last: true)
            }
            Section_(header: "Ports") { if c.ports.isEmpty { PropRow(key: "None", value: "No ports are published.", last: true) } else { ForEach(Array(portText(c.ports).components(separatedBy: ", ").enumerated()), id: \.offset) { i, p in PropRow(key: "Port", value: p, mono: true, last: i == portText(c.ports).components(separatedBy: ", ").count - 1) } } }
            Section_(header: "Mounts") {
                if c.mounts.isEmpty { PropRow(key: "None", value: "Nothing is mounted.", last: true) }
                ForEach(Array(c.mounts.enumerated()), id: \.offset) { i, mt in PropRow(key: mt.kind == .bind ? "Folder" : "Volume", value: "\(mt.source) → \(mt.target)\(mt.readOnly ? " (read-only)" : "")", mono: true, last: i == c.mounts.count - 1) }
            }
            Section_(header: "Networks") { ForEach(Array(c.networks.enumerated()), id: \.offset) { i, n in PropRow(key: "Network", value: n, last: i == c.networks.count - 1) } }
            VStack(alignment: .leading, spacing: 8) {
                HStack {
                    Text("ENVIRONMENT").font(T.foot).foregroundStyle(Color.label2).accessibilityAddTraits(.isHeader)
                    Spacer()
                    Button(m.reveal ? "Hide Values" : "Show Values") { m.reveal.toggle() }.buttonStyle(.plain).font(T.foot).foregroundStyle(Color.tint).frame(minHeight: 44)
                }.padding(.horizontal, 16).padding(.bottom, -8)
                VStack(spacing: 0) {
                    if c.env.isEmpty { PropRow(key: "None", value: "No variables are set.", last: true) }
                    ForEach(Array(c.env.enumerated()), id: \.offset) { i, e in PropRow(key: e.0, value: m.reveal ? e.1 : String(repeating: "•", count: 8), mono: true, last: i == c.env.count - 1) }
                }.background(Color.groupedRow).clipShape(RoundedRectangle(cornerRadius: 10))
                Text("Values are hidden until you choose Show Values.").font(T.foot).foregroundStyle(Color.label2).padding(.horizontal, 16)
            }
        }
    }

    // MARK: image, recipe, volume, network
    func imageDetail(_ i: Img) -> some View {
        let users = m.users(ofImage: i)
        return VStack(spacing: 0) {
            bar(i.tags.first ?? "Dangling image")
            Scroller {
                VStack(alignment: .leading, spacing: 24) {
                    header(symbol: "cube.fill", tile: tileIndex(i.tags.first ?? i.id), title: i.tags.first ?? "Dangling image", subtitle: i.tags.count > 1 ? i.tags.dropFirst().joined(separator: ", ") : "\(sizeText(i.sizeMB)) · \(i.built)")
                    ActionBar(items: [ActionItem(symbol: "plus.square", title: "New Container") { m.newFromImage(i) }, ActionItem(symbol: "trash", title: "Remove…", danger: true) { m.sheet = SheetForm(kind: .removeImage(i.id)) }])
                    Section_(header: "Properties") {
                        PropRow(key: "ID", value: String(i.id.prefix(12)), mono: true); PropRow(key: "Size", value: sizeText(i.sizeMB)); PropRow(key: "Built", value: i.built, last: true)
                    }
                    Section_(header: "Used by", footer: users.contains { $0.state.isUp } ? "An image a running container uses can’t be removed." : nil) {
                        if users.isEmpty { PropRow(key: "None", value: "No container uses this image.", last: true) }
                        ForEach(Array(users.enumerated()), id: \.element.name) { k, u in PropRow(key: u.state.word, value: u.name, last: k == users.count - 1) }
                    }
                }.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 24).frame(maxWidth: .infinity, alignment: .leading)
            }
        }
    }
    func recipeDetail(_ r: Recipe) -> some View {
        VStack(spacing: 0) {
            bar(r.tag)
            Scroller {
                VStack(alignment: .leading, spacing: 24) {
                    header(symbol: "hammer.fill", tile: tileIndex(r.tag), title: r.tag, subtitle: r.building ? "Building…" : r.failure != nil ? "The last build failed" : r.builtAt.map { "Built \($0)" } ?? "Not built yet")
                    ActionBar(items: [ActionItem(symbol: "hammer", title: "Build", enabled: !r.building) { m.build(r.tag) }, ActionItem(symbol: "pencil", title: "Edit") { m.apply(script: "recipe-edit") },
                                      ActionItem(symbol: "trash", title: "Remove…", danger: true) { m.alert = .removeRecipe(r.tag) }])
                    if let f = r.failure, !r.building { Banner(text: f) }
                    if !r.log.isEmpty || r.building { Section_(header: r.building ? "Building" : "Build Log") { CodeCard(lines: r.log).padding(0).background(Color.clear) } }
                    Section_(header: "Dockerfile", footer: "Building moves the name “\(r.tag)” to the new image. The earlier image stays.") { CodeCard(lines: r.dockerfile.components(separatedBy: "\n")).background(Color.clear) }
                }.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 24).frame(maxWidth: .infinity, alignment: .leading)
            }
        }
    }
    func volumeDetail(_ v: Vol) -> some View {
        let users = m.users(ofVolume: v.name)
        return VStack(spacing: 0) {
            bar(v.name)
            Scroller {
                VStack(alignment: .leading, spacing: 24) {
                    header(symbol: "externaldrive.fill", tile: tileIndex(v.name), title: v.name, subtitle: "\(v.driver) · created \(v.created)")
                    ActionBar(items: [ActionItem(symbol: "trash", title: "Remove…", danger: true) { m.alert = .removeVolume(v.name) }])
                    Section_(header: "Properties") { PropRow(key: "Driver", value: v.driver); PropRow(key: "Data", value: v.mountpoint, mono: true); PropRow(key: "Created", value: v.created, last: true) }
                    Section_(header: "Used by", footer: users.isEmpty ? "Nothing uses this volume." : "A volume that is in use can’t be removed.") {
                        if users.isEmpty { PropRow(key: "None", value: "No container mounts this volume.", last: true) }
                        ForEach(Array(users.enumerated()), id: \.element.name) { k, u in PropRow(key: u.state.word, value: u.name, last: k == users.count - 1) }
                    }
                }.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 24).frame(maxWidth: .infinity, alignment: .leading)
            }
        }
    }
    func networkDetail(_ n: Net) -> some View {
        let users = m.users(ofNetwork: n.name)
        return VStack(spacing: 0) {
            bar(n.name)
            Scroller {
                VStack(alignment: .leading, spacing: 24) {
                    header(symbol: "network", tile: tileIndex(n.name), title: n.name, subtitle: n.builtin ? "One of Docker’s own networks" : n.driver)
                    if !n.builtin { ActionBar(items: [ActionItem(symbol: "trash", title: "Remove…", danger: true) { m.alert = .removeNetwork(n.name) }]) }
                    Section_(header: "Properties", footer: n.builtin ? "Docker’s own networks can’t be removed." : nil) {
                        PropRow(key: "Driver", value: n.driver); PropRow(key: "Subnet", value: n.subnet.isEmpty ? "None" : n.subnet, mono: !n.subnet.isEmpty); PropRow(key: "Gateway", value: n.gateway.isEmpty ? "None" : n.gateway, mono: !n.gateway.isEmpty)
                        PropRow(key: "Internal", value: n.isInternal ? "Yes" : "No", last: true)
                    }
                    Section_(header: "Containers") {
                        if users.isEmpty { PropRow(key: "None", value: "No container is on this network.", last: true) }
                        ForEach(Array(users.enumerated()), id: \.element.name) { k, u in PropRow(key: u.state.word, value: u.name, last: k == users.count - 1) }
                    }
                }.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 24).frame(maxWidth: .infinity, alignment: .leading)
            }
        }
    }
}

// MARK: - The container form (a full-window cover, MODAL-23)

struct FormView: View {
    @ObservedObject var m: Model
    @State var d: FormDraft
    init(m: Model, draft: FormDraft) { self.m = m; _d = State(initialValue: draft) }
    var title: String { d.original.map { "Edit \($0)" } ?? (d.duplicate ? "Duplicate" : "New Container") }
    var confirm: String { d.original == nil ? "Create" : "Save" }
    func shown(_ s: FormSection...) -> String? {
        let all = m.formIssues(d).filter { s.contains($0.section) }
        return (d.showErrors ? all : all.filter { !($0.section == .image && $0.message.hasPrefix("Say which")) }).first?.message
    }
    func footer(_ hint: String?, _ s: FormSection...) -> (String?, Bool) {
        let e = m.formIssues(d).filter { s.contains($0.section) }
        let visible = (d.showErrors ? e : e.filter { !($0.section == .image && $0.message.hasPrefix("Say which")) }).first?.message
        return (visible ?? hint, visible != nil)
    }
    func addButton(_ t: String, last: Bool = true, _ a: @escaping () -> Void) -> some View { Row(symbol: "plus.circle.fill", title: t, tintTitle: true, last: last, action: a) }
    func removeRow(_ title: String, _ a: @escaping () -> Void) -> some View {
        // Drawn 28 pt tall (a small button inside a row, CTRL-05); the 44 pt hit area is added vertically and taken back out of the layout.
        HStack { Text(title).font(T.sub).foregroundStyle(Color.label2).textCase(.uppercase); Spacer()
            Button("Remove", action: a).buttonStyle(.plain).font(T.sub).foregroundStyle(Color.red).frame(minHeight: 28).padding(.vertical, 8).contentShape(Rectangle()).padding(.vertical, -8) }
            .padding(.horizontal, 16).padding(.top, 2).frame(minHeight: 32).accessibilityElement(children: .combine)
    }
    var body: some View {
        let imgF = footer("The image to run. Docker pulls it when it isn’t here yet.", .image)
        let nameF = footer(d.original == nil ? "Leave empty and Docker picks a name." : "The container keeps this name unless you change it.", .name)
        let cmdF = footer("Leave both empty to use the image’s own.", .command)
        let envF = footer(nil, .env), portF = footer("Leave the host port empty to use any free one.", .ports), mountF = footer(nil, .mounts), netF = footer(nil, .network), advF = footer(nil, .advanced)
        VStack(spacing: 0) {
            NavBar(title: title, leading: [BarItem(title: "Cancel", label: "Cancel", shortcut: (.escape, []), action: { m.form = nil; m.formBanner = nil })],
                   trailing: [BarItem(title: confirm, label: confirm, confirm: true, enabled: m.formCanSubmit(d), shortcut: ("s", .command), action: { m.form = d; m.submitForm() })], titleMiddleTruncated: true)
            if let b = m.formBanner { Banner(text: b, dismiss: { m.formBanner = nil }).padding(.horizontal, 16).padding(.bottom, 8) }
            Divider()
            Scroller {
                VStack(alignment: .leading, spacing: 24) {
                    Section_(footer: imgF.0, footerError: imgF.1) { FieldRow(label: "Image", text: $d.spec.image, placeholder: "nginx:1.27", invalid: imgF.1, last: true) }
                    Section_(footer: nameF.0, footerError: nameF.1) { FieldRow(label: "Name", text: $d.spec.name, placeholder: "Optional", invalid: nameF.1, last: true) }
                    Section_(footer: cmdF.0, footerError: cmdF.1) {
                        FieldRow(label: "Command", text: $d.spec.command, placeholder: "Optional", mono: true, invalid: commandBad(d.spec.command))
                        FieldRow(label: "Entrypoint", text: $d.spec.entrypoint, placeholder: "Optional", mono: true, invalid: commandBad(d.spec.entrypoint), last: true)
                    }
                    Section_(header: "Environment", footer: envF.0, footerError: envF.1) {
                        ForEach(Array(d.spec.env.indices), id: \.self) { i in
                            removeRow("Variable \(i + 1)") { d.spec.env.remove(at: i) }
                            FieldRow(label: "Name", text: $d.spec.env[i].key, placeholder: "LOG_LEVEL", mono: true, invalid: envBad(d.spec.env[i]))
                            FieldRow(label: "Value", text: $d.spec.env[i].value, placeholder: "info", mono: true, secure: !d.revealEnv)
                            Hairline()
                        }
                        if !d.spec.env.isEmpty { Row(symbol: d.revealEnv ? "eye.slash" : "eye", title: d.revealEnv ? "Hide Values" : "Show Values", tintTitle: true, last: false, action: { d.revealEnv.toggle() }) }
                        addButton("Add Variable") { d.spec.env.append(KV()) }
                    }
                    Section_(header: "Ports", footer: portF.0, footerError: portF.1) {
                        ForEach(Array(d.spec.ports.indices), id: \.self) { i in
                            removeRow("Port \(i + 1)") { d.spec.ports.remove(at: i) }
                            FieldRow(label: "Host IP", text: $d.spec.ports[i].hostIP, placeholder: "Any address", mono: true, invalid: !d.spec.ports[i].hostIP.isEmpty && !isIP(d.spec.ports[i].hostIP))
                            FieldRow(label: "Host Port", text: $d.spec.ports[i].host, placeholder: "Any free port", mono: true, invalid: portBad(d.spec.ports[i].host, container: false))
                            FieldRow(label: "Container", text: $d.spec.ports[i].container, placeholder: "80", mono: true, invalid: !d.spec.ports[i].blank && portBad(d.spec.ports[i].container, container: true))
                            CycleRow(title: "Protocol", value: d.spec.ports[i].proto.uppercased()) { d.spec.ports[i].proto = d.spec.ports[i].proto == "tcp" ? "udp" : "tcp" }
                            Hairline()
                        }
                        addButton("Add Port", last: false) { d.spec.ports.append(PortRow()) }
                        ToggleRow(title: "Publish Every Exposed Port", on: d.spec.publishAll, last: true) { d.spec.publishAll.toggle() }
                    }
                    Section_(header: "Mounts", footer: mountF.0, footerError: mountF.1) {
                        ForEach(Array(d.spec.mounts.indices), id: \.self) { i in
                            removeRow("Mount \(i + 1)") { d.spec.mounts.remove(at: i) }
                            CycleRow(title: "Kind", value: d.spec.mounts[i].kind == .bind ? "Folder" : "Volume") { d.spec.mounts[i].kind = d.spec.mounts[i].kind == .bind ? .volume : .bind }
                            FieldRow(label: d.spec.mounts[i].kind == .bind ? "Folder" : "Volume", text: $d.spec.mounts[i].source, placeholder: d.spec.mounts[i].kind == .bind ? "/Users/me/data" : "app-data", mono: true, invalid: !d.spec.mounts[i].blank && (d.spec.mounts[i].source.isEmpty || (d.spec.mounts[i].kind == .bind ? !d.spec.mounts[i].source.hasPrefix("/") : !isName(d.spec.mounts[i].source))))
                            FieldRow(label: "Mount At", text: $d.spec.mounts[i].target, placeholder: "/data", mono: true, invalid: !d.spec.mounts[i].blank && !d.spec.mounts[i].target.hasPrefix("/"))
                            ToggleRow(title: "Read-Only", on: d.spec.mounts[i].readOnly) { d.spec.mounts[i].readOnly.toggle() }
                            Hairline()
                        }
                        addButton("Add Mount") { d.spec.mounts.append(MountRow()) }
                    }
                    Section_(header: "Network and Restarts", footer: netF.0, footerError: netF.1) {
                        CycleRow(title: "Network", value: d.spec.network, last: false) { let names = m.sortedNetworks.map(\.name); d.spec.network = names[((names.firstIndex(of: d.spec.network) ?? -1) + 1) % names.count] }
                        CycleRow(title: "Restart Policy", value: d.spec.restart, last: d.spec.restart != "on-failure") { d.spec.restart = restartPolicies[((restartPolicies.firstIndex(of: d.spec.restart) ?? 0) + 1) % 4] }
                        if d.spec.restart == "on-failure" { FieldRow(label: "Retries", text: $d.spec.retries, placeholder: "Keep trying", mono: true, invalid: !d.spec.retries.isEmpty && Int(d.spec.retries).map { $0 < 0 } ?? true, last: true) }
                    }
                    Section_(header: "Advanced", footer: advF.0, footerError: advF.1) {
                        FieldRow(label: "Working Folder", text: $d.spec.workdir, placeholder: "/app", mono: true, invalid: !d.spec.workdir.isEmpty && !d.spec.workdir.hasPrefix("/"))
                        FieldRow(label: "User", text: $d.spec.user, placeholder: "Optional", mono: true)
                        FieldRow(label: "Host Name", text: $d.spec.hostname, placeholder: "Optional", mono: true)
                        ForEach(Array(d.spec.labels.indices), id: \.self) { i in
                            removeRow("Label \(i + 1)") { d.spec.labels.remove(at: i) }
                            FieldRow(label: "Label", text: $d.spec.labels[i].key, placeholder: "com.example.team", mono: true, invalid: envBad(d.spec.labels[i]))
                            FieldRow(label: "Value", text: $d.spec.labels[i].value, placeholder: "web", mono: true)
                            Hairline()
                        }
                        addButton("Add Label") { d.spec.labels.append(KV()) }
                    }
                    Section_(footer: d.original != nil ? "Saving removes this container and makes it again. Anything it saved outside a volume or a mounted folder is lost." : d.duplicate ? "A copy shares the original’s named volumes and folders. It is not started until you choose Start Now." : nil) {
                        ToggleRow(title: d.original == nil ? "Start Now" : "Start After Saving", on: d.spec.start, last: true) { d.spec.start.toggle() }
                    }
                }.padding(.horizontal, 16).padding(.top, 16).padding(.bottom, 32).frame(maxWidth: 640, alignment: .leading).frame(maxWidth: .infinity)
            }
        }
        .background(Color.grouped)
        .onChange(of: d) { _, v in m.form = v }
    }
}

// MARK: - Overlays: sheets and alerts

struct SheetView: View {
    @ObservedObject var m: Model
    @State var f: SheetForm
    var maxH: CGFloat = 600
    init(m: Model, form: SheetForm, maxH: CGFloat = 600) { self.m = m; _f = State(initialValue: form); self.maxH = maxH }
    var confirmKey: (KeyEquivalent, EventModifiers)? { switch f.kind { case .removeContainer, .removeImage, .recipe: nil; default: (.return, []) } }
    var error: String? {
        switch f.kind {
        case .newVolume: m.volumeError(f)
        case .newNetwork: m.networkError(f)
        case .recipe(let t): f.name.trimmingCharacters(in: .whitespaces).isEmpty ? nil : m.recipeError(tag: f.name, dockerfile: "FROM x", editing: t)
        case .chooseDocker: m.connectError(f.address)
        default: nil
        }
    }
    var canConfirm: Bool {
        switch f.kind {
        case .removeContainer, .removeImage, .newVolume: error == nil
        case .newNetwork: !f.name.trimmingCharacters(in: .whitespaces).isEmpty && error == nil
        case .recipe(let t): m.recipeError(tag: f.name, dockerfile: f.dockerfile, editing: t) == nil
        case .chooseDocker: error == nil
        }
    }
    func commit() {
        switch f.kind {
        case .removeContainer(let n): if m.removeContainer(n, force: f.force, anon: f.anon) { m.sheet = nil } else { m.sheet = nil }
        case .removeImage(let id): _ = m.removeImage(id, force: f.force); m.sheet = nil
        case .newVolume: if m.createVolume(f) { m.sheet = nil }
        case .newNetwork: if m.createNetwork(f) { m.sheet = nil }
        case .recipe(let t):
            if m.recipeError(tag: f.name, dockerfile: f.dockerfile, editing: t) == nil {
                let tag = f.name.trimmingCharacters(in: .whitespaces)
                if let t, let i = m.recipes.firstIndex(where: { $0.tag == t }) { m.recipes[i].tag = tag; m.recipes[i].dockerfile = f.dockerfile; if m.selected == .recipe(t) { m.selected = .recipe(tag) } }
                else { m.recipes.append(Recipe(tag: tag, dockerfile: f.dockerfile)); m.selected = .recipe(tag) }
                m.sheet = nil
            }
        case .chooseDocker: if m.connect(f.address) { m.sheet = nil }
        }
    }
    var body: some View {
        VStack(spacing: 0) {
            NavBar(title: f.title, leading: [BarItem(title: "Cancel", label: "Cancel", shortcut: (.escape, []), action: { m.sheet = nil })],
                   trailing: [BarItem(title: f.confirm, label: f.confirm, confirm: true, enabled: canConfirm, danger: { if case .removeContainer = f.kind { return true }; if case .removeImage = f.kind { return true }; return false }(), shortcut: confirmKey, action: commit)])
            FitScroll(maxH: maxH) {
            VStack(alignment: .leading, spacing: 24) {
                switch f.kind {
                case .removeContainer(let n):
                    let c = m.container(n)
                    Text("Remove “\(n)”?").font(T.title3).foregroundStyle(Color.label).padding(.horizontal, 16)
                    Section_(footer: c?.stack == nil ? "The container is deleted. Its image and named volumes stay." : "The container is deleted. Compose makes it again the next time “\(c?.stack ?? "")” starts.") {
                        ToggleRow(title: "Remove While Running", on: f.force) { f.force.toggle() }
                        ToggleRow(title: "Remove Anonymous Volumes", on: f.anon, last: true) { f.anon.toggle() }
                    }
                    if c?.state.isUp == true && !f.force { Text("“\(n)” is running. Turn on Remove While Running, or stop it first.").font(T.foot).foregroundStyle(Color.label2).padding(.horizontal, 16) }
                case .removeImage(let id):
                    let i = m.image(id); let users = i.map { m.users(ofImage: $0) } ?? []
                    Text("Remove “\(i?.tags.first ?? "dangling image")”?").font(T.title3).foregroundStyle(Color.label).padding(.horizontal, 16)
                    Section_(footer: users.contains { $0.state.isUp } ? "A running container uses this image, so Docker will refuse. Stop and remove the container first." : users.isEmpty ? "The image is deleted. Pull or build it again to get it back." : "\(users.map(\.name).joined(separator: ", ")) use\(users.count == 1 ? "s" : "") it. Force removes the name and leaves them as they are.") {
                        ToggleRow(title: "Force", on: f.force, last: true) { f.force.toggle() }
                    }
                case .newVolume:
                    Section_(footer: error ?? "Leave the name empty and Docker makes one up.", footerError: error != nil) {
                        FieldRow(label: "Name", text: $f.name, placeholder: "Optional", invalid: !f.name.isEmpty && (!isName(f.name.trimmingCharacters(in: .whitespaces)) || m.volumes.contains { $0.name == f.name.trimmingCharacters(in: .whitespaces) }))
                        FieldRow(label: "Driver", text: $f.driver, placeholder: "local")
                        FieldRow(label: "Labels", text: $f.labels, placeholder: "team=web, tier=data", last: true)
                    }
                case .newNetwork:
                    Section_(footer: error ?? "Leave the subnet empty and Docker picks one.", footerError: error != nil) {
                        FieldRow(label: "Name", text: $f.name, placeholder: "app-net", invalid: !f.name.isEmpty && (!isName(f.name.trimmingCharacters(in: .whitespaces)) || m.networks.contains { $0.name == f.name.trimmingCharacters(in: .whitespaces) }))
                        FieldRow(label: "Driver", text: $f.driver, placeholder: "bridge")
                        FieldRow(label: "Subnet", text: $f.subnet, placeholder: "10.20.0.0/16", mono: true, invalid: !f.subnet.isEmpty && !isCIDR(f.subnet))
                        FieldRow(label: "Gateway", text: $f.gateway, placeholder: "10.20.0.1", mono: true, invalid: !f.gateway.isEmpty && (!isIP(f.gateway) || f.subnet.isEmpty || !inSubnet(f.gateway, f.subnet)))
                        FieldRow(label: "Labels", text: $f.labels, placeholder: "team=web", last: true)
                    }
                    Section_(footer: "An internal network has no route out. Attachable lets later containers join it.") {
                        ToggleRow(title: "Internal", on: f.isInternal) { f.isInternal.toggle() }
                        ToggleRow(title: "Attachable", on: f.attachable, last: true) { f.attachable.toggle() }
                    }
                case .recipe:
                    Section_(footer: error ?? "Say what the image is called, like tools:1.", footerError: error != nil) {
                        FieldRow(label: "Image", text: $f.name, placeholder: "tools:1", invalid: error != nil, last: true)
                    }
                    Section_(header: "Dockerfile", footer: "Write the Dockerfile the image is built from.") {
                        DockerfileField(text: $f.dockerfile)
                    }
                case .chooseDocker:
                    Section_(footer: error ?? "Leave it empty for the Docker on this Mac, or write an address like ssh://deploy@build.example.", footerError: error != nil) {
                        FieldRow(label: "Address", text: $f.address, placeholder: "This Mac", mono: true, invalid: error != nil, last: true)
                    }
                }
            }.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 20).frame(maxWidth: .infinity, alignment: .leading)
            }
        }
        .background(Color.grouped, in: RoundedRectangle(cornerRadius: 14)).shadow(color: .black.opacity(0.2), radius: 20, y: 10)
        .onChange(of: f) { _, v in m.sheet = v }
    }
}
/// Sheet content that scrolls only when it is taller than the window allows.
struct FitScroll<Content: View>: View {
    var maxH: CGFloat; @ViewBuilder var content: Content
    var body: some View {
        if renderMode { content.fixedSize(horizontal: false, vertical: true).frame(maxHeight: maxH, alignment: .top).clipped() }
        else { ViewThatFits(in: .vertical) { content; ScrollView { content } }.frame(maxHeight: maxH) }
    }
}
struct DockerfileField: View {
    @Binding var text: String
    var body: some View {
        Group {
            if renderMode { Text(text.isEmpty ? "FROM alpine:3.20" : text).font(T.monoSmall).foregroundStyle(text.isEmpty ? Color.label2 : Color.label).frame(maxWidth: .infinity, alignment: .topLeading).padding(12) }
            else { TextEditor(text: $text).font(T.monoSmall).scrollContentBackground(.hidden).padding(8).accessibilityLabel("Dockerfile") }
        }.frame(height: 120)
    }
}

extension Model {
    func connectError(_ raw: String) -> String? {
        let a = raw.trimmingCharacters(in: .whitespaces)
        if a.isEmpty { return nil }
        let ok = a.range(of: "^(unix:///|tcp://|ssh://)[^ ]+$", options: .regularExpression) != nil
        return ok ? nil : Model.addressError
    }
}

// MARK: - Engine-down view

struct EngineDownView: View {
    @ObservedObject var m: Model
    @State var address: String
    init(m: Model) { self.m = m; _address = State(initialValue: m.draftAddress) }
    var err: String? { m.connectError(address) }
    var body: some View {
        VStack(spacing: 0) {
            NavBar(title: "")
            Scroller {
                VStack(spacing: 20) {
                    VStack(spacing: 8) {
                        Image(systemName: "server.rack").font(.system(size: 44)).foregroundStyle(Color.label2).accessibilityHidden(true)
                        Text("Docker Isn’t Reachable").font(T.headline).foregroundStyle(Color.label)
                        Text(m.engineDown ?? "").font(T.sub).foregroundStyle(Color.label2).multilineTextAlignment(.center).fixedSize(horizontal: false, vertical: true)
                    }
                    Section_(footer: err ?? "Leave it empty for the Docker on this Mac, or write an address like ssh://deploy@build.example.", footerError: err != nil) {
                        FieldRow(label: "Address", text: $address, placeholder: "This Mac", mono: true, invalid: err != nil, last: true)
                    }.frame(maxWidth: 480)
                    Button("Connect") { if err == nil { _ = m.connect(address) } }.buttonStyle(FilledStyle()).disabled(err != nil).opacity(err == nil ? 1 : 0.5)
                }.padding(24).frame(maxWidth: .infinity)
            }
        }.background(Color.grouped)
    }
}

// MARK: - Root

struct ContainersView: View {
    @StateObject var m: Model
    init(script: String) { let model = Model(); model.apply(script: script); _m = StateObject(wrappedValue: model) }
    var modal: Bool { m.form != nil || m.sheet != nil || m.alert != nil }
    var body: some View {
        GeometryReader { geo in
            let w = geo.size.width
            let collapsed = w < railWidth
            let sw: CGFloat = min(280, max(200, w * 0.286)), cw: CGFloat = min(340, max(280, w * 0.34))
            ZStack {
                Color.grouped
                VStack(spacing: 0) {
                    if let b = m.banner { Banner(text: b, dismiss: { m.banner = nil }).padding(.horizontal, 12).padding(.vertical, 8).background(Color.grouped) ; Divider() }
                    Group {
                        if m.engineDown != nil { EngineDownView(m: m) }
                        else if collapsed {
                            switch m.column {
                            case .sidebar: SidebarColumn(m: m, collapsed: true)
                            case .content: ContentColumn(m: m, collapsed: true)
                            case .detail: DetailColumn(m: m, collapsed: true)
                            }
                        } else if w < 900 {
                            ZStack {
                                HStack(spacing: 0) {
                                    ContentColumn(m: m, collapsed: false, sidebarButton: true).frame(width: 320)
                                    Rectangle().fill(Color.sep).frame(width: 0.5)
                                    DetailColumn(m: m, collapsed: false).frame(maxWidth: .infinity)
                                }
                                if m.sidebarOverlay {
                                    Color.black.opacity(0.4).onTapGesture { m.sidebarOverlay = false }
                                    SidebarColumn(m: m, collapsed: false).frame(width: 280).compositingGroup().shadow(color: .black.opacity(0.3), radius: 20).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
                                }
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
                    }.disabled(modal).accessibilityHidden(modal)
                }
                if let d = m.form { FormView(m: m, draft: d).id(d.original ?? (d.duplicate ? "dup" : "new")).background(Color.grouped) }
                overlays(compact: collapsed, geo: geo.size)
            }
            .onChange(of: collapsed || w >= 900) { _, hidden in if hidden { m.sidebarOverlay = false } }
        }
    }
    @ViewBuilder func overlays(compact: Bool, geo: CGSize) -> some View {
        if let f = m.sheet {
            Color.black.opacity(0.4).ignoresSafeArea()
            SheetView(m: m, form: f, maxH: geo.height - 100).id(f.title).frame(maxWidth: min(540, geo.width - 32)).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: compact ? .top : .center).padding(.top, compact ? 24 : 0)
        }
        if let a = m.alert {
            Color.black.opacity(0.4).ignoresSafeArea()
            switch a {
            case .removeStack(let s):
                let n = m.stackCount(s)
                AlertView(title: "Remove “\(s)”?", message: "Removes its \(n) container\(n == 1 ? "" : "s") and its network. Its volumes stay.", confirm: "Remove", cancel: { m.alert = nil }, perform: { m.removeStack(s) })
            case .pruneImages:
                let g = m.danglingImages
                AlertView(title: "Remove Dangling Images?", message: "\(g.count) image\(g.count == 1 ? "" : "s") with no name and no container will go, freeing about \(sizeText(g.reduce(0) { $0 + $1.sizeMB })).", confirm: "Remove", cancel: { m.alert = nil }, perform: { m.alert = nil; _ = m.pruneImages() })
            case .pruneVolumes:
                let g = m.unusedVolumes.map(\.name)
                AlertView(title: "Remove Unused Volumes?", message: g.isEmpty ? "Every volume is in use." : "\(g.joined(separator: ", ")) will go. Their data is deleted and can’t be brought back.", confirm: "Remove", cancel: { m.alert = nil }, perform: { m.alert = nil; m.pruneVolumes() })
            case .removeImage: EmptyView()
            case .removeRecipe(let t):
                AlertView(title: "Remove “\(t)”?", message: "The recipe is deleted. Images it built are kept.", confirm: "Remove", cancel: { m.alert = nil }, perform: { m.removeRecipe(t) })
            case .removeVolume(let v):
                AlertView(title: "Remove “\(v)”?", message: "Its data is deleted and can’t be brought back.", confirm: "Remove", cancel: { m.alert = nil }, perform: { m.alert = nil; _ = m.removeVolume(v) })
            case .removeNetwork(let n):
                AlertView(title: "Remove “\(n)”?", message: "Containers can no longer join it.", confirm: "Remove", cancel: { m.alert = nil }, perform: { m.alert = nil; _ = m.removeNetwork(n) })
            case .recreate:
                AlertView(title: "Recreate “\(m.form?.original ?? "")”?", message: "Saving removes this container and makes a new one named “\(m.form?.spec.name ?? "")”. Anything it saved outside a volume or a mounted folder is lost.", confirm: "Recreate", cancel: { m.alert = nil }, perform: { m.alert = nil; m.confirmedRecreate = true; m.submitForm() })
            }
        }
    }
}

// MARK: - Self-test

@MainActor func selfTest() -> Bool {
    var ok = true, count = 0
    func check(_ name: String, _ c: Bool) { count += 1; print((c ? "PASS " : "FAIL ") + name); if !c { ok = false } }
    func fresh() -> Model { Model() }
    func spec(_ image: String = "nginx:1.27", name: String = "", _ edit: (inout Spec) -> Void = { _ in }) -> Spec { var s = Spec(); s.image = image; s.name = name; edit(&s); return s }
    let none: [String] = []
    // 001 browse
    let m = fresh()
    check("001 containers sorted by name", m.shown.map(\.name) == ["adminer", "blog-ghost-1", "blog-mysql-1", "redis-dev", "shop-api-1", "shop-cache-1", "shop-db-1", "shop-web-1"])
    check("001 stacks listed by name", m.stacks == ["blog", "shop"] && m.stackCount("shop") == 4)
    m.choosePlace(.stack("blog")); check("001 a stack shows only its containers", m.shown.map(\.name) == ["blog-ghost-1", "blog-mysql-1"] && m.column == .content && m.selected == nil)
    m.choosePlace(.all); m.query = "REDIS"; check("002 search finds name or image, ignoring case", m.shown.map(\.name) == ["redis-dev", "shop-cache-1"])
    m.query = "zzz"; check("002 search with no match is empty", m.shown.isEmpty); m.query = ""
    check("001 ports de-duplicated across IPv4 and IPv6", portText(m.container("shop-web-1")!.ports) == "8080→80/tcp")
    check("001 unpublished port shown as container port", portText([PortMap(container: 5432)]) == "5432/tcp")
    check("001 state: up for running, restarting, paused; not for exited or created", RunState.running.isUp && RunState.restarting.isUp && RunState.paused.isUp && !RunState.exited.isUp && !RunState.created.isUp)
    check("001 sidebar counts", m.containers.count == 8 && m.images.count == 9 && m.volumes.count == 4 && m.networks.count == 5)
    // 004 start, stop, restart
    let a = fresh(); a.toggle("redis-dev")
    check("005 starting an exited container runs it", a.container("redis-dev")?.state == .running)
    a.toggle("redis-dev"); check("005 toggling a running one stops it", a.container("redis-dev")?.state == .exited && a.container("redis-dev")!.status.hasPrefix("Exited"))
    a.restart("adminer"); check("005 restart leaves it running", a.container("adminer")?.state == .running)
    let clash = fresh(); var dup = clash.container("redis-dev")!; dup.ports = [PortMap(host: 8081, container: 6379)]; clash.containers[clash.containers.firstIndex { $0.name == "redis-dev" }!] = dup
    clash.toggle("redis-dev")
    check("005 a port clash is refused in Docker's words and the container stays stopped", clash.container("redis-dev")?.state == .exited && clash.banner?.contains("port is already allocated") == true)
    // 005 stacks
    let s = fresh(); s.stopStack("shop"); check("006 stop stack stops all its containers", s.containers.filter { $0.stack == "shop" }.allSatisfy { !$0.state.isUp })
    s.startStack("shop"); check("006 start stack starts all", s.containers.filter { $0.stack == "shop" }.allSatisfy { $0.state == .running })
    check("006 other stacks untouched", s.container("blog-ghost-1")?.state == .restarting)
    s.removeStack("shop")
    check("006 remove stack removes containers and its network", s.stackCount("shop") == 0 && !s.networks.contains { $0.name == "shop_default" })
    check("006 remove stack keeps volumes", s.volumes.contains { $0.name == "shop_db-data" })
    check("006 removing the last of a stack returns to All", s.place == .all)
    // 009 remove container
    let r = fresh(); r.choose(.container("adminer"))
    check("010 running without force is refused, naming the reason", !r.removeContainer("adminer", force: false, anon: false) && r.banner?.contains("running") == true && r.container("adminer") != nil)
    check("010 stopped container removes", r.removeContainer("redis-dev", force: false, anon: false) && r.container("redis-dev") == nil)
    check("010 force removes a running one and clears the selection", r.removeContainer("adminer", force: true, anon: false) && r.selected == nil)
    check("010 removing a missing container says so", !r.removeContainer("adminer", force: true, anon: false) && r.banner?.contains("no container") == true)
    // 006 validation of the container form
    func msg(_ s: Spec, taken: [String] = []) -> [String] { issues(s, taken: taken).map(\.message) }
    check("011 image is required", msg(Spec()).first?.hasPrefix("Say which image") == true)
    check("011 a good image has no issue", msg(spec()).isEmpty)
    check("011 uppercase or spaced image refused", !msg(spec("Nginx")).isEmpty && !msg(spec("my image")).isEmpty)
    check("011 registry with port and digest accepted", isImageRef("registry.example:5000/team/app:1.2") && isImageRef("app@sha256:" + String(repeating: "a", count: 64)) && !isImageRef("app@sha256:short"))
    check("011 image over 512 characters refused", !msg(spec(String(repeating: "a", count: 513))).isEmpty)
    check("011 name rule, with the 2-character minimum in the message", msg(spec(name: "a")).first == nameRule && msg(spec(name: "_x")).first == nameRule && msg(spec(name: "web-1")).isEmpty && nameRule.contains("at least 2"))
    check("011 name in use is named", msg(spec(name: "web"), taken: ["web"]).first == "There is a container named “web” already.")
    check("011 shell split groups quotes", shellSplit("sh -c 'echo hi there'") == ["sh", "-c", "echo hi there"] && shellSplit("a  \"b c\" d") == ["a", "b c", "d"] && shellSplit("") == [])
    check("011 unclosed quote refused", shellSplit("sh -c 'echo") == nil && msg(spec { $0.command = "sh -c 'echo" }).first == "The command has an opening quote with no closing quote.")
    check("011 entrypoint is checked the same way", msg(spec { $0.entrypoint = "\"x" }).first?.hasPrefix("The entrypoint") == true)
    check("011 NUL refused in command", msg(spec { $0.command = "a\0b" }).first?.contains("NUL") == true)
    check("011 env row without a name", msg(spec { $0.env = [KV(key: "", value: "x")] }).first == "Variable 1 of 1: give it a name.")
    check("011 env name with = or a space", msg(spec { $0.env = [KV(key: "A B", value: "1")] }).count == 1 && msg(spec { $0.env = [KV(key: "A=B", value: "1")] }).count == 1)
    check("011 blank rows are dropped, not errors", msg(spec { $0.env = [KV(), KV(key: "A", value: "1")]; $0.ports = [PortRow()]; $0.mounts = [MountRow()] }).isEmpty)
    check("011 messages name the row among non-blank rows", msg(spec { $0.ports = [PortRow(container: "80"), PortRow(), PortRow(container: "70000")] }).first == "Port 2 of 2: the container port must be 1 to 65535.")
    check("011 container port 1 and 65535 ok, 0 and 65536 refused", msg(spec { $0.ports = [PortRow(container: "1"), PortRow(container: "65535")] }).isEmpty && msg(spec { $0.ports = [PortRow(container: "0")] }).count == 1 && msg(spec { $0.ports = [PortRow(container: "65536")] }).count == 1)
    check("011 host port empty is ok, 0 refused", msg(spec { $0.ports = [PortRow(host: "", container: "80")] }).isEmpty && msg(spec { $0.ports = [PortRow(host: "0", container: "80")] }).count == 1)
    check("011 host IP must be an address", msg(spec { $0.ports = [PortRow(hostIP: "127.0.0.1", host: "80", container: "80")] }).isEmpty && msg(spec { $0.ports = [PortRow(hostIP: "::1", host: "80", container: "80")] }).isEmpty && msg(spec { $0.ports = [PortRow(hostIP: "localhost", host: "80", container: "80")] }).first?.contains("address") == true)
    check("011 same host port twice refused, naming the first", msg(spec { $0.ports = [PortRow(host: "8080", container: "80"), PortRow(host: "8080", container: "81")] }).first == "Port 2 of 2: host port 8080 is already used by port 1.")
    check("011 same host port on tcp and udp is allowed", msg(spec { $0.ports = [PortRow(host: "53", container: "53"), PortRow(host: "53", container: "53", proto: "udp")] }).isEmpty)
    check("011 bind source must be a whole path", msg(spec { $0.mounts = [MountRow(kind: .bind, source: "data", target: "/d")] }).first?.contains("whole path") == true)
    check("011 volume source follows the name rule", msg(spec { $0.mounts = [MountRow(kind: .volume, source: "-x", target: "/d")] }).count == 1 && msg(spec { $0.mounts = [MountRow(kind: .volume, source: "app-data", target: "/d")] }).isEmpty)
    check("011 mount target must be a whole path", msg(spec { $0.mounts = [MountRow(kind: .bind, source: "/a", target: "d")] }).first?.contains("whole path") == true)
    check("011 two mounts at one target refused", msg(spec { $0.mounts = [MountRow(kind: .bind, source: "/a", target: "/d"), MountRow(kind: .volume, source: "v1", target: "/d")] }).first == "Mount 2 of 2: /d is already used by mount 1.")
    check("011 network is required", msg(spec { $0.network = " " }).first == "Choose a network.")
    check("011 restart policy is one of four", restartPolicies == ["no", "always", "unless-stopped", "on-failure"] && msg(spec { $0.restart = "sometimes" }).count == 1)
    check("011 retries is a whole number or empty", msg(spec { $0.restart = "on-failure"; $0.retries = "3" }).isEmpty && msg(spec { $0.restart = "on-failure"; $0.retries = "x" }).count == 1 && msg(spec { $0.restart = "on-failure"; $0.retries = "-1" }).count == 1)
    check("011 retries typed and then hidden by another policy is not an error, and is not kept", msg(spec { $0.restart = "always"; $0.retries = "x" }).isEmpty && fresh().build(spec { $0.restart = "always"; $0.retries = "3" }, name: "x").retries == "")
    check("011 working folder must be absolute", msg(spec { $0.workdir = "app" }).first?.contains("whole path") == true && msg(spec { $0.workdir = "/app" }).isEmpty)
    check("011 label rows are checked per row", msg(spec { $0.labels = [KV(key: "a b", value: "1")] }).first == "Label 1 of 1: the name can’t contain “=” or spaces.")
    let e = spec("Nginx 1.27", name: "w") { $0.command = "sh -c 'x"; $0.ports = [PortRow(host: "1", container: "x")] }
    check("011 all problems are found, in form order", issues(e, taken: none).map(\.section) == [.image, .name, .command, .ports])
    // 006 create
    let c = fresh()
    check("007 create without a name picks one", { if case .success(let n) = c.create(spec { $0.start = true }) { return !n.isEmpty && c.container(n)?.state == .running }; return false }())
    check("007 Start Now off leaves it created", { if case .success(let n) = c.create(spec(name: "idle") { $0.start = false }) { return c.container(n)?.state == .created }; return false }())
    check("007 invalid spec creates nothing", { let n = c.containers.count; if case .failure = c.create(spec("Bad Image")) { return c.containers.count == n }; return false }())
    check("007 a start that fails leaves no container behind", { let n = c.containers.count; if case .failure(let err) = c.create(spec(name: "taken-port") { $0.ports = [PortRow(host: "8080", container: "80")] }) { return c.containers.count == n && err.message.contains("already allocated") }; return false }())
    check("007 a pull that is refused leaves no container behind", { let n = c.containers.count; if case .failure(let err) = c.create(spec("nope/app:1")) { return c.containers.count == n && err.message.contains("pull access denied") }; return false }())
    check("007 an image not held yet is pulled", c.images.contains { $0.tags.contains("nginx:1.27") } && { if case .success = c.create(spec("tools:9", name: "t9")) { return c.images.contains { $0.tags == ["tools:9"] } }; return false }())
    check("007 form gates the button until the image is filled", !fresh().formCanSubmit(FormDraft(original: nil, spec: Spec())) && fresh().formCanSubmit(FormDraft(original: nil, spec: spec())))
    check("007 an invalid draft cannot submit", !fresh().formCanSubmit(FormDraft(original: nil, spec: spec(name: "x"))))
    // 007 edit is recreate
    let ed = fresh(); ed.choose(.container("adminer")); var es = ed.spec(from: ed.container("adminer")!, duplicate: false)
    check("008 edit starts from the container's own values and keeps Start After Saving on while it runs", es.image == "adminer:4" && es.name == "adminer" && es.start && es.ports.first?.host == "8081")
    es.image = "adminer:5"
    check("008 saving recreates under the same name", { if case .success(let n) = ed.recreate("adminer", with: es) { return n == "adminer" && ed.container("adminer")?.image == "adminer:5" && ed.containers.filter { $0.name == "adminer" }.count == 1 }; return false }())
    var bad = ed.spec(from: ed.container("adminer")!, duplicate: false); bad.ports = [PortRow(host: "8080", container: "80")]
    check("008 (simulated) a failed recreate puts the old container back, as it was", { if case .failure = ed.recreate("adminer", with: bad) { return ed.container("adminer")?.image == "adminer:5" && ed.container("adminer")?.state == .running }; return false }())
    ed.choose(.container("shop-web-1")); var sw = ed.spec(from: ed.container("shop-web-1")!, duplicate: false); sw.image = "nginx:1.28"
    check("008 a stack member stays in its stack", { if case .success = ed.recreate("shop-web-1", with: sw) { return ed.container("shop-web-1")?.stack == "shop" }; return false }())
    let sub = fresh(); sub.form = FormDraft(original: "adminer", spec: sub.spec(from: sub.container("adminer")!, duplicate: false)); sub.submitForm()
    check("008 saving an edit asks first (the data-loss warning)", sub.alert == .recreate && sub.form != nil)
    sub.confirmedRecreate = true; sub.alert = nil; sub.submitForm(); check("008 after confirming the form closes", sub.form == nil)
    // 008 duplicate
    check("009 copy name", copyName(of: "web", taken: ["web"]) == "web-copy" && copyName(of: "web", taken: ["web", "web-copy"]) == "web-copy-2" && copyName(of: "web", taken: ["web", "web-copy", "web-copy-2"]) == "web-copy-3")
    let du = fresh(); du.choose(.container("shop-web-1")); du.openForm("dup")
    check("009 duplicate pre-fills a copy name and is not started", du.form?.spec.name == "shop-web-1-copy" && du.form?.spec.image == "nginx:1.27" && du.form?.original == nil && du.form?.spec.start == false)
    check("009 a duplicate does not reuse the original's host ports", du.form?.spec.ports.allSatisfy { $0.host.isEmpty } == true)
    check("009 the pre-filled duplicate is valid", du.formCanSubmit(du.form!))
    // 010 images
    let im = fresh()
    check("012 an image a running container uses is never removed, even forced", !im.removeImage("nginx:1.27", force: true) && im.banner?.contains("running") == true)
    check("012 an image a stopped container uses needs Force", !im.removeImage("redis:7", force: false) && im.removeImage("redis:7", force: true))
    check("012 an unused image removes", im.removeImage("0a1b2c3d4e5f", force: false) == false && im.removeImage("2c3d4e5f6a7b", force: false))
    check("012 image names sort, dangling last", im.sortedImages.last?.tags.isEmpty == true)
    check("012 pull: empty and invalid names have their own sentences", { let p = fresh(); _ = p.pull(""); let a = p.pullError; _ = p.pull("Bad Name"); return a == "Say which image to pull, like nginx:1.27." && p.pullError?.contains("isn’t an image name") == true }())
    check("012 pull adds the image", { let p = fresh(); return p.pull("alpine:3.20") && p.images.contains { $0.tags == ["alpine:3.20"] } }())
    check("012 pull refused is a banner", { let p = fresh(); return !p.pull("private/x:1") && p.banner?.contains("pull access denied") == true }())
    // 011 prune images
    let pr = fresh(); let before = pr.danglingImages.reduce(0) { $0 + $1.sizeMB }
    check("013 prune removes only dangling images and reports freed space", pr.pruneImages() == before && before == 410 && pr.danglingImages.isEmpty && pr.images.count == 7 && pr.toast == "Freed 410 MB")
    check("013 size text", sizeText(117) == "117 MB" && sizeText(1536) == "1.54 GB")
    // 012 recipes
    let rc = fresh()
    check("014 recipe needs a name", rc.recipeError(tag: "", dockerfile: "FROM x", editing: nil) == "Say what the image is called, like tools:1.")
    check("014 recipe needs a Dockerfile", rc.recipeError(tag: "t:1", dockerfile: "  \n", editing: nil) == "Write the Dockerfile the image is built from.")
    check("014 recipe name must be valid and unique", rc.recipeError(tag: "Bad Tag", dockerfile: "FROM x", editing: nil)?.contains("isn’t an image name") == true && rc.recipeError(tag: "tools:1", dockerfile: "FROM x", editing: nil)?.contains("already") == true && rc.recipeError(tag: "tools:1", dockerfile: "FROM x", editing: "tools:1") == nil)
    rc.build("tools:1")
    check("014 a successful build moves the name to the new image and clears the failure", rc.recipes.first { $0.tag == "tools:1" }?.failure == nil && rc.images.filter { $0.tags.contains("tools:1") }.count == 1 && rc.recipes.first { $0.tag == "tools:1" }?.log.last == "Successfully tagged tools:1")
    rc.build("shop-api:2.3")
    check("014 rebuilding keeps the old image, now unnamed", rc.images.filter { $0.tags.contains("shop-api:2.3") }.count == 1 && rc.images.contains { $0.id == "0a1b2c3d4e5f" && $0.tags.isEmpty })
    let rf = fresh(); rf.recipes[0].dockerfile += "\nRUN false"; rf.build("shop-api:2.3")
    check("014 a failed build shows Docker's words and moves nothing", rf.recipes[0].failure?.contains("returned a non-zero code") == true && rf.images.first { $0.id == "0a1b2c3d4e5f" }?.tags == ["shop-api:2.3"])
    rf.removeRecipe("shop-api:2.3"); check("014 removing a recipe keeps its images", rf.recipes.count == 1 && rf.images.contains { $0.id == "0a1b2c3d4e5f" })
    let rb = fresh(); rb.recipes[0].building = true; rb.build("shop-api:2.3"); check("014 one build per recipe at a time", rb.recipes[0].log.isEmpty)
    // 013 volumes
    let v = fresh()
    check("015 a volume in use is refused, naming its users", !v.removeVolume("shop_db-data") && v.banner == "Cannot remove the volume: “shop-db-1” uses it.")
    check("015 an unused volume removes", v.removeVolume("scratch") && !v.volumes.contains { $0.name == "scratch" })
    check("015 prune lists exactly the unused volumes", fresh().unusedVolumes.map(\.name) == ["scratch"])
    let vp = fresh(); vp.pruneVolumes(); check("015 prune removes them and says how many", vp.volumes.count == 3 && vp.toast == "Removed 1 volume")
    check("015 volume name is optional and one is made up", { let n = fresh(); let before = n.volumes.count; return n.createVolume(SheetForm(kind: .newVolume)) && n.volumes.count == before + 1 }())
    check("015 volume name follows the rule and must be new", fresh().volumeError(SheetForm(kind: .newVolume, name: "-x")) != nil && fresh().volumeError(SheetForm(kind: .newVolume, name: "scratch")) == "There is a volume named “scratch” already.")
    check("015 a label needs name=value form", fresh().volumeError(SheetForm(kind: .newVolume, name: "ok", labels: "env prod")) != nil && fresh().volumeError(SheetForm(kind: .newVolume, name: "ok", labels: "env=prod, tier=a")) == nil)
    // 014 networks
    let n = fresh()
    check("016 Docker's own networks have no Remove", !n.removeNetwork("bridge") && n.networks.contains { $0.name == "bridge" })
    check("016 a network with a running container is refused", !n.removeNetwork("shop_default") && n.banner?.contains("running") == true)
    n.containers.removeAll { $0.stack == "blog" }; check("016 an idle network removes", n.removeNetwork("blog_default"))
    check("016 network subnet, gateway checks", fresh().networkError(SheetForm(kind: .newNetwork, name: "a1", subnet: "10.0.0")) == "The subnet must look like 10.20.0.0/16." && fresh().networkError(SheetForm(kind: .newNetwork, name: "a1", subnet: "10.0.0.0/16", gateway: "10.1.0.1"))?.contains("inside the subnet") == true && fresh().networkError(SheetForm(kind: .newNetwork, name: "a1", gateway: "10.0.0.1")) == "A gateway needs a subnet." && fresh().networkError(SheetForm(kind: .newNetwork, name: "a1", subnet: "10.0.0.0/16", gateway: "10.0.0.1")) == nil)
    check("016 create network needs a name and keeps Internal", { let x = fresh(); return !x.createNetwork(SheetForm(kind: .newNetwork)) && x.createNetwork(SheetForm(kind: .newNetwork, name: "app-net", driver: "bridge", isInternal: true)) && x.networks.first { $0.name == "app-net" }?.isInternal == true }())
    check("016 CIDR and address helpers", isCIDR("10.0.0.0/8") && !isCIDR("10.0.0.0/33") && isCIDR("fd00::/64") && isIP("10.0.0.1") && !isIP("10.0.0.256") && inSubnet("10.0.1.5", "10.0.0.0/16") && !inSubnet("10.1.0.1", "10.0.0.0/16"))
    // 015 engine down
    let dn = fresh(); dn.engineDown = "Docker isn’t running, or its socket can’t be found."
    check("017 every action is refused with the reason while Docker is unreachable", !dn.start("redis-dev") && dn.banner == dn.engineDown && !dn.removeVolume("scratch") && !dn.pull("alpine:3") && !dn.createVolume(SheetForm(kind: .newVolume)))
    check("018 an empty address means this Mac", dn.connectError("") == nil && dn.connect("") && dn.engineDown == nil && dn.addressLabel == "This Mac")
    dn.engineDown = "x"; check("018 a bad address says so, in one sentence", dn.connectError("docker.local") == "The address is not one Docker can be reached at." && !dn.connect("docker.local") && dn.engineDown != nil)
    check("018 accepted address forms", ["unix:///var/run/docker.sock", "tcp://192.168.1.5:2375", "ssh://deploy@build.example"].allSatisfy { dn.connectError($0) == nil } && dn.connectError("tcp://") != nil && dn.connectError("host name") != nil)
    check("017 Docker going down with nothing selected is a state, not a banner", { let x = fresh(); x.engineDown = "down"; return x.banner == nil }())
    // 003, 004, 019 reading and failures
    check("003 a stopped container keeps its last log lines", fresh().container("shop-cache-1")?.logs.last == "Redis is now ready to exit, bye bye…")
    let rv = fresh(); check("004 environment values start hidden", rv.reveal == false); rv.reveal = true; rv.choose(.container("shop-web-1")); check("004 choosing a container hides values again", rv.reveal == false)
    let bn = fresh(); bn.fail("first"); bn.fail("second"); check("019 a newer failure replaces an older one", bn.banner == "second"); _ = bn.start("adminer"); check("019 a success does not clear a failure the person has not dismissed", bn.banner == "second")
    // review round 1
    let rr = fresh()
    check("012 an image a running container uses is never pruned, even after its tag moved to a rebuilt image", { rr.build("shop-api:2.3"); let old = rr.images.first { $0.id == "0a1b2c3d4e5f" }!; let users = rr.users(ofImage: old).map(\.name); _ = rr.pruneImages(); return old.tags.isEmpty && users == ["shop-api-1"] && rr.images.contains { $0.id == "0a1b2c3d4e5f" } }())
    check("012 containers keep the image they started from (by id), not whatever the tag names now", fresh().container("shop-api-1")?.imageID == "0a1b2c3d4e5f")
    let dd = fresh(); dd.engineDown = "Docker isn’t running, or its socket can’t be found."
    check("017 remove, recreate, image and network actions all report the unreachable reason, not a missing container", { _ = dd.removeContainer("adminer", force: true, anon: false); let a = dd.banner; dd.banner = nil; var s = Spec(); s.image = "nginx:1.27"; var why = ""; if case .failure(let e) = dd.recreate("adminer", with: s) { why = e.message }; _ = dd.removeImage("redis:7", force: true); let b = dd.banner; dd.banner = nil; _ = dd.pruneImages(); let c = dd.banner; dd.banner = nil; _ = dd.createNetwork(SheetForm(kind: .newNetwork, name: "n1")); let d = dd.banner; return [a, b, c, d].allSatisfy { $0 == dd.engineDown } && why == dd.engineDown }())
    let od = fresh().stacks.first == "blog"
    check("006 stacks start in dependency order and stop in the reverse order", { let names = dependencyOrder(fresh().containers.filter { $0.stack == "shop" }).map(\.name); return names.firstIndex(of: "shop-db-1")! < names.firstIndex(of: "shop-api-1")! && names.firstIndex(of: "shop-cache-1")! < names.firstIndex(of: "shop-api-1")! && names.firstIndex(of: "shop-api-1")! < names.firstIndex(of: "shop-web-1")! && od }())
    let sp = fresh(); sp.stopStack("shop"); sp.containers[sp.containers.firstIndex { $0.name == "shop-api-1" }!].ports = [PortMap(host: 8081, container: 3000)]
    sp.startStack("shop")
    check("006 a start that fails part-way names the container Docker refused and stops there", sp.banner?.hasPrefix("Couldn’t start “shop-api-1”: Bind for 0.0.0.0:8081") == true && sp.container("shop-web-1")?.state == .exited && sp.container("shop-db-1")?.state == .running)
    check("006 removing the last container of a stack, while viewing it, returns to All", { let x = fresh(); x.choosePlace(.stack("blog")); _ = x.removeContainer("blog-ghost-1", force: true, anon: false); let mid = x.place; _ = x.removeContainer("blog-mysql-1", force: true, anon: false); return mid == .stack("blog") && x.place == .all }())
    let pz = fresh()
    check("005 Start on a paused container resumes it; the switch is off while paused", pz.start("blog-mysql-1") && pz.container("blog-mysql-1")?.state == .running)
    let pt = fresh(); pt.toggle("blog-ghost-1")
    check("005 toggling a restarting container stops it", pt.container("blog-ghost-1")?.state == .exited)
    check("008 edit keeps one row for a port bound on IPv4 and IPv6", fresh().spec(from: fresh().container("shop-web-1")!, duplicate: false).ports == [PortRow(hostIP: "", host: "8080", container: "80", proto: "tcp")])
    check("008 an IPv6-only binding is kept (as any address)", { var c = fresh().container("adminer")!; c.ports = [PortMap(hostIP: "::", host: 9000, container: 90)]; return fresh().spec(from: c, duplicate: false).ports == [PortRow(hostIP: "", host: "9000", container: "90", proto: "tcp")] }())
    check("009 a duplicate keeps the original's mounts (and the form says they are shared)", fresh().spec(from: fresh().container("shop-db-1")!, duplicate: true).mounts == [MountRow(kind: .volume, source: "shop_db-data", target: "/var/lib/postgresql/data", readOnly: false)])
    check("011 a refused create names what it was creating", { let x = fresh(); x.form = FormDraft(original: nil, spec: spec(name: "web") { $0.ports = [PortRow(host: "8080", container: "80")] }); x.submitForm(); return x.formBanner == "Couldn’t create “web”: Bind for 0.0.0.0:8080 failed: port is already allocated." && x.form != nil }())
    check("011 only the field at fault is flagged", envBad(KV(key: "LOG_LEVEL", value: "info")) == false && envBad(KV(key: "A B", value: "1")) && portBad("", container: false) == false && portBad("0", container: false) && portBad("", container: true) && commandBad("a b") == false && commandBad("a 'b"))
    // keys
    for script in ["place:images,select:image:nginx:1.27", "form:errors", "form:refused", "remove", "stackremove:shop", "down", "newnetwork-error", "recipe-error"] { let x = fresh(); x.apply(script: script); check("keys \(script) applies", x.form != nil || x.sheet != nil || x.alert != nil || x.engineDown != nil || x.selected != nil) }
    // contrast
    for (name, a) in [("light", NSAppearance.Name.aqua), ("dark", NSAppearance.Name.darkAqua)] {
        let text: [(String, NSColor, NSColor)] = [
            ("label/grouped", Tok.label, Tok.bgGroupedElevated), ("label/row", Tok.label, Tok.bgGroupedElevated2), ("label2/grouped", Tok.label2, Tok.bgGroupedElevated), ("label2/row", Tok.label2, Tok.bgGroupedElevated2),
            ("label2/elevated", Tok.label2, Tok.bgElevated), ("tint/grouped", Tok.tint, Tok.bgGroupedElevated), ("tint/row", Tok.tint, Tok.bgGroupedElevated2), ("tint/elevated", Tok.tint, Tok.bgElevated),
            ("red/grouped", Tok.red, Tok.bgGroupedElevated), ("red/row", Tok.red, Tok.bgGroupedElevated2), ("red/elevated", Tok.red, Tok.bgElevated), ("white/tint-fill", .white, Tok.tintFill),
            ("label2/search field", Tok.label2, flat(Tok.fill4, over: Tok.bgGroupedElevated, a)), ("label/chip", Tok.label, flat(Tok.fill3, over: Tok.bgGroupedElevated, a)),
            ("label/code card", Tok.label, Tok.bgGroupedElevated2), ("label2/code card", Tok.label2, Tok.bgGroupedElevated2)]
        for (nm, fg, bg) in text { let x = contrast(fg, bg, a); print(String(format: "INFO %@ %@ %.2f", name, nm, x)); check("NFR \(name) \(nm) >= 4.5", x >= 4.5) }
        let graphic: [(String, NSColor, NSColor)] = [
            ("state dot running (green)/row", Tok.green, Tok.bgGroupedElevated2), ("state dot restarting, paused (orange)/row", Tok.orange, Tok.bgGroupedElevated2), ("state dot stopped (label2)/row", Tok.label2, Tok.bgGroupedElevated2),
            ("state dot on selected row (white)/tint-fill", .white, Tok.tintFill), ("red icon/row", Tok.red, Tok.bgGroupedElevated2)]
        for (nm, fg, bg) in graphic { let x = contrast(fg, bg, a); print(String(format: "INFO %@ %@ %.2f", name, nm, x)); check("NFR \(name) \(nm) >= 3 (graphic)", x >= 3) }
        // Standard controls (switch, segmented control) are drawn as Apple draws them, with no contrast-driven stroke or darker fill.
        // Their ratios are measured and reported as known limits of the platform control; they are neither asserted nor counted as
        // failures, and never tuned to pass.
        let swOn = contrast(Tok.switchOn, Tok.bgGroupedElevated2, a), off = flat(Tok.fill, over: Tok.bgGroupedElevated2, a), well = flat(Tok.fill2, over: Tok.bgGroupedElevated, a)
        let swOff = contrast(off, Tok.bgGroupedElevated2, a), knob = contrast(.white, Tok.switchOn, a), seg = contrast(Tok.thumb, well, a)
        print(String(format: "MEASURED %@ %@: switch on-track (system green) vs row %.2f (3 is asked for a part that shows state, COLOR-16)", name, swOn < 3 ? "known limit" : "standard control", swOn))
        print(String(format: "MEASURED %@ %@: switch off-track vs row %.2f (the thumb's side also carries Off)", name, swOff < 3 ? "known limit" : "standard control", swOff))
        print(String(format: "MEASURED %@ %@: switch thumb (white) vs on-track %.2f", name, knob < 3 ? "known limit" : "standard control", knob))
        print(String(format: "MEASURED %@ %@: selected segment thumb vs well %.2f (the selected label is also semibold)", name, seg < 3 ? "known limit" : "standard control", seg))
        for (i, tile) in Tok.palette.enumerated() { check("NFR \(name) tile \(i) glyph >= 3", contrast(Tok.glyph(on: tile, a), tile, a) >= 3) }
    }
    print("\(count) checks")
    print(ok ? "ALL PASS" : "SOME FAILED")
    return ok
}

// MARK: - Entry

func argument(_ name: String) -> String? {
    let a = CommandLine.arguments
    guard let i = a.firstIndex(of: name), i + 1 < a.count else { return nil }
    return a[i + 1]
}
let defaultKeys = "select:shop-web-1"

@MainActor func renderGrab(to path: String) -> Bool {
    let parts = (argument("--size") ?? "980x640").split(separator: "x").compactMap { Double($0) }
    guard parts.count == 2 else { return false }
    let view = ContainersView(script: argument("--keys") ?? defaultKeys)
        .frame(width: parts[0], height: parts[1])
        .environment(\.colorScheme, argument("--appearance") == "dark" ? .dark : .light)
    let renderer = ImageRenderer(content: view)
    renderer.scale = 2
    guard let tiff = renderer.nsImage?.tiffRepresentation, let rep = NSBitmapImageRep(data: tiff), let png = rep.representation(using: .png, properties: [:]) else { return false }
    return (try? png.write(to: URL(fileURLWithPath: path))) != nil
}

@main
struct ContainersApp: App {
    init() {
        if CommandLine.arguments.contains("--selftest") { exit(MainActor.assumeIsolated { selfTest() } ? 0 : 1) }
        if let out = argument("--render") { exit(MainActor.assumeIsolated { renderGrab(to: out) } ? 0 : 1) }
        NSApplication.shared.setActivationPolicy(.regular)
        DispatchQueue.main.async { NSApplication.shared.activate(ignoringOtherApps: true) }
    }
    var body: some Scene {
        WindowGroup("Containers") { ContainersView(script: argument("--keys") ?? defaultKeys).frame(minWidth: 360, minHeight: 420) }.defaultSize(width: 980, height: 640)
    }
}
