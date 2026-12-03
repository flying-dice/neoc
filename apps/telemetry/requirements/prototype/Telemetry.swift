// Telemetry: a single-file SwiftUI prototype of the Telemetry window (designs/002-telemetry-window.md).
//
// Build and run (macOS 14 or later):
//   swiftc -parse-as-library -swift-version 5 -O Telemetry.swift -o /tmp/Telemetry && /tmp/Telemetry
// Check the story criteria without a window:
//   /tmp/Telemetry --selftest
// Render a screen grab at an exact size, with no window (used by the swift-prototypes capture script):
//   /tmp/Telemetry --render out.png --size 1100x700 --appearance dark --keys 'section:logs,lg:0'
//
// `--keys` is a comma-separated script of states, applied in order. Tokens:
//   section:traces|logs|probe|failing|render | trace:<n> (n-th in the visible list) | span:<n> (n-th in the timeline)
//   | lpick:<n> (n-th log inside the trace) | lg:<n> (n-th in the Logs list) | lgtext:<text> (the log whose message contains it) | search:<text> | failed
//   | level:debug|info|warn|error | source:page|host|backend | col:sidebar|content|detail (narrow windows)
//   | sidebar (intermediate widths) | copied | copyrefused | copyfallback | loading | unavailable | readfail
//   | empty | detail-loading | gone | loggone | probe-running:ok|failing|render | probe-done:ok|failing|render | confirm-render
//
// Built from the vault's stories, decisions and index, and the vos ui-styleguide (tokens, type ramp, rule ids in
// comments). Colours are the tokens in packages/ui/src/styles/tokens.css, written out here because SwiftUI cannot read
// CSS. The vos font (Inter) is replaced by the system font. In --render, text fields and scroll views are static
// stand-ins (ImageRenderer cannot draw AppKit controls); segmented controls, menus, alerts and the spinner are drawn
// by hand so they render. Everything here is sample data: nothing is read from the platform.

import SwiftUI
import AppKit

// MARK: - Engine (no UI, so --selftest can drive it)

enum Src: String, CaseIterable {
    case page, host, backend
    var title: String { switch self { case .page: "Page"; case .host: "Host"; case .backend: "Backend" } }
    var symbol: String { switch self { case .page: "macwindow"; case .host: "server.rack"; case .backend: "cpu" } }
}
enum Sev: Int, Comparable, CaseIterable {
    case debug, info, warn, error
    static func < (a: Sev, b: Sev) -> Bool { a.rawValue < b.rawValue }
    var title: String { switch self { case .debug: "Debug"; case .info: "Info"; case .warn: "Warn"; case .error: "Error" } }
    var symbol: String { switch self { case .debug: "ant.fill"; case .info: "info"; case .warn: "exclamationmark"; case .error: "xmark" } }
}
enum Status: String { case ok, error, unset }
struct Attr: Equatable { var k: String; var v: String }

struct Span: Equatable {
    var id: String; var parent: String?; var name: String; var src: Src; var app: String
    var start: Int; var end: Int; var status: Status; var attrs: [Attr]
    var duration: Int { end - start }
}
struct Trace: Equatable {
    var id: String; var start: Double; var spans: [Span]      // start: seconds since midnight
    var root: Span { spans.first { $0.parent == nil } ?? spans[0] }
    var name: String { root.name }
    var app: String { root.app }
    var origin: Int { spans.map(\.start).min() ?? 0 }
    var duration: Int { (spans.map(\.end).max() ?? 0) - origin }
    var errors: Int { spans.filter { $0.status == .error }.count }
    /// The deepest failed step (latest in the timeline) and the error it recorded, so the banner can say why.
    var cause: (step: String, error: String)? {
        guard let e = ordered.last(where: { $0.span.status == .error })?.span else { return nil }
        return (e.name, e.attrs.first { $0.k == "error" }?.v ?? "No error message was recorded.")
    }
    /// The waterfall: parents before children, siblings by start time, each with its depth.
    var ordered: [(span: Span, depth: Int)] {
        let ids = Set(spans.map(\.id)); var out: [(Span, Int)] = []
        func walk(_ parent: String?, _ depth: Int) {
            let kids = spans.filter { s in parent == nil ? (s.parent == nil || !ids.contains(s.parent!)) : s.parent == parent }
                .sorted { $0.start != $1.start ? $0.start < $1.start : $0.id < $1.id }
            for k in kids { out.append((k, depth)); walk(k.id, depth + 1) }
        }
        walk(nil, 0)
        return out.map { (span: $0.0, depth: $0.1) }
    }
}
struct Log: Equatable {
    var id: Int; var t: Double; var sev: Sev; var body: String; var src: Src; var app: String
    var trace: String?; var span: String?; var attrs: [Attr]
    var sortedAttrs: [Attr] { attrs.sorted { $0.k.localizedStandardCompare($1.k) == .orderedAscending } }
}
struct Store: Equatable { var traces: [Trace]; var logs: [Log] }

enum Limits { static let traces = 100, logs = 300 }
let baseNow: Double = 14 * 3600 + 5 * 60 + 30
func iso(_ t: Double) -> String { "2026-11-30T" + clock(t, ms: true) + "Z" }
func clock(_ t: Double, ms: Bool = false) -> String {
    let s = Int(t) % 86_400, frac = Int((t - Double(Int(t))) * 1000)
    let base = String(format: "%02d:%02d:%02d", s / 3600, (s / 60) % 60, s % 60)
    return ms ? base + String(format: ".%03d", frac) : base
}
/// Where a step's bar sits on the trace's own scale, as fractions of its width, clamped to the scale.
func fractions(_ sp: Span, in t: Trace) -> (a: Double, b: Double) {
    guard t.duration > 0 else { return (0, 1) }
    let a = min(max(Double(sp.start - t.origin) / Double(t.duration), 0), 1), b = min(max(Double(sp.end - t.origin) / Double(t.duration), 0), 1)
    return (a, max(a, b))
}
func dur(_ ms: Int) -> String { ms < 1000 ? "\(ms) ms" : String(format: "%.2f s", Double(ms) / 1000) }
func plural(_ n: Int, _ w: String) -> String { "\(n) \(w)\(n == 1 ? "" : "s")" }

// MARK: Sample data (invented for the prototype; no real recording was read)

func hex(_ i: Int, _ n: Int) -> String {
    var h = (UInt64(i + 1) &* 0x9E37_79B9_7F4A_7C15) ^ UInt64(n * 7919)
    var s = ""; for _ in 0..<2 { h = h &* 6364136223846793005 &+ 1442695040888963407; s += String(format: "%016llx", h) }
    return s
}
func sid(_ i: Int, _ n: Int) -> String { String(hex(i, 100 + n).prefix(8)) }
func sp(_ i: Int, _ n: Int, _ parent: Int?, _ name: String, _ src: Src, _ app: String, _ s: Int, _ e: Int, _ st: Status = .ok, _ a: [(String, String)] = []) -> Span {
    Span(id: sid(i, n), parent: parent.map { sid(i, $0) }, name: name, src: src, app: app, start: s, end: e, status: st, attrs: a.map { Attr(k: $0.0, v: $0.1) })
}
func tr(_ i: Int, ago: Double, _ spans: [Span]) -> Trace { Trace(id: hex(i, 0), start: baseNow - ago, spans: spans) }

func sampleTraces() -> [Trace] {
    [
        tr(0, ago: 4, [
            sp(0, 1, nil, "rpc add_keychain_item", .page, "keychain", 0, 236, .error, [("rpc.method", "add_keychain_item"), ("error", "the vault is locked")]),
            sp(0, 2, 1, "app.call add_keychain_item", .host, "keychain", 6, 228, .ok, [("app", "keychain")]),
            sp(0, 3, 2, "handler add_keychain_item", .backend, "keychain", 14, 224, .error, [("error", "the vault is locked"), ("handler", "add_keychain_item")]),
            sp(0, 4, 3, "lib:validate", .backend, "keychain", 18, 40, .ok, [("fields", "3")]),
            sp(0, 5, 3, "vnd:vault unlock", .backend, "keychain", 48, 220, .error, [("error", "the vault is locked"), ("retries", "0")]),
        ]),
        tr(1, ago: 19, [
            sp(1, 1, nil, "rpc add_todo", .page, "todos", 0, 312, .ok, [("rpc.method", "add_todo")]),
            sp(1, 2, 1, "app.call add_todo", .host, "todos", 8, 301, .ok, [("app", "todos")]),
            sp(1, 3, 2, "handler add_todo", .backend, "todos", 20, 292, .ok, [("handler", "add_todo")]),
            sp(1, 4, 3, "lib:store read", .backend, "todos", 30, 88, .ok, [("rows", "14")]),
            sp(1, 5, 3, "lib:store write", .backend, "todos", 96, 262, .ok, [("rows", "1"), ("bytes", "412")]),
            sp(1, 6, 5, "vnd:fs append", .backend, "todos", 120, 240, .ok, [("path", "todos.json")]),
        ]),
        tr(2, ago: 41, [
            sp(2, 1, nil, "rpc _probe", .page, "telemetry", 0, 148, .ok, [("rpc.method", "_probe")]),
            sp(2, 2, 1, "app.call _probe", .host, "telemetry", 5, 141, .ok, [("app", "telemetry")]),
            sp(2, 3, 2, "handler _probe", .backend, "telemetry", 12, 130, .ok, [("units", "3")]),
        ]),
        tr(3, ago: 63, [
            sp(3, 1, nil, "rpc list_services", .page, "services", 0, 1840, .ok, [("rpc.method", "list_services")]),
            sp(3, 2, 1, "app.call list_services", .host, "services", 9, 1829, .ok, [("app", "services")]),
            sp(3, 3, 2, "handler list_services", .backend, "services", 22, 1818, .ok, []),
            sp(3, 4, 3, "vnd:docker ps", .backend, "services", 40, 910, .ok, [("containers", "9")]),
            sp(3, 5, 3, "vnd:docker inspect", .backend, "services", 930, 1760, .ok, [("containers", "9")]),
            sp(3, 6, 3, "lib:sort", .backend, "services", 1770, 1800, .ok, []),
            sp(3, 7, 1, "render list", .page, "services", 1830, 1840, .ok, [("rows", "9")]),
        ]),
        tr(4, ago: 90, [
            sp(4, 1, nil, "rpc _probe", .page, "telemetry", 0, 121, .error, [("rpc.method", "_probe"), ("error", "the probe failed on purpose")]),
            sp(4, 2, 1, "app.call _probe", .host, "telemetry", 4, 116, .ok, [("app", "telemetry")]),
            sp(4, 3, 2, "handler _probe", .backend, "telemetry", 10, 110, .error, [("fail", "true"), ("error", "the probe failed on purpose")]),
        ]),
        tr(5, ago: 124, [
            sp(5, 1, nil, "rpc list_records", .page, "dns", 0, 64, .ok, [("rpc.method", "list_records")]),
            sp(5, 2, 1, "app.call list_records", .host, "dns", 3, 60, .ok, []),
            sp(5, 3, 2, "handler list_records", .backend, "dns", 8, 55, .ok, [("records", "11")]),
        ]),
        tr(6, ago: 178, [
            sp(6, 1, nil, "rpc create_note", .page, "notes", 0, 188, .ok, [("rpc.method", "create_note")]),
            sp(6, 2, 1, "app.call create_note", .host, "notes", 6, 180, .ok, []),
            sp(6, 3, 2, "handler create_note", .backend, "notes", 14, 172, .ok, [("title", "Standup")]),
            sp(6, 4, 3, "lib:store write", .backend, "notes", 40, 160, .ok, [("bytes", "1290")]),
        ]),
        tr(7, ago: 241, [
            sp(7, 1, nil, "rpc search_notes", .page, "notebooks", 0, 402, .ok, [("rpc.method", "search_notes")]),
            sp(7, 2, 1, "app.call search_notes", .host, "notebooks", 7, 396, .ok, []),
            sp(7, 3, 2, "handler search_notes", .backend, "notebooks", 16, 388, .ok, [("hits", "6")]),
            sp(7, 4, 3, "lib:index query", .backend, "notebooks", 30, 360, .ok, [("terms", "2")]),
        ]),
        tr(8, ago: 305, [
            sp(8, 1, nil, "rpc complete_todo", .page, "todos", 0, 97, .ok, []),
            sp(8, 2, 1, "app.call complete_todo", .host, "todos", 4, 92, .ok, []),
            sp(8, 3, 2, "handler complete_todo", .backend, "todos", 10, 86, .ok, []),
        ]),
        tr(9, ago: 372, [
            sp(9, 1, nil, "rpc calculate", .page, "calculator", 0, 22, .ok, [("expression", "12*(3+4)")]),
            sp(9, 2, 1, "app.call calculate", .host, "calculator", 2, 20, .ok, []),
        ]),
    ]
}

func sampleLogs(_ traces: [Trace]) -> [Log] {
    var out: [Log] = []
    func add(_ ti: Int?, _ sn: Int?, _ ms: Int, _ sev: Sev, _ src: Src, _ app: String, _ body: String, _ a: [(String, String)] = [], at: Double? = nil) {
        let t = ti.map { traces[$0].start + Double(traces[$0].origin + ms) / 1000 } ?? at ?? baseNow
        out.append(Log(id: 0, t: t, sev: sev, body: body, src: src, app: app, trace: ti.map { traces[$0].id }, span: ti.flatMap { i in sn.map { sid(i, $0) } }, attrs: a.map { Attr(k: $0.0, v: $0.1) }))
    }
    add(0, 3, 60, .debug, .backend, "keychain", "Checking the vault lock", [("locked", "true")])
    add(0, 5, 216, .error, .backend, "keychain", "Could not add the item: the vault is locked", [("item", "mail-login"), ("retries", "0")])
    add(0, 1, 234, .warn, .page, "keychain", "The add was rejected; showing the vault-locked message", [("field", "vault")])
    add(1, 3, 30, .info, .backend, "todos", "Adding a todo", [("list", "inbox")])
    add(1, 5, 250, .info, .backend, "todos", "Wrote the todo list", [("rows", "15")])
    add(2, 3, 20, .info, .backend, "telemetry", "Probe ran", [("units", "3")])
    add(3, 4, 920, .debug, .backend, "services", "Listed containers", [("containers", "9")])
    add(3, 3, 1700, .warn, .backend, "services", "Listing took longer than usual", [("elapsed_ms", "1700"), ("expected_ms", "400")])
    add(4, 3, 40, .info, .backend, "telemetry", "Probe ran", [("fail", "true")])
    add(4, 3, 100, .error, .backend, "telemetry", "The probe failed on purpose", [("fail", "true")])
    add(5, 3, 40, .debug, .backend, "dns", "Read 11 records", [("source", "zone file")])
    add(6, 3, 150, .info, .backend, "notes", "Created a note", [("title", "Standup")])
    add(7, 3, 370, .info, .backend, "notebooks", "Searched notes", [("terms", "2"), ("hits", "6")])
    add(8, 3, 70, .info, .backend, "todos", "Completed a todo", [("id", "t-1043")])
    add(nil, nil, 0, .info, .host, "telemetry", "Telemetry host started", [("version", "0.4.0")], at: baseNow - 3600)
    add(nil, nil, 0, .warn, .backend, "services", "Docker did not answer; trying again in 10 seconds", [("attempt", "2")], at: baseNow - 210)
    add(nil, nil, 0, .info, .backend, "services", "Docker is answering again", [("attempt", "3")], at: baseNow - 198)
    add(nil, nil, 0, .error, .page, "notes", "Unhandled error: Cannot read properties of undefined (reading 'title')", [("stack", "NoteView.render"), ("line", "88")], at: baseNow - 150)
    add(nil, nil, 0, .debug, .host, "dns", "Zone file changed on disk", [("path", "zones/local.zone")], at: baseNow - 130)
    add(nil, nil, 0, .info, .host, "keychain", "Vault locked after 5 minutes idle", [("idle_s", "300")], at: baseNow - 8)
    out.sort { $0.t < $1.t }
    for i in out.indices { out[i].id = i }
    return out
}
func sampleStore() -> Store { let t = sampleTraces(); return Store(traces: t, logs: sampleLogs(t)) }

// MARK: JSON for Copy Details

func jsonString(_ obj: Any) -> String {
    let d = try? JSONSerialization.data(withJSONObject: obj, options: [.prettyPrinted, .sortedKeys, .withoutEscapingSlashes])
    return d.flatMap { String(data: $0, encoding: .utf8) } ?? "{}"
}
func attrDict(_ a: [Attr]) -> [String: String] { Dictionary(a.map { ($0.k, $0.v) }, uniquingKeysWith: { $1 }) }
func spanJSON(_ s: Span, depth: Int, origin: Int) -> [String: Any] {
    ["name": s.name, "layer": s.src.rawValue, "app": s.app, "depth": depth, "startMs": s.start - origin, "durationMs": s.duration,
     "status": s.status.rawValue, "id": s.id, "parent": s.parent as Any? ?? NSNull(), "attributes": attrDict(s.attrs)]
}
func logJSON(_ l: Log) -> [String: Any] {
    ["time": iso(l.t), "severity": l.sev.title.lowercased(), "message": l.body, "layer": l.src.rawValue, "app": l.app,
     "trace": l.trace as Any? ?? NSNull(), "span": l.span as Any? ?? NSNull(), "attributes": attrDict(l.attrs)]
}
func traceDetailsJSON(_ t: Trace, logs: [Log]) -> String {
    jsonString(["trace": t.id, "call": t.name, "app": t.app, "durationMs": t.duration, "started": iso(t.start),
                "spans": t.ordered.map { spanJSON($0.span, depth: $0.depth, origin: t.origin) },
                "logs": logs.filter { $0.trace == t.id }.sorted { $0.t < $1.t }.map(logJSON)] as [String: Any])
}
func logDetailsJSON(_ l: Log, in store: Store) -> String {
    var o: [String: Any] = ["log": logJSON(l)]
    if let tid = l.trace, let t = store.traces.first(where: { $0.id == tid }) {
        o["trace"] = ["trace": t.id, "call": t.name, "app": t.app, "durationMs": t.duration]
        if let sid = l.span, let s = t.spans.first(where: { $0.id == sid }) { o["span"] = spanJSON(s, depth: t.ordered.first { $0.span.id == sid }?.depth ?? 0, origin: t.origin) }
    }
    return jsonString(o)
}

// MARK: Model

enum Col { case sidebar, content, detail }
enum Sec: Equatable {
    case traces, logs, probe(Probe)
    var isProbe: Bool { if case .probe = self { return true }; return false }
}
enum Probe: String, CaseIterable {
    case ok, failing, render
    var title: String { switch self { case .ok: "Probe"; case .failing: "Failing Probe"; case .render: "Render Error" } }
    var symbol: String { switch self { case .ok: "waveform.path"; case .failing: "exclamationmark.triangle"; case .render: "rectangle.badge.xmark" } }
    var explain: String {
        switch self {
        case .ok: "Calls a sample operation that answers. The call is recorded like any other."
        case .failing: "Calls a sample operation whose backend raises an error on purpose, so you can see a failed trace."
        case .render: "Calls a sample operation that answers, then makes this window’s page fail to draw on purpose, so you can see a page error recorded."
        }
    }
    var footer: String { self == .render ? "This breaks the page on purpose. Reload the window to recover." : "Its trace appears under Traces within a few seconds." }
}
struct ProbeRun: Equatable { var kind: Probe; var finished: Bool; var traceId: String? }
enum Pick: Equatable { case span(String), log(Int) }

nonisolated(unsafe) var pasteboardEnabled = true
nonisolated(unsafe) var clipboardRefuses = false
let clipboardRefusal = "The clipboard did not take it: this window may not write to it."
let rereadFallback = "The trace could not be read again, so this is what the window already had."

@MainActor final class Model: ObservableObject {
    @Published var store = sampleStore()
    @Published var section: Sec = .traces
    @Published var column: Col = .sidebar
    @Published var traceQuery = ""
    @Published var failedOnly = false
    @Published var logQuery = ""
    @Published var minLevel: Sev = .info
    @Published var source: Src? = nil
    @Published var selectedTrace: String?
    @Published var pick: Pick?
    @Published var selectedLog: Int?
    @Published var sidebarOverlay = false
    @Published var copied = false
    @Published var copyNote: String?
    @Published var banner: String?          // a copy that was refused
    @Published var readError: String?       // a refresh that failed while data is on screen
    @Published var unavailable = false
    @Published var loading = false
    @Published var detailLoading = false
    @Published var gone = false
    @Published var heldTrace: Trace?     // the last copy of a trace the host no longer keeps
    @Published var probe: ProbeRun?
    @Published var confirmRender = false
    @Published var readSeq = 0
    var canReread = true

    // reading
    func beginRead() -> Int { readSeq += 1; return readSeq }
    /// A read that is not the latest one started is discarded (stale reads never overwrite newer data).
    @discardableResult func receive(seq: Int, _ s: Store) -> Bool {
        guard seq == readSeq else { return false }
        if let id = selectedTrace, !s.traces.contains(where: { $0.id == id }) { if !gone { heldTrace = store.traces.first { $0.id == id } }; gone = true } else { gone = false; heldTrace = nil }
        store = s; loading = false; unavailable = false; readError = nil
        return true
    }
    /// A read that failed. Data on screen stays (a banner says so); with none, the window says Telemetry Unavailable, never "No Traces Yet".
    @discardableResult func fail(seq: Int, refused: Bool) -> Bool {
        guard seq == readSeq else { return false }
        loading = false
        if store.traces.isEmpty && store.logs.isEmpty || refused && store.traces.isEmpty { unavailable = true } else { readError = "Couldn’t refresh. Showing what was read at \(clock(baseNow - 6))." }
        return true
    }
    /// Try Again: read again, showing the spinner when nothing is on screen.
    func retry() {
        unavailable = false; loading = true
        let seq = beginRead()
        if !renderMode { DispatchQueue.main.asyncAfter(deadline: .now() + 0.6) { _ = self.receive(seq: seq, sampleStore()) } }
    }

    // traces
    var newest: [Trace] { store.traces.sorted { $0.start > $1.start } }
    var filtering: Bool { failedOnly || !traceQuery.trimmingCharacters(in: .whitespaces).isEmpty }
    var matchedTraces: [Trace] {
        let q = traceQuery.trimmingCharacters(in: .whitespaces).lowercased()
        return newest.filter { t in (!failedOnly || t.errors > 0) && (q.isEmpty || t.name.lowercased().contains(q) || t.app.lowercased().contains(q)) }
    }
    var visibleTraces: [Trace] { Array(matchedTraces.prefix(Limits.traces)) }
    var tracesHeader: String {
        filtering ? "\(visibleTraces.count) of \(store.traces.count) Traces" : "\(store.traces.count) Trace\(store.traces.count == 1 ? "" : "s")"
    }
    var trace: Trace? { store.traces.first { $0.id == selectedTrace } ?? (gone ? heldTrace : nil) }
    func logs(of t: Trace) -> [Log] { store.logs.filter { $0.trace == t.id }.sorted { $0.t < $1.t } }
    func failureBanner(_ t: Trace) -> String? { t.errors == 0 ? nil : t.errors == 1 ? "Something in this trace failed." : "\(t.errors) things in this trace failed." }

    // logs
    var matchedLogs: [Log] {
        let q = logQuery.trimmingCharacters(in: .whitespaces).lowercased()
        return store.logs.sorted { $0.t > $1.t }.filter { l in
            l.sev >= minLevel && (source == nil || l.src == source) && (q.isEmpty || l.body.lowercased().contains(q) || l.app.lowercased().contains(q))
        }
    }
    var visibleLogs: [Log] { Array(matchedLogs.prefix(Limits.logs)) }
    var logsHeader: String {
        visibleLogs.count == store.logs.count ? "\(visibleLogs.count) Log\(visibleLogs.count == 1 ? "" : "s")" : "\(visibleLogs.count) of \(store.logs.count) Logs"
    }
    var tracesFooter: String {
        matchedTraces.count > Limits.traces ? "Showing the newest \(Limits.traces) of \(matchedTraces.count). Kept on this host, in memory, until it restarts." : "Kept on this host, in memory, until it restarts."
    }
    var logGone: Bool { selectedLog != nil && log == nil }
    var log: Log? { store.logs.first { $0.id == selectedLog } }

    // navigation
    func chooseSection(_ s: Sec) {
        section = s; column = .content; sidebarOverlay = false; banner = nil
        traceQuery = ""; logQuery = ""       // switching view clears search; level, source and Failed persist
    }
    func chooseTrace(_ id: String) { selectedTrace = id; pick = nil; gone = false; heldTrace = nil; banner = nil; column = .detail }
    func chooseLog(_ id: Int) { selectedLog = id; banner = nil; column = .detail }
    /// Picking a span or log opens its details; picking it again closes them.
    func toggle(_ p: Pick) { pick = pick == p ? nil : p }
    func pickedSpanId(_ t: Trace) -> String? {
        switch pick { case .span(let id)?: return id; case .log(let n)?: return store.logs.first { $0.id == n }?.span; case nil: return nil }
    }
    /// Show Trace from a log. Search and Failed are cleared when they would hide it. False when the trace is no longer kept.
    @discardableResult func showTrace(of l: Log) -> Bool {
        guard let tid = l.trace else { return false }
        guard let t = store.traces.first(where: { $0.id == tid }) else { banner = "That trace is no longer kept. This host keeps traces in memory only."; return false }
        section = .traces; selectedTrace = tid; pick = l.span.map { .span($0) } ?? nil; gone = false; heldTrace = nil; banner = nil
        if !visibleTraces.contains(where: { $0.id == t.id }) { traceQuery = ""; failedOnly = false }
        column = .detail; return true
    }

    // copy
    func deliver(_ text: String, fallback: Bool) {
        if clipboardRefuses { banner = clipboardRefusal; copied = false; return }
        if pasteboardEnabled { NSPasteboard.general.clearContents(); NSPasteboard.general.setString(text, forType: .string) }
        banner = nil; copied = true; copyNote = fallback ? rereadFallback : nil
    }
    func copyTraceDetails() { guard let t = trace, !detailLoading else { return }; deliver(traceDetailsJSON(t, logs: store.logs), fallback: !canReread || gone) }
    func copyLogDetails() { guard let l = log else { return }; deliver(logDetailsJSON(l, in: store), fallback: !canReread && l.trace != nil) }

    // probes: one at a time; the trace appears a moment after the run
    var probeRunning: Bool { probe?.finished == false }
    func runProbe(_ k: Probe) {
        guard !probeRunning else { return }
        probe = ProbeRun(kind: k, finished: false, traceId: nil)
        if !renderMode { DispatchQueue.main.asyncAfter(deadline: .now() + 2) { self.finishProbe() } }
    }
    func finishProbe() {
        guard let p = probe, !p.finished else { return }
        let i = 100 + store.traces.count, fail = p.kind == .failing
        let spans = [sp(i, 1, nil, "rpc _probe", .page, "telemetry", 0, 130, fail ? .error : .ok, [("rpc.method", "_probe")]),
                     sp(i, 2, 1, "app.call _probe", .host, "telemetry", 5, 124, .ok, [("app", "telemetry")]),
                     sp(i, 3, 2, "handler _probe", .backend, "telemetry", 12, 118, fail ? .error : .ok, fail ? [("fail", "true"), ("error", "the probe failed on purpose")] : [("units", "3")])]
        let t = Trace(id: hex(i, 0), start: baseNow, spans: spans)
        store.traces.append(t)
        let n = store.logs.count
        store.logs.append(Log(id: n, t: baseNow + 0.05, sev: fail ? .error : .info, body: fail ? "The probe failed on purpose" : "Probe ran", src: .backend, app: "telemetry", trace: t.id, span: sid(i, 3), attrs: [Attr(k: "fail", v: "\(fail)")]))
        if p.kind == .render { store.logs.append(Log(id: n + 1, t: baseNow + 0.2, sev: .error, body: "Unhandled error: the page was made to fail on purpose", src: .page, app: "telemetry", trace: nil, span: nil, attrs: [Attr(k: "probe", v: "render")])) }
        probe = ProbeRun(kind: p.kind, finished: true, traceId: t.id)
    }
    func showProbeTrace() {
        guard let id = probe?.traceId else { return }
        section = .traces; traceQuery = ""; failedOnly = false; chooseTrace(id)
    }

    // scripted states
    func apply(script: String) {
        for t in script.split(separator: ",").map(String.init) {
            let k = t.split(separator: ":", maxSplits: 1).first.map(String.init) ?? t
            let v = t.contains(":") ? String(t[t.index(after: t.firstIndex(of: ":")!)...]) : ""
            switch k {
            case "section": chooseSection(v == "logs" ? .logs : v == "probe" ? .probe(.ok) : v == "failing" ? .probe(.failing) : v == "render" ? .probe(.render) : .traces)
            case "trace": if let n = Int(v), visibleTraces.indices.contains(n) { chooseTrace(visibleTraces[n].id) }
            case "span": if let t = trace, let n = Int(v), t.ordered.indices.contains(n) { pick = .span(t.ordered[n].span.id) }
            case "lpick": if let t = trace, let n = Int(v), logs(of: t).indices.contains(n) { pick = .log(logs(of: t)[n].id) }
            case "lg": if let n = Int(v), visibleLogs.indices.contains(n) { chooseLog(visibleLogs[n].id) }
            case "lgtext": if let l = visibleLogs.first(where: { $0.body.contains(v) }) { chooseLog(l.id) }
            case "search": if section == .logs { logQuery = v } else { traceQuery = v }
            case "failed": failedOnly = true
            case "level": minLevel = Sev.allCases.first { $0.title.lowercased() == v } ?? .info
            case "source": source = Src(rawValue: v)
            case "col": column = v == "sidebar" ? .sidebar : v == "content" ? .content : .detail
            case "sidebar": sidebarOverlay = true
            case "copied": copied = true
            case "copyrefused": banner = clipboardRefusal
            case "copyfallback": copied = true; copyNote = rereadFallback
            case "loading": loading = true
            case "unavailable": unavailable = true
            case "readfail": readError = "Couldn’t refresh. Showing what was read at 14:05:24."
            case "empty": store = Store(traces: [], logs: []); selectedTrace = nil; selectedLog = nil
            case "detail-loading": detailLoading = true
            case "gone": heldTrace = trace; store.traces.removeAll { $0.id == selectedTrace }; gone = true
            case "loggone": if let id = selectedLog { store.logs.removeAll { $0.id == id } }
            case "probe-running": probe = ProbeRun(kind: Probe(rawValue: v) ?? .ok, finished: false, traceId: nil)
            case "probe-done": let k = Probe(rawValue: v) ?? .ok; probe = ProbeRun(kind: k, finished: false, traceId: nil); finishProbe()
            case "confirm-render": confirmRender = true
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
    static let fill2 = dyn(NSColor(srgbRed: 120 / 255, green: 120 / 255, blue: 128 / 255, alpha: 0.16), NSColor(srgbRed: 120 / 255, green: 120 / 255, blue: 128 / 255, alpha: 0.32))
    static let fill3 = dyn(NSColor(srgbRed: 118 / 255, green: 118 / 255, blue: 128 / 255, alpha: 0.12), NSColor(srgbRed: 118 / 255, green: 118 / 255, blue: 128 / 255, alpha: 0.24))
    static let fill4 = dyn(NSColor(srgbRed: 116 / 255, green: 116 / 255, blue: 128 / 255, alpha: 0.08), NSColor(srgbRed: 118 / 255, green: 118 / 255, blue: 128 / 255, alpha: 0.18))
    static let bgElevated = dyn(rgb(0xffffff), rgb(0x1c1c1e))
    static let bgGroupedElevated = dyn(rgb(0xf2f2f7), rgb(0x1c1c1e))
    static let bgGroupedElevated2 = dyn(rgb(0xffffff), rgb(0x2c2c2e))
    static let thumb = dyn(rgb(0xffffff), rgb(0x636366))
    // The three layers. Each is a graphic on the grouped-row fill, so each needs 3:1 (COLOR-16); the name is always written too.
    static let page = dyn(rgb(0x0066cc), rgb(0x409cff))
    static let host = dyn(rgb(0x8944ab), rgb(0xbf5af2))
    static let backend = dyn(rgb(0x0a7f8f), rgb(0x40c8e0))
    static let orange = dyn(rgb(0xb35900), rgb(0xff9f0a))
    static let gray = dyn(rgb(0x8e8e93), rgb(0x98989d))
    static func layer(_ s: Src) -> NSColor { switch s { case .page: page; case .host: host; case .backend: backend } }
    static func severity(_ s: Sev) -> NSColor { switch s { case .error: red; case .warn: orange; case .info: tint; case .debug: gray } }
    /// Glyph on a tile: white or black, whichever holds the higher contrast (a glyph needs 3:1, COLOR-16).
    static func glyph(on tile: NSColor, _ a: NSAppearance.Name) -> NSColor { contrast(.white, tile, a) >= contrast(.black, tile, a) ? .white : .black }
}
extension Color {
    static let tint = Color(nsColor: Tok.tint), tintFill = Color(nsColor: Tok.tintFill), red = Color(nsColor: Tok.red)
    static let label = Color(nsColor: Tok.label), label2 = Color(nsColor: Tok.label2), label3 = Color(nsColor: Tok.label3)
    static let sep = Color(nsColor: Tok.separator), fill2 = Color(nsColor: Tok.fill2), fill3 = Color(nsColor: Tok.fill3), fill4 = Color(nsColor: Tok.fill4)
    static let elevated = Color(nsColor: Tok.bgElevated), grouped = Color(nsColor: Tok.bgGroupedElevated), groupedRow = Color(nsColor: Tok.bgGroupedElevated2)
    static func layer(_ s: Src) -> Color { Color(nsColor: Tok.layer(s)) }
}
enum T {
    static let largeTitle = Font.system(size: 34, weight: .bold)
    static let title3 = Font.system(size: 20, weight: .semibold)   // item title in a detail (ramp as the other apps)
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
    var action: () -> Void = {}
}
struct NavBar: View {
    var title: String; var leading: [BarItem] = []; var trailing: [BarItem] = []
    func item(_ b: BarItem) -> some View {
        Button(action: b.action) {
            Group {
                if let t = b.title { Text(t).font(b.confirm ? T.bodyBold : T.body) }
                else { Image(systemName: b.symbol ?? "circle").font(.system(size: 19, weight: .regular)) }
            }
            .foregroundStyle(b.enabled ? Color.tint : Color.label3).frame(minWidth: 44, minHeight: 44).contentShape(Rectangle())
        }.buttonStyle(.plain).disabled(!b.enabled).accessibilityLabel(b.label).help(b.label)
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
                Text(title).font(T.headline).foregroundStyle(Color.label).lineLimit(1)
                    .padding(.leading, 16 + width(lead) + 4).padding(.trailing, 16 + width(trailing) + 4).opacity(title.isEmpty ? 0 : 1)
                    .accessibilityAddTraits(title.isEmpty ? [] : .isHeader)
                HStack(spacing: 0) {
                    ForEach(Array(lead.enumerated()), id: \.offset) { item($0.element) }
                    Spacer(minLength: 0)
                    ForEach(Array(trailing.enumerated()), id: \.offset) { item($0.element) }
                }.padding(.horizontal, 16)
            }.frame(width: g.size.width, height: 50)
        }.frame(height: 50)
    }
}
struct Section_<Content: View>: View {
    var header: String?; var footer: String?; var footerError = false; var bare = false
    @ViewBuilder var content: Content
    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            if let h = header { Text(h.uppercased()).font(T.foot).foregroundStyle(Color.label2).padding(.horizontal, 16).accessibilityAddTraits(.isHeader) }
            if !bare { VStack(spacing: 0) { content }.background(Color.groupedRow).clipShape(RoundedRectangle(cornerRadius: 10)) }
            if let f = footer {
                Text(f).font(T.foot).foregroundStyle(footerError ? Color.red : Color.label2).padding(.horizontal, 16)
                    .fixedSize(horizontal: false, vertical: true).accessibilityLabel(footerError ? "Error: \(f)" : f)
            }
        }
    }
}
struct Hairline: View { var inset: CGFloat = 16; var body: some View { Rectangle().fill(Color.sep).frame(height: 0.5).padding(.leading, inset) } }

struct SearchField: View {
    @Binding var text: String; var placeholder: String; var label: String
    var body: some View {
        HStack(spacing: 6) {
            Image(systemName: "magnifyingglass").foregroundStyle(Color.label2)
            if renderMode { Text(text.isEmpty ? placeholder : text).font(T.body).foregroundStyle(text.isEmpty ? Color.label2 : Color.label).lineLimit(1); Spacer() }
            else { TextField(placeholder, text: $text).textFieldStyle(.plain).font(T.body).accessibilityLabel(label) }
            if !text.isEmpty {
                Button { text = "" } label: { Image(systemName: "xmark.circle.fill").frame(width: 44, height: 44).contentShape(Rectangle()) }
                    .buttonStyle(.plain).foregroundStyle(Color.label2).accessibilityLabel("Clear search")
            }
        }
        .padding(.leading, 8).padding(.trailing, text.isEmpty ? 8 : 0).frame(height: 36).background(Color.fill4, in: RoundedRectangle(cornerRadius: 10)).contentShape(Rectangle().inset(by: -4))   // drawn 36, hit 44 (A11Y-01)
    }
}
struct Spinner: View {
    @State var spin = false
    var body: some View {
        Circle().trim(from: 0, to: 0.75).stroke(Color.label2, style: StrokeStyle(lineWidth: 3, lineCap: .round)).frame(width: 28, height: 28)
            .rotationEffect(.degrees(spin ? 360 : 0)).onAppear { if !renderMode { withAnimation(.linear(duration: 1).repeatForever(autoreverses: false)) { spin = true } } }
            .accessibilityHidden(true)
    }
}
struct EmptyState: View {
    var symbol: String?; var title: String; var message: String; var action: (String, () -> Void)? = nil
    var body: some View {
        VStack(spacing: 8) {
            if let s = symbol { Image(systemName: s).font(.system(size: 44)).foregroundStyle(Color.label2).accessibilityHidden(true) } else { Spinner() }
            Text(title).font(T.headline).foregroundStyle(Color.label)
            Text(message).font(T.sub).foregroundStyle(Color.label2).multilineTextAlignment(.center).fixedSize(horizontal: false, vertical: true)
            if let a = action { Button(a.0, action: a.1).buttonStyle(FilledStyle()).padding(.top, 8) }
        }.padding(32).frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}
struct FilledStyle: ButtonStyle {
    @Environment(\.isEnabled) var enabled
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.font(T.bodyBold).foregroundStyle(enabled ? Color.white : Color.label3).padding(.horizontal, 20).frame(maxWidth: .infinity, minHeight: 50)
            .background(enabled ? Color.tintFill.opacity(configuration.isPressed ? 0.8 : 1) : Color.fill3, in: RoundedRectangle(cornerRadius: 12))
    }
}
struct Banner: View {
    var text: String; var symbol = "exclamationmark.triangle.fill"; var tone: Color = .red; var action: (String, () -> Void)? = nil
    var body: some View {
        HStack(alignment: .top, spacing: 10) {
            Image(systemName: symbol).foregroundStyle(tone).accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 4) {
                Text(text).font(T.sub).foregroundStyle(Color.label).fixedSize(horizontal: false, vertical: true)
                if let a = action { Button(a.0, action: a.1).buttonStyle(.plain).font(T.sub.weight(.semibold)).foregroundStyle(Color.tint).frame(minHeight: 44, alignment: .leading) }
            }
            Spacer(minLength: 0)
        }.padding(14).background(Color.groupedRow, in: RoundedRectangle(cornerRadius: 14))
        .overlay(RoundedRectangle(cornerRadius: 14).stroke(tone.opacity(0.6), lineWidth: 1))
        .accessibilityElement(children: .combine).accessibilityLabel((tone == .red ? "Error: " : "") + text)
    }
}
struct Toast: View {
    var text: String; var note: String? = nil
    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Label(text, systemImage: "checkmark.circle.fill").font(T.sub).foregroundStyle(Color.label)
            if let n = note { Text(n).font(T.foot).foregroundStyle(Color.label2).fixedSize(horizontal: false, vertical: true) }
        }.padding(.horizontal, 16).padding(.vertical, 10).frame(minHeight: 44).frame(maxWidth: 360, alignment: .leading)
        .background(Color.elevated, in: RoundedRectangle(cornerRadius: 14)).overlay(RoundedRectangle(cornerRadius: 14).stroke(Color.sep, lineWidth: 0.5)).compositingGroup()
        .shadow(color: .black.opacity(0.2), radius: 12, y: 4)
    }
}
struct Segmented: View {
    var options: [String]; @Binding var selection: Int; var label: String
    var body: some View {
        HStack(spacing: 2) {
            ForEach(Array(options.enumerated()), id: \.offset) { i, o in
                Button { selection = i } label: {
                    Text(o).font(.system(size: 13, weight: i == selection ? .semibold : .medium)).foregroundStyle(Color.label).lineLimit(1).frame(maxWidth: .infinity, minHeight: 28)
                        .background(i == selection ? Color(nsColor: Tok.thumb) : Color.clear, in: RoundedRectangle(cornerRadius: 6))
                        .shadow(color: .black.opacity(i == selection ? 0.12 : 0), radius: 2, y: 1)
                        // Drawn 32 with the 2 pt well (28 + 4); the hit area is 44 tall, vertical only so neighbours never overlap (A11Y-01, A11Y-02).
                        .padding(.vertical, 8).contentShape(Rectangle()).padding(.vertical, -8)
                }.buttonStyle(.plain).accessibilityAddTraits(i == selection ? [.isButton, .isSelected] : .isButton)
            }
        }.padding(2).background(Color.fill2, in: RoundedRectangle(cornerRadius: 8)).accessibilityElement(children: .contain).accessibilityLabel(label)
    }
}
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
/// A 29 pt tile on a colour, glyph white or black by contrast. No ring on a selected row: selection is the row highlight only.
struct Tile: View {
    var fill: NSColor; var symbol: String
    var body: some View {
        let g = dyn(Tok.glyph(on: fill, .aqua), Tok.glyph(on: fill, .darkAqua))
        RoundedRectangle(cornerRadius: 6).fill(Color(nsColor: fill)).frame(width: 29, height: 29)
            .overlay(Image(systemName: symbol).font(.system(size: 14, weight: .semibold)).foregroundStyle(Color(nsColor: g)))
            .accessibilityHidden(true)
    }
}
struct KV: View {
    var key: String; var value: String; var mono = false; var valueColor: Color = .label; var last = false
    var body: some View {
        VStack(spacing: 0) {
            HStack(alignment: .firstTextBaseline, spacing: 12) {
                Text(key).font(T.body).foregroundStyle(Color.label2).frame(width: 112, alignment: .leading)
                Text(value).font(mono ? T.monoSmall : T.body).foregroundStyle(valueColor).textSelection(.enabled).fixedSize(horizontal: false, vertical: true).frame(maxWidth: .infinity, alignment: .leading)
            }.padding(.horizontal, 16).padding(.vertical, 10).frame(minHeight: 44)
            if !last { Hairline() }
        }.accessibilityElement(children: .combine)
    }
}

// MARK: - Columns

struct SidebarColumn: View {
    @ObservedObject var m: Model
    var collapsed: Bool
    func row(_ symbol: String, _ title: String, _ s: Sec, count: Int? = nil) -> some View {
        let on = !collapsed && m.section == s
        return Button { m.chooseSection(s) } label: {
            HStack(spacing: 10) {
                Image(systemName: symbol).frame(width: 24).foregroundStyle(on ? Color.white : Color.tint)
                Text(title).font(T.body).foregroundStyle(on ? Color.white : Color.label).lineLimit(1)
                Spacer(minLength: 4)
                if let c = count { Text("\(c)").font(T.body).monospacedDigit().foregroundStyle(on ? Color.white : Color.label2) }
                if collapsed { Image(systemName: "chevron.right").font(.system(size: 13, weight: .semibold)).foregroundStyle(Color.label3) }
            }
            .padding(.horizontal, 12).frame(minHeight: 44).contentShape(Rectangle())
            .background(on ? Color.tintFill : Color.clear, in: RoundedRectangle(cornerRadius: 10))
        }.buttonStyle(.plain).accessibilityElement(children: .ignore)
        .accessibilityLabel(count.map { "\(title), \($0)" } ?? title).accessibilityAddTraits(on ? [.isButton, .isSelected] : .isButton)
    }
    func header(_ t: String) -> some View { Text(t).font(T.headline).foregroundStyle(Color.label).padding(.horizontal, 24).padding(.top, 22).padding(.bottom, 4).accessibilityAddTraits(.isHeader) }
    var body: some View {
        VStack(spacing: 0) {
            NavBar(title: "")
            Text("Telemetry").font(T.largeTitle).foregroundStyle(Color.label).frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, 24).padding(.bottom, 4).accessibilityAddTraits(.isHeader)
            Scroller {
                VStack(alignment: .leading, spacing: 0) {
                    header("Recorded")
                    VStack(spacing: 2) {
                        row("point.topleft.down.to.point.bottomright.curvepath", "Traces", .traces, count: m.store.traces.count)
                        row("text.alignleft", "Logs", .logs)
                    }.padding(.horizontal, 12)
                    header("Try It")
                    VStack(spacing: 2) { ForEach(Probe.allCases, id: \.rawValue) { row($0.symbol, $0.title, .probe($0)) } }.padding(.horizontal, 12)
                }.padding(.bottom, 12)
            }
        }.background(Color.grouped)
    }
}

/// A selectable list row: tile, content, trailing; the open one a full-width tint row (LIST-03).
struct PickRow<Lead: View, Body: View, Trail: View>: View {
    var selected: Bool; var collapsed: Bool; var last: Bool; var label: String; var action: () -> Void
    @ViewBuilder var lead: Lead; @ViewBuilder var content: Body; @ViewBuilder var trail: Trail
    var body: some View {
        VStack(spacing: 0) {
            Button(action: action) {
                HStack(alignment: .top, spacing: 12) {
                    lead.padding(.top, 2)
                    content
                    Spacer(minLength: 4)
                    trail
                    if collapsed { Image(systemName: "chevron.right").font(.system(size: 13, weight: .semibold)).foregroundStyle(Color.label3).padding(.top, 4) }
                }
                .padding(.horizontal, 16).padding(.vertical, 10).frame(minHeight: 44, alignment: .top).contentShape(Rectangle())
                .background(selected ? Color.tintFill : Color.clear)
            }.buttonStyle(.plain)
            if !last { Hairline(inset: 57) }
        }
        .accessibilityElement(children: .ignore).accessibilityLabel(label).accessibilityAddTraits(selected ? [.isButton, .isSelected] : .isButton)
    }
}

struct ContentColumn: View {
    @ObservedObject var m: Model
    var collapsed: Bool
    var sidebarButton = false
    var back: [BarItem] {
        collapsed ? [BarItem(title: "‹ Telemetry", label: "Telemetry", action: { m.column = .sidebar })]
            : sidebarButton ? [BarItem(symbol: "sidebar.leading", label: "Show sidebar", action: { m.sidebarOverlay = true })] : []
    }
    func traceRow(_ t: Trace, last: Bool) -> some View {
        let on = !collapsed && m.selectedTrace == t.id
        let failed = t.errors > 0
        let c1: Color = on ? .white : .label2
        return PickRow(selected: on, collapsed: collapsed, last: last,
                       label: "\(t.name), \(t.app), \(dur(t.duration)), \(plural(t.spans.count, "span")), \(failed ? "\(t.errors) failed, " : "")started \(clock(t.start))",
                       action: { m.chooseTrace(t.id) }) {
            Tile(fill: failed ? Tok.red : Tok.gray, symbol: failed ? "exclamationmark" : "checkmark")
        } content: {
            VStack(alignment: .leading, spacing: 2) {
                HStack(alignment: .firstTextBaseline, spacing: 8) {
                    Text(t.name).font(T.body).foregroundStyle(on ? Color.white : Color.label).lineLimit(1).truncationMode(.middle)
                    Spacer(minLength: 4)
                    Text(dur(t.duration)).font(T.foot).monospacedDigit().foregroundStyle(c1)
                }
                HStack(alignment: .firstTextBaseline, spacing: 8) {
                    Text("\(t.app) · \(plural(t.spans.count, "span"))").font(T.sub).foregroundStyle(c1).lineLimit(1)
                    Spacer(minLength: 4)
                    Text(clock(t.start)).font(T.foot).monospacedDigit().foregroundStyle(c1)
                }
                if failed {
                    Label("\(t.errors) failed", systemImage: "exclamationmark.circle.fill").font(T.foot.weight(.semibold)).foregroundStyle(on ? Color.white : Color.red)
                }
            }
        } trail: { EmptyView() }
    }
    func logRow(_ l: Log, last: Bool) -> some View {
        let on = !collapsed && m.selectedLog == l.id
        let c1: Color = on ? .white : .label2
        return PickRow(selected: on, collapsed: collapsed, last: last,
                       label: "\(l.sev.title), \(l.body), written by \(l.src.title), \(l.app), \(clock(l.t))\(l.trace == nil ? ", no trace" : "")",
                       action: { m.chooseLog(l.id) }) {
            Tile(fill: Tok.severity(l.sev), symbol: l.sev.symbol)
        } content: {
            VStack(alignment: .leading, spacing: 2) {
                Text(l.body).font(T.sub).foregroundStyle(on ? Color.white : Color.label).lineLimit(2).fixedSize(horizontal: false, vertical: true)
                Text("\(l.sev.title) · \(l.src.title) · \(l.app)").font(T.foot).foregroundStyle(c1).lineLimit(1)
            }
        } trail: { Text(clock(l.t)).font(T.foot).monospacedDigit().foregroundStyle(c1).padding(.top, 2) }
    }
    @ViewBuilder var states: some View {
        if m.loading { EmptyState(symbol: nil, title: "Reading what was recorded", message: "This takes a moment.") }
        else if m.unavailable { EmptyState(symbol: "exclamationmark.triangle", title: "Telemetry Unavailable", message: "The host didn’t let this window read what was recorded. Check that it is running, then try again.", action: ("Try Again", { m.retry() })) }
    }
    var tracesBody: some View {
        VStack(spacing: 0) {
            NavBar(title: "Traces", leading: back)
            if m.loading || m.unavailable { states }
            else if m.store.traces.isEmpty {
                EmptyState(symbol: "point.topleft.down.to.point.bottomright.curvepath", title: "No Traces Yet", message: "Calls that apps make are recorded here. Run a probe under Try It to see one.")
            } else {
                VStack(spacing: 8) {
                    SearchField(text: $m.traceQuery, placeholder: "Search by call or app", label: "Search traces by call or app")
                    Segmented(options: ["All", "Failed"], selection: Binding(get: { m.failedOnly ? 1 : 0 }, set: { m.failedOnly = $0 == 1 }), label: "Show traces")
                }.padding(.horizontal, 16).padding(.bottom, 8)
                if m.matchedTraces.isEmpty { EmptyState(symbol: "magnifyingglass", title: "No Matching Traces", message: m.traceQuery.trimmingCharacters(in: .whitespaces).isEmpty ? "No recorded trace has a failure." : "No\(m.failedOnly ? " failed" : "") trace matches “\(m.traceQuery)”.") }
                else {
                    Scroller {
                        VStack(alignment: .leading, spacing: 8) {
                            if let e = m.readError { Banner(text: e, action: ("Retry", { m.retry() })) }
                            Text(m.tracesHeader).font(T.foot).foregroundStyle(Color.label2).padding(.horizontal, 16)
                            VStack(spacing: 0) { ForEach(Array(m.visibleTraces.enumerated()), id: \.element.id) { i, t in traceRow(t, last: i == m.visibleTraces.count - 1) } }
                                .background(Color.groupedRow).clipShape(RoundedRectangle(cornerRadius: 10))
                            Text(m.tracesFooter)
                                .font(T.foot).foregroundStyle(Color.label2).padding(.horizontal, 16)
                        }.padding(.horizontal, 16).padding(.bottom, 24)
                    }
                }
            }
        }
    }
    var logsBody: some View {
        VStack(spacing: 0) {
            NavBar(title: "Logs", leading: back)
            if m.loading || m.unavailable { states }
            else if m.store.logs.isEmpty { EmptyState(symbol: "text.alignleft", title: "No Logs", message: "What apps and the platform write down appears here.") }
            else {
                SearchField(text: $m.logQuery, placeholder: "Search by message or app", label: "Search logs by message or app").padding(.horizontal, 16).padding(.bottom, 8)
                if m.matchedLogs.isEmpty { EmptyState(symbol: "magnifyingglass", title: "No Matching Logs", message: (m.logQuery.isEmpty ? "Nothing has been written" : "No log matches “\(m.logQuery)”") + " at \(m.minLevel.title) or above\(m.source.map { " by the \($0.title.lowercased())" } ?? "").") }
                else {
                    Scroller {
                        VStack(alignment: .leading, spacing: 8) {
                            VStack(alignment: .leading, spacing: 8) {
                                Text("SHOW").font(T.foot).foregroundStyle(Color.label2).padding(.horizontal, 4).padding(.top, 4)
                                Segmented(options: Sev.allCases.map(\.title), selection: Binding(get: { m.minLevel.rawValue }, set: { m.minLevel = Sev(rawValue: $0) ?? .info }), label: "Show this level and above")
                                Text("WRITTEN BY").font(T.foot).foregroundStyle(Color.label2).padding(.horizontal, 4).padding(.top, 4)
                                Segmented(options: ["All"] + Src.allCases.map(\.title), selection: Binding(get: { m.source.map { Src.allCases.firstIndex(of: $0)! + 1 } ?? 0 }, set: { m.source = $0 == 0 ? nil : Src.allCases[$0 - 1] }), label: "Written by")
                            }
                            if let e = m.readError { Banner(text: e, action: ("Retry", { m.retry() })) }
                            Text(m.logsHeader).font(T.foot).foregroundStyle(Color.label2).padding(.horizontal, 16)
                            VStack(spacing: 0) { ForEach(Array(m.visibleLogs.enumerated()), id: \.element.id) { i, l in logRow(l, last: i == m.visibleLogs.count - 1) } }
                                .background(Color.groupedRow).clipShape(RoundedRectangle(cornerRadius: 10))
                        }.padding(.horizontal, 16).padding(.bottom, 24)
                    }
                }
            }
        }
    }
    func probeBody(_ k: Probe) -> some View {
        let busy = m.probeRunning, mine = m.probe?.kind == k ? m.probe : nil
        return VStack(spacing: 0) {
            NavBar(title: k.title, leading: back)
            Scroller {
                VStack(alignment: .leading, spacing: 24) {
                    Section_(header: "What it does", footer: k.footer) {
                        Text(k.explain).font(T.body).foregroundStyle(Color.label).fixedSize(horizontal: false, vertical: true).frame(maxWidth: .infinity, alignment: .leading).padding(16)
                    }
                    VStack(alignment: .leading, spacing: 8) {
                        Button { if k == .render { m.confirmRender = true } else { m.runProbe(k) } } label: {
                            Text(mine?.finished == false ? "Running…" : "Run \(k.title)")
                        }.buttonStyle(FilledStyle()).disabled(busy)
                        if busy && mine == nil { Text("Another probe is running. One runs at a time.").font(T.foot).foregroundStyle(Color.label2).padding(.horizontal, 16) }
                        if mine?.finished == false { Text("The trace appears under Traces in a moment.").font(T.foot).foregroundStyle(Color.label2).padding(.horizontal, 16) }
                    }
                    if let r = mine, r.finished {
                        Section_(header: "Last Run") {
                            KV(key: "Finished", value: clock(baseNow))
                            KV(key: "Result", value: k == .failing ? "The probe failed on purpose" : k == .ok ? "Answered: 3 units" : "Answered, then the page failed to draw", valueColor: k == .failing ? .red : .label, last: false)
                            Button { m.showProbeTrace() } label: {
                                HStack { Text("Show Trace").font(T.body).foregroundStyle(Color.tint); Spacer(); Image(systemName: "chevron.right").font(.system(size: 13, weight: .semibold)).foregroundStyle(Color.label3) }
                                    .padding(.horizontal, 16).frame(minHeight: 44).contentShape(Rectangle())
                            }.buttonStyle(.plain)
                        }
                    }
                }.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 24)
            }
        }
    }
    var body: some View {
        Group {
            switch m.section {
            case .traces: tracesBody
            case .logs: logsBody
            case .probe(let k): probeBody(k)
            }
        }.background(Color.grouped)
    }
}

// MARK: Detail

struct TimelineBar: View {
    var a: Double; var b: Double; var color: Color; var failed: Bool
    var body: some View {
        GeometryReader { g in
            let w = max(4, g.size.width * (b - a)), x = min(g.size.width * a, g.size.width - w)
            ZStack(alignment: .leading) {
                RoundedRectangle(cornerRadius: 3).fill(Color.fill3).frame(height: 8)
                RoundedRectangle(cornerRadius: 3).fill(color).frame(width: w, height: 8)
                    .overlay(RoundedRectangle(cornerRadius: 3).stroke(failed ? Color.red : Color.clear, lineWidth: 2)).offset(x: x)
            }
        }.frame(height: 8).accessibilityHidden(true)
    }
}

struct DetailColumn: View {
    @ObservedObject var m: Model
    var collapsed: Bool
    var backTitle: String { m.section == .logs ? "‹ Logs" : "‹ Traces" }
    var back: [BarItem] { collapsed ? [BarItem(title: backTitle, label: "Back", action: { m.column = .content })] : [] }
    var body: some View {
        VStack(spacing: 0) {
            switch m.section {
            case .traces:
                if let t = m.trace { traceDetail(t) }
                else if m.gone { goneState }
                else { empty("No Trace Selected", "Choose a trace to see where its time went.") }
            case .logs:
                if let l = m.log { logDetail(l) } else if m.logGone { VStack(spacing: 0) { NavBar(title: "", leading: back); EmptyState(symbol: "clock.arrow.circlepath", title: "Log No Longer Kept", message: "This host keeps logs in memory only. Pick another log from the list.") } } else { empty("No Log Selected", "Choose a log to read it.") }
            case .probe:
                empty("Run a Probe", "Its trace appears under Traces a moment after it finishes.")
            }
        }
        .background(Color.grouped)
        .overlay(alignment: .bottom) {
            if m.copied {
                Toast(text: "Copied", note: m.copyNote).padding(.bottom, 24).padding(.horizontal, 16)
                    .onAppear { if !renderMode { AccessibilityNotification.Announcement("Copied").post(); DispatchQueue.main.asyncAfter(deadline: .now() + 2.5) { m.copied = false; m.copyNote = nil } } }
            }
        }
    }
    func empty(_ t: String, _ msg: String) -> some View {
        VStack(spacing: 0) { NavBar(title: "", leading: back); EmptyState(symbol: "point.topleft.down.to.point.bottomright.curvepath", title: t, message: msg) }
    }
    var goneState: some View {
        VStack(spacing: 0) { NavBar(title: "", leading: back); EmptyState(symbol: "clock.arrow.circlepath", title: "Trace No Longer Kept", message: "This host keeps traces in memory only, so it may have restarted. Pick another trace from the list.") }
    }
    func bar(_ trailing: [BarItem]) -> NavBar { NavBar(title: "", leading: back, trailing: trailing) }
    func copyItem(_ enabled: Bool, _ action: @escaping () -> Void) -> BarItem { BarItem(symbol: "doc.on.doc", label: "Copy Details", enabled: enabled, action: action) }

    // Trace
    func traceDetail(_ t: Trace) -> some View {
        VStack(spacing: 0) {
            bar([copyItem(!m.detailLoading, { m.copyTraceDetails() })])
            if m.detailLoading { EmptyState(symbol: nil, title: "Reading what was recorded", message: "This takes a moment.") }
            else {
                Scroller {
                    VStack(alignment: .leading, spacing: 24) {
                        VStack(alignment: .leading, spacing: 4) {
                            Text(t.name).font(T.title3).foregroundStyle(Color.label).fixedSize(horizontal: false, vertical: true).accessibilityAddTraits(.isHeader)
                            Text("\(t.app) · \(dur(t.duration)) · \(plural(t.spans.count, "span")) · \(clock(t.start))").font(T.sub).foregroundStyle(Color.label2)
                            Text(t.id).font(T.monoSmall).foregroundStyle(Color.label2).textSelection(.enabled).fixedSize(horizontal: false, vertical: true).padding(.top, 2)
                                .accessibilityLabel("Trace ID \(t.id)")
                        }.padding(.horizontal, 4)
                        if let b = m.banner { Banner(text: b, action: ("Try Again", { m.copyTraceDetails() })) }
                        if m.gone { Banner(text: "This trace is no longer kept. This is the last copy this window read.", symbol: "clock.arrow.circlepath", tone: .label2) }
                        failureHeader(t)
                        legend
                        Section_(header: "Timeline") { timeline(t) }
                        logsSection(t)
                    }.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 24).frame(maxWidth: .infinity, alignment: .leading)
                }
            }
        }
    }
    func failureHeader(_ t: Trace) -> some View {
        Group {
            if let f = m.failureBanner(t), let c = t.cause {
                VStack(alignment: .leading, spacing: 4) {
                    Label(f, systemImage: "exclamationmark.triangle.fill").font(T.sub.weight(.semibold)).foregroundStyle(Color.red)
                    Text("Failed in \(c.step): \(c.error)").font(T.sub).foregroundStyle(Color.label).fixedSize(horizontal: false, vertical: true)
                }.padding(.horizontal, 4).accessibilityElement(children: .combine).accessibilityLabel("Error: \(f) Failed in \(c.step): \(c.error)")
            }
        }
    }
    var legend: some View {
        FlowLayout(spacing: 16) {
            ForEach(Src.allCases, id: \.rawValue) { s in
                HStack(spacing: 6) {
                    RoundedRectangle(cornerRadius: 3).fill(Color.layer(s)).frame(width: 14, height: 8)
                    Image(systemName: s.symbol).font(.system(size: 13)).foregroundStyle(Color.layer(s))
                    Text(s.title).font(T.foot).foregroundStyle(Color.label)
                }.accessibilityElement(children: .combine)
            }
        }.padding(.horizontal, 4).accessibilityLabel("Layers: Page, Host, Backend")
    }
    func timeline(_ t: Trace) -> some View {
        let picked = m.pickedSpanId(t)
        return VStack(spacing: 0) {
            HStack { Text("0 ms"); Spacer(); Text(dur(t.duration)) }.font(T.foot).monospacedDigit().foregroundStyle(Color.label2).padding(.horizontal, 16).padding(.top, 10).padding(.bottom, 4)
            ForEach(Array(t.ordered.enumerated()), id: \.element.span.id) { i, e in
                let s = e.span, on = picked == s.id, failed = s.status == .error, expanded = m.pick == .span(s.id)
                VStack(spacing: 0) {
                    Button { m.toggle(.span(s.id)) } label: {
                        VStack(alignment: .leading, spacing: 6) {
                            HStack(spacing: 6) {
                                Image(systemName: s.src.symbol).font(.system(size: 13)).foregroundStyle(Color.layer(s.src)).frame(width: 18)
                                Text(s.name).font(T.sub).foregroundStyle(failed ? Color.red : Color.label).lineLimit(1).truncationMode(.middle).fontWeight(on ? .semibold : .regular)
                                if failed { Image(systemName: "exclamationmark.circle.fill").font(.system(size: 13)).foregroundStyle(Color.red) }
                                Spacer(minLength: 4)
                                Text("\(s.src.title) · \(dur(s.duration))").font(T.foot).monospacedDigit().foregroundStyle(Color.label2)
                            }.padding(.leading, CGFloat(min(e.depth, 4)) * 14)
                            TimelineBar(a: fractions(s, in: t).a, b: fractions(s, in: t).b, color: .layer(s.src), failed: failed)
                        }
                        .padding(.horizontal, 16).padding(.vertical, 10).frame(minHeight: 44).contentShape(Rectangle())
                        .overlay(alignment: .leading) { Rectangle().fill(on ? Color.tint : Color.clear).frame(width: 3) }
                    }.buttonStyle(.plain)
                    .accessibilityElement(children: .ignore)
                    .accessibilityLabel("\(s.name), \(s.src.title), \(s.app), \(dur(s.duration)), starts at \(s.start - t.origin) milliseconds\(failed ? ", failed" : "")")
                    .accessibilityAddTraits(expanded ? [.isButton, .isSelected] : .isButton)
                    if expanded { spanDetails(s, t) }
                    if i < t.ordered.count - 1 { Hairline() }
                }
            }
        }
    }
    func spanDetails(_ s: Span, _ t: Trace) -> some View {
        VStack(spacing: 0) {
            KV(key: "Layer", value: s.src.title)
            KV(key: "App", value: s.app)
            KV(key: "Status", value: s.status == .error ? "Failed" : s.status == .ok ? "OK" : "Not set")
            KV(key: "Started", value: "+\(s.start - t.origin) ms")
            KV(key: "Duration", value: dur(s.duration))
            KV(key: "Span ID", value: s.id, mono: true, last: s.attrs.isEmpty)
            ForEach(Array(s.attrs.sorted { $0.k < $1.k }.enumerated()), id: \.offset) { i, a in KV(key: a.k, value: a.v, mono: true, last: i == s.attrs.count - 1) }
        }.background(Color.fill4)
    }
    func logsSection(_ t: Trace) -> some View {
        let ls = m.logs(of: t)
        return Section_(header: "Logs", footer: ls.isEmpty ? "Nothing was logged in this trace." : nil, bare: ls.isEmpty) {
            ForEach(Array(ls.enumerated()), id: \.element.id) { i, l in
                let expanded = m.pick == .log(l.id)
                VStack(spacing: 0) {
                    Button { m.toggle(.log(l.id)) } label: {
                        HStack(alignment: .top, spacing: 12) {
                            Tile(fill: Tok.severity(l.sev), symbol: l.sev.symbol).padding(.top, 2)
                            VStack(alignment: .leading, spacing: 2) {
                                Text(l.body).font(T.sub).foregroundStyle(Color.label).lineLimit(expanded ? nil : 2).fixedSize(horizontal: false, vertical: true)
                                Text("\(l.sev.title) · \(l.src.title) · \(clock(l.t, ms: true))").font(T.foot).monospacedDigit().foregroundStyle(Color.label2)
                            }
                            Spacer(minLength: 0)
                        }.padding(.horizontal, 16).padding(.vertical, 10).frame(minHeight: 44, alignment: .top).contentShape(Rectangle())
                        .overlay(alignment: .leading) { Rectangle().fill(expanded ? Color.tint : Color.clear).frame(width: 3) }
                    }.buttonStyle(.plain).accessibilityElement(children: .ignore)
                    .accessibilityLabel("\(l.sev.title), \(l.body), \(l.src.title), \(clock(l.t, ms: true))").accessibilityAddTraits(expanded ? [.isButton, .isSelected] : .isButton)
                    if expanded {
                        VStack(spacing: 0) {
                            KV(key: "Span", value: l.span.flatMap { id in t.spans.first { $0.id == id }?.name } ?? "None", last: l.attrs.isEmpty)
                            ForEach(Array(l.sortedAttrs.enumerated()), id: \.offset) { i, a in KV(key: a.k, value: a.v, mono: true, last: i == l.attrs.count - 1) }
                        }.background(Color.fill4)
                    }
                    if i < ls.count - 1 { Hairline(inset: 57) }
                }
            }
        }
    }

    // Log
    func logDetail(_ l: Log) -> some View {
        let err = l.sev == .error
        return VStack(spacing: 0) {
            bar([copyItem(true, { m.copyLogDetails() })])
            Scroller {
                VStack(alignment: .leading, spacing: 24) {
                    VStack(alignment: .leading, spacing: 4) {
                        Text(l.sev.title).font(T.title3).foregroundStyle(err ? Color.red : Color.label).accessibilityAddTraits(.isHeader)
                        Text("\(l.src.title) · \(l.app) · \(clock(l.t, ms: true))").font(T.sub).foregroundStyle(Color.label2).monospacedDigit()
                    }.padding(.horizontal, 4)
                    if let b = m.banner { Banner(text: b, action: b == clipboardRefusal ? ("Try Again", { m.copyLogDetails() }) : nil) }
                    Section_(header: "Message") {
                        Text(l.body).font(T.body).foregroundStyle(Color.label).textSelection(.enabled).fixedSize(horizontal: false, vertical: true)
                            .frame(maxWidth: .infinity, alignment: .leading).padding(16)
                    }
                    Section_(header: "Details") {
                        KV(key: "Time", value: clock(l.t, ms: true))
                        KV(key: "Written by", value: l.src.title)
                        KV(key: "App", value: l.app)
                        KV(key: "Trace", value: l.trace ?? "None", mono: l.trace != nil, valueColor: l.trace == nil ? .label2 : .label)
                        KV(key: "Span", value: l.span.flatMap { id in m.store.traces.first { $0.id == l.trace }?.spans.first { $0.id == id }?.name } ?? "None", valueColor: l.span == nil ? .label2 : .label, last: true)
                    }
                    Section_(header: "Attributes", footer: l.attrs.isEmpty ? "This log has no attributes." : nil, bare: l.attrs.isEmpty) {
                        ForEach(Array(l.sortedAttrs.enumerated()), id: \.offset) { i, a in KV(key: a.k, value: a.v, mono: true, last: i == l.attrs.count - 1) }
                    }
                    VStack(alignment: .leading, spacing: 8) {
                        Button("Show Trace") { m.showTrace(of: l) }.buttonStyle(FilledStyle()).disabled(l.trace == nil)
                        if l.trace == nil { Text("This log was written outside any call, so it has no trace.").font(T.foot).foregroundStyle(Color.label2).padding(.horizontal, 16) }
                    }
                }.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 24).frame(maxWidth: .infinity, alignment: .leading)
            }
        }
    }
}

// MARK: - Alert

struct AlertView: View {
    var title: String; var message: String; var confirm: String; var cancel: () -> Void; var perform: () -> Void
    var body: some View {
        VStack(spacing: 0) {
            Text(title).font(T.headline).foregroundStyle(Color.label).multilineTextAlignment(.center).padding(.top, 20).padding(.horizontal, 20)
            Text(message).font(T.foot).foregroundStyle(Color.label2).multilineTextAlignment(.center).fixedSize(horizontal: false, vertical: true).padding(.top, 4).padding(.bottom, 18).padding(.horizontal, 20)
            Rectangle().fill(Color.sep).frame(height: 0.5)
            HStack(spacing: 0) {
                Button(action: cancel) { Text("Cancel").font(T.body).foregroundStyle(Color.tint).frame(maxWidth: .infinity, minHeight: 44) }.buttonStyle(.plain).keyboardShortcut(.cancelAction)
                Rectangle().fill(Color.sep).frame(width: 0.5, height: 44)
                Button(action: perform) { Text(confirm).font(T.bodyBold).foregroundStyle(Color.tint).frame(maxWidth: .infinity, minHeight: 44) }.buttonStyle(.plain)
            }
        }
        .frame(width: 270).background(Color.elevated, in: RoundedRectangle(cornerRadius: 14)).shadow(color: .black.opacity(0.2), radius: 20, y: 10)
        .accessibilityElement(children: .contain).accessibilityAddTraits(.isModal)
    }
}

// MARK: - Root

struct TelemetryView: View {
    @StateObject var m: Model
    init(script: String) { let model = Model(); model.apply(script: script); _m = StateObject(wrappedValue: model) }
    var body: some View {
        GeometryReader { geo in
            let w = geo.size.width
            let collapsed = w < railWidth
            let sw = min(280, max(200, w * 0.286)), cw = min(340, max(280, w * 0.34))
            ZStack {
                Color.grouped
                Group {
                    if collapsed {
                        switch m.column {
                        case .sidebar: SidebarColumn(m: m, collapsed: true)
                        case .content: ContentColumn(m: m, collapsed: true)
                        case .detail: DetailColumn(m: m, collapsed: true)
                        }
                    } else if w < 900 {
                        HStack(spacing: 0) {
                            ContentColumn(m: m, collapsed: false, sidebarButton: true).frame(width: 360)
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
                }.disabled(m.confirmRender).accessibilityHidden(m.confirmRender)
                if m.confirmRender {
                    Color.black.opacity(0.4).ignoresSafeArea()
                    AlertView(title: "Break This Page on Purpose?", message: "The probe answers, then makes this window’s page fail to draw so a page error is recorded. Reload the window to recover.", confirm: "Run Probe",
                              cancel: { m.confirmRender = false }, perform: { m.confirmRender = false; m.runProbe(.render) })
                }
            }
            .onChange(of: collapsed || w >= 900) { _, hidden in if hidden { m.sidebarOverlay = false } }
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
    var ok = true, n = 0
    func check(_ name: String, _ c: Bool) { n += 1; print((c ? "PASS " : "FAIL ") + name); if !c { ok = false } }
    pasteboardEnabled = false
    let s = sampleStore()
    let m = Model()
    // 001 browse traces
    check("001 newest first", m.visibleTraces.map(\.start) == m.visibleTraces.map(\.start).sorted(by: >) && m.visibleTraces.first?.name == "rpc add_keychain_item")
    check("001 header shows the total", m.tracesHeader == "10 Traces")
    check("001 one trace reads singular", { let x = Model(); x.store.traces = [s.traces[0]]; return x.tracesHeader == "1 Trace" }())
    check("001 root call, app, duration, span and error counts", { let t = s.traces[0]; return t.name == "rpc add_keychain_item" && t.app == "keychain" && t.duration == 236 && t.spans.count == 5 && t.errors == 3 }())
    check("001 duration formats ms and s", dur(312) == "312 ms" && dur(1840) == "1.84 s" && dur(999) == "999 ms" && dur(1000) == "1.00 s")
    check("001 clock formats", clock(baseNow) == "14:05:30" && clock(baseNow + 0.482, ms: true) == "14:05:30.482")
    check("001 at most 100 listed", { let x = Model(); x.store.traces = (0..<130).map { Trace(id: "t\($0)", start: Double($0), spans: s.traces[2].spans) }; return x.visibleTraces.count == 100 && x.visibleTraces.first?.id == "t129" }())
    check("001 a capped list says so", { let x = Model(); x.store.traces = (0..<130).map { Trace(id: "t\($0)", start: Double($0), spans: s.traces[2].spans) }; return x.matchedTraces.count == 130 && x.tracesHeader == "130 Traces" && x.tracesFooter.hasPrefix("Showing the newest 100 of 130") }())
    check("001 an uncapped list keeps the plain footer", m.tracesFooter == "Kept on this host, in memory, until it restarts.")
    // 002 find a trace
    m.traceQuery = "KEYCHAIN"; check("002 app, ignoring case", m.visibleTraces.map(\.app) == ["keychain"])
    m.traceQuery = "add_todo"; check("002 call name", m.visibleTraces.map(\.name) == ["rpc add_todo"])
    m.traceQuery = "zzz"; check("002 no match", m.visibleTraces.isEmpty)
    m.traceQuery = "  "; check("002 blank restores all", m.visibleTraces.count == 10 && !m.filtering)
    m.traceQuery = "todo"; check("002 header says X of N while searching", m.tracesHeader == "2 of 10 Traces")
    m.traceQuery = ""
    // 003 failed filter
    m.failedOnly = true; check("003 Failed keeps traces with an error", m.visibleTraces.count == 2 && m.visibleTraces.allSatisfy { $0.errors > 0 })
    check("003 header says X of N", m.tracesHeader == "2 of 10 Traces")
    m.traceQuery = "dns"; check("003 Failed and search combine", m.visibleTraces.isEmpty)
    m.failedOnly = false; m.traceQuery = ""
    // 004 timeline
    let svc = s.traces[3]
    check("004 parents before children", svc.ordered.map(\.span.name) == ["rpc list_services", "app.call list_services", "handler list_services", "vnd:docker ps", "vnd:docker inspect", "lib:sort", "render list"])
    check("004 siblings ordered by start", { let o = svc.ordered; let kids = o.filter { $0.depth == 3 }.map(\.span.start); return kids == kids.sorted() }())
    check("004 depths follow nesting", svc.ordered.map(\.depth) == [0, 1, 2, 3, 3, 3, 1])
    check("004 an orphan span is treated as a root", { var t = s.traces[2]; t.spans[2].parent = "missing"; return t.ordered.count == 3 && t.ordered.contains { $0.span.id == t.spans[2].id && $0.depth == 0 } }())
    check("004 bars sit on the trace's own scale", { let f = fractions(svc.spans[4], in: svc); return abs(f.a - 930.0 / 1840) < 0.0001 && abs(f.b - 1760.0 / 1840) < 0.0001 && fractions(svc.spans[0], in: svc) == (0, 1) }())
    check("004 a bar outside the scale is clamped", { var sp = svc.spans[2]; sp.start = -500; sp.end = 5000; let f = fractions(sp, in: svc); return f.a == 0 && f.b == 1 }())
    check("004 the banner names the deepest failed step and its error", s.traces[0].cause?.step == "vnd:vault unlock" && s.traces[0].cause?.error == "the vault is locked" && s.traces[2].cause == nil)
    check("004 each trace has one root", s.traces.allSatisfy { t in t.spans.filter { $0.parent == nil }.count == 1 })
    check("004 failure banner wording", m.failureBanner(s.traces[4]) == "2 things in this trace failed." && m.failureBanner(s.traces[0]) == "3 things in this trace failed." && m.failureBanner(s.traces[2]) == nil)
    check("004 one failure reads singular", { var t = s.traces[2]; t.spans[2].status = .error; return m.failureBanner(t) == "Something in this trace failed." }())
    check("004 trace ids are 32 hex characters", s.traces.allSatisfy { $0.id.count == 32 && $0.id.allSatisfy(\.isHexDigit) } && Set(s.traces.map(\.id)).count == 10)
    // 006 span details
    m.chooseTrace(svc.id); let sp0 = svc.ordered[3].span.id
    m.toggle(.span(sp0)); check("006 picking a span opens it", m.pick == .span(sp0))
    m.toggle(.span(sp0)); check("006 picking again deselects", m.pick == nil)
    m.toggle(.span(sp0)); m.toggle(.span(svc.ordered[4].span.id)); check("006 picking another moves the selection", m.pick == .span(svc.ordered[4].span.id))
    m.chooseTrace(s.traces[1].id); check("006 opening another trace clears the pick", m.pick == nil)
    // 007 trace logs
    let k = s.traces[0]; let kl = m.logs(of: k)
    check("007 trace logs oldest first", kl.map(\.t) == kl.map(\.t).sorted() && kl.count == 3)
    check("007 only this trace's logs", kl.allSatisfy { $0.trace == k.id })
    check("007 a trace with no logs has none", m.logs(of: s.traces[9]).isEmpty)
    m.chooseTrace(k.id); m.toggle(.log(kl[1].id))
    check("007 a picked log shows its span", m.pickedSpanId(k) == kl[1].span && k.spans.contains { $0.id == kl[1].span })
    m.toggle(.log(kl[1].id)); check("007 picking a log again deselects", m.pick == nil && m.pickedSpanId(k) == nil)
    check("007 log spans exist in their trace", s.logs.filter { $0.trace != nil }.allSatisfy { l in s.traces.first { $0.id == l.trace }!.spans.contains { $0.id == l.span } })
    // 008 browse logs, 009 filters, 010 search
    check("008 newest first", m.visibleLogs.map(\.t) == m.visibleLogs.map(\.t).sorted(by: >))
    check("009 default level is Info, which hides Debug", m.minLevel == .info && !m.visibleLogs.contains { $0.sev == .debug })
    m.minLevel = .debug; check("009 Debug shows everything", m.visibleLogs.count == s.logs.count)
    m.minLevel = .warn; check("009 Warn shows warn and error", m.visibleLogs.allSatisfy { $0.sev >= .warn } && m.visibleLogs.count == s.logs.filter { $0.sev >= .warn }.count)
    m.minLevel = .error; check("009 Error shows only errors", m.visibleLogs.allSatisfy { $0.sev == .error } && m.visibleLogs.count == 3)
    m.minLevel = .info; m.source = .page; check("009 Written By Page", m.visibleLogs.allSatisfy { $0.src == .page } && !m.visibleLogs.isEmpty)
    m.source = .host; check("009 Written By Host", m.visibleLogs.allSatisfy { $0.src == .host })
    m.source = nil; check("009 Written By All", m.visibleLogs.count == s.logs.filter { $0.sev >= .info }.count)
    m.logQuery = "VAULT"; check("010 search message, ignoring case", m.visibleLogs.count >= 1 && m.visibleLogs.allSatisfy { $0.body.lowercased().contains("vault") || $0.app.lowercased().contains("vault") })
    m.logQuery = "services"; check("010 search app", m.visibleLogs.allSatisfy { $0.app == "services" || $0.body.lowercased().contains("services") } && !m.visibleLogs.isEmpty)
    m.logQuery = "zzz"; check("010 no match", m.visibleLogs.isEmpty)
    m.logQuery = ""
    check("008 at most 300 per read", { let x = Model(); x.store.logs = (0..<400).map { Log(id: $0, t: Double($0), sev: .info, body: "x", src: .host, app: "a", trace: nil, span: nil, attrs: []) }; return x.visibleLogs.count == 300 && x.logsHeader == "300 of 400 Logs" }())
    check("008 header says X of N when the level hides logs", m.logsHeader == "\(s.logs.filter { $0.sev >= .info }.count) of \(s.logs.count) Logs")
    check("008 header reads N Logs when nothing is hidden", { let x = Model(); x.minLevel = .debug; let y = Model(); y.store.logs = [s.logs[0]]; y.minLevel = .debug; return x.logsHeader == "\(s.logs.count) Logs" && y.logsHeader == "1 Log" }())
    check("008 attributes are in name order", { let l = Log(id: 0, t: 0, sev: .info, body: "", src: .host, app: "", trace: nil, span: nil, attrs: [Attr(k: "zeta", v: ""), Attr(k: "alpha", v: ""), Attr(k: "item10", v: ""), Attr(k: "item2", v: "")]); return l.sortedAttrs.map(\.k) == ["alpha", "item2", "item10", "zeta"] }())
    // view switching and filters
    let v = Model(); v.minLevel = .warn; v.source = .backend; v.failedOnly = true; v.traceQuery = "x"; v.logQuery = "y"
    v.chooseSection(.logs)
    check("009 switching view clears search", v.traceQuery.isEmpty && v.logQuery.isEmpty)
    check("009 level, source and Failed persist across views", v.minLevel == .warn && v.source == .backend && v.failedOnly)
    // 011 jump from a log to its trace
    let j = Model(); j.failedOnly = true; j.section = .logs
    let dnsLog = s.logs.first { $0.app == "dns" && $0.trace != nil }!
    check("011 Show Trace opens the trace", j.showTrace(of: dnsLog) && j.section == .traces && j.selectedTrace == dnsLog.trace && j.column == .detail)
    check("011 Show Trace clears a Failed filter that would hide it", !j.failedOnly)
    check("011 Show Trace clears a search that would hide the trace", { let x = Model(); x.traceQuery = "notes"; let l = s.logs.first { $0.app == "todos" && $0.trace != nil }!; _ = x.showTrace(of: l); return x.traceQuery.isEmpty && x.visibleTraces.contains { $0.id == l.trace } }())
    check("011 a trace that is already listed keeps the search", { let x = Model(); x.traceQuery = "todos"; let l = s.logs.first { $0.app == "todos" && $0.trace != nil }!; _ = x.showTrace(of: l); return x.traceQuery == "todos" }())
    check("011 Show Trace selects the log's span", { let x = Model(); let l = s.logs.first { $0.span != nil }!; _ = x.showTrace(of: l); return x.pick == .span(l.span!) }())
    let orphan = s.logs.first { $0.trace == nil }!
    check("011 a log with no trace has no Show Trace", !j.showTrace(of: orphan) && s.logs.filter { $0.trace == nil }.count == 6)
    check("011 a trace no longer kept says so", { let x = Model(); x.store.traces = []; let r = x.showTrace(of: dnsLog); return !r && x.banner?.contains("no longer kept") == true }())
    // 012 copy
    let c = Model(); c.chooseTrace(k.id)
    let tj = traceDetailsJSON(k, logs: s.logs)
    let parsed = (try? JSONSerialization.jsonObject(with: Data(tj.utf8))) as? [String: Any]
    check("012 trace JSON parses", parsed != nil)
    check("012 trace JSON has spans in waterfall order with depth and timing", (parsed?["spans"] as? [[String: Any]])?.map { $0["name"] as? String } == k.ordered.map(\.span.name) && (parsed?["spans"] as? [[String: Any]])?.first?["depth"] as? Int == 0 && (parsed?["spans"] as? [[String: Any]])?[1]["startMs"] as? Int == 6)
    check("012 trace JSON has logs oldest first", ((parsed?["logs"] as? [[String: Any]])?.map { $0["time"] as? String } ?? []) == (c.logs(of: k).map { iso($0.t) }))
    check("012 trace JSON has attributes", ((parsed?["spans"] as? [[String: Any]])?[0]["attributes"] as? [String: String])?["rpc.method"] == "add_keychain_item")
    let lj = (try? JSONSerialization.jsonObject(with: Data(logDetailsJSON(kl[1], in: s).utf8))) as? [String: Any]
    check("012 log JSON has the log, its span and its trace", lj?["log"] != nil && lj?["span"] != nil && (lj?["trace"] as? [String: Any])?["trace"] as? String == k.id)
    let oj = (try? JSONSerialization.jsonObject(with: Data(logDetailsJSON(orphan, in: s).utf8))) as? [String: Any]
    check("012 a log with no trace copies without a span or trace", oj?["log"] != nil && oj?["span"] == nil && oj?["trace"] == nil)
    c.copyTraceDetails(); check("012 copy confirms", c.copied && c.copyNote == nil && c.banner == nil)
    c.copied = false; c.canReread = false; c.copyTraceDetails()
    check("012 copy falls back to what the window had and says so", c.copied && c.copyNote == rereadFallback)
    c.copied = false; c.canReread = true; clipboardRefuses = true; c.copyTraceDetails()
    check("012 a refused clipboard says why and does not confirm", !c.copied && c.banner == clipboardRefusal)
    clipboardRefuses = false; c.copyTraceDetails(); check("012 a later copy clears the refusal", c.copied && c.banner == nil)
    c.detailLoading = true; c.copied = false; c.copyTraceDetails(); check("012 Copy Details waits until the trace is loaded", !c.copied)
    // 013 try it
    let p = Model(); p.runProbe(.ok)
    check("013 a probe runs", p.probeRunning && p.probe?.kind == .ok)
    p.runProbe(.failing); check("013 one probe at a time", p.probe?.kind == .ok)
    let before = p.store.traces.count; p.finishProbe()
    check("013 finishing adds a trace", !p.probeRunning && p.store.traces.count == before + 1 && p.probe?.traceId != nil)
    p.runProbe(.failing); p.finishProbe()
    check("013 the failing probe records a failed trace and an error log", p.store.traces.last?.errors == 2 && p.store.logs.last?.sev == .error && p.store.logs.last?.body == "the probe failed on purpose".capitalizedFirst)
    p.runProbe(.render); p.finishProbe()
    check("013 the render probe also logs a page error with no trace", p.store.logs.last?.src == .page && p.store.logs.last?.trace == nil && p.store.logs.last?.sev == .error)
    p.showProbeTrace(); check("013 Show Trace opens the probe's trace", p.section == .traces && p.selectedTrace == p.probe?.traceId)
    check("013 probe ids do not clash", Set(p.store.traces.map(\.id)).count == p.store.traces.count)
    // 014 refresh
    let r = Model(); r.chooseTrace(s.traces[1].id)
    let a = r.beginRead(), b = r.beginRead()
    check("014 a stale read is discarded", !r.receive(seq: a, Store(traces: [], logs: [])) && r.store.traces.count == 10)
    check("014 the latest read replaces the data", r.receive(seq: b, Store(traces: Array(s.traces.prefix(5)), logs: s.logs)) && r.store.traces.count == 5)
    r.minLevel = .warn; r.source = .host; r.failedOnly = true
    check("014 the open trace and filters survive a refresh", r.selectedTrace == s.traces[1].id && !r.gone && r.minLevel == .warn && r.source == .host && r.failedOnly)
    r.pick = .span(s.traces[1].spans[2].id)
    let c2 = r.beginRead(); _ = r.receive(seq: c2, Store(traces: [s.traces[0]], logs: []))
    check("014 an open trace that is no longer kept keeps its last copy and is flagged", r.gone && r.trace?.id == s.traces[1].id && r.pick == .span(s.traces[1].spans[2].id))
    r.copied = false; r.copyTraceDetails(); check("014 copying a trace that is no longer kept says it used the window's copy", r.copied && r.copyNote == rereadFallback)
    r.chooseTrace(s.traces[0].id); check("014 opening another trace leaves the gone state", !r.gone && r.heldTrace == nil)
    let lg = Model(); lg.chooseLog(s.logs[3].id); check("014 an open log that is no longer kept is flagged", !lg.logGone && { lg.store.logs.removeAll { $0.id == s.logs[3].id }; return lg.logGone }())
    // 015 failures
    let ff = Model(); ff.store = Store(traces: [], logs: []); ff.loading = true; let fs = ff.beginRead()
    check("015 a failed first read says Unavailable, not an empty system", ff.fail(seq: fs, refused: true) && ff.unavailable && !ff.loading)
    let fr = Model(); let fq = fr.beginRead()
    check("015 a failed refresh keeps the data and shows the banner", fr.fail(seq: fq, refused: false) && !fr.unavailable && fr.readError != nil && fr.store.traces.count == 10)
    let f2 = Model(); let o1 = f2.beginRead(); _ = f2.beginRead()
    check("015 a stale failure is discarded", !f2.fail(seq: o1, refused: true) && f2.readError == nil && !f2.unavailable)
    let f3 = Model(); f3.unavailable = true; f3.retry(); check("015 Try Again reads again behind the spinner", f3.loading && !f3.unavailable && f3.readSeq == 1)
    let bn = Model(); bn.banner = clipboardRefusal; bn.chooseTrace(s.traces[1].id)
    check("012 a refusal does not follow the person to another trace", bn.banner == nil)
    bn.banner = clipboardRefusal; bn.chooseSection(.logs); check("012 nor to another view", bn.banner == nil)
    let f = Model(); f.unavailable = true; let q = f.beginRead(); f.readError = "x"
    check("015 a good read clears Unavailable and the error", f.receive(seq: q, s) && !f.unavailable && f.readError == nil)
    let e = Model(); e.apply(script: "empty"); check("001 empty store has no traces or logs", e.store.traces.isEmpty && e.visibleLogs.isEmpty && e.tracesHeader == "0 Traces")
    // scripts
    let sc = Model(); sc.apply(script: "section:logs,level:debug,source:backend,lg:0")
    check("script keys drive the engine", sc.section == .logs && sc.minLevel == .debug && sc.source == .backend && sc.selectedLog == sc.visibleLogs[0].id)
    // colour
    for (nm, a) in [("light", NSAppearance.Name.aqua), ("dark", NSAppearance.Name.darkAqua)] {
        for src in Src.allCases {
            let r1 = contrast(Tok.layer(src), Tok.bgGroupedElevated2, a)
            print(String(format: "INFO %@ layer %@ on row %.2f", nm, src.title, r1))
            check("NFR \(nm) \(src.title) bar >= 3 on the row", r1 >= 3)
            check("NFR \(nm) \(src.title) bar >= 3 on the expanded details", contrast(Tok.layer(src), flat(Tok.fill4, over: Tok.bgGroupedElevated2, a), a) >= 3)
            check("NFR \(nm) \(src.title) bar >= 3 on its track", contrast(Tok.layer(src), flat(Tok.fill3, over: Tok.bgGroupedElevated2, a), a) >= 3)
        }
        for i in 0..<3 { for j in (i + 1)..<3 {
            let x = Tok.layer(Src.allCases[i]), y = Tok.layer(Src.allCases[j])
            let d = contrast(x, y, a); print(String(format: "INFO %@ layer %@ vs %@ %.2f", nm, Src.allCases[i].title, Src.allCases[j].title, d))
        } }
        for sev in Sev.allCases {
            let tile = Tok.severity(sev), g = Tok.glyph(on: tile, a)
            check("NFR \(nm) \(sev.title) tile glyph >= 3", contrast(g, tile, a) >= 3)
            check("NFR \(nm) \(sev.title) tile >= 3 on the row", contrast(tile, Tok.bgGroupedElevated2, a) >= 3)
        }
        for tile in [Tok.red, Tok.gray] { check("NFR \(nm) trace tile glyph >= 3", contrast(Tok.glyph(on: tile, a), tile, a) >= 3); check("NFR \(nm) trace tile >= 3 on the row", contrast(tile, Tok.bgGroupedElevated2, a) >= 3) }
        let sel = Tok.bgGroupedElevated2
        let pairs: [(String, NSColor, NSColor)] = [
            ("label/grouped", Tok.label, Tok.bgGroupedElevated), ("label2/grouped", Tok.label2, Tok.bgGroupedElevated),
            ("label2/row", Tok.label2, Tok.bgGroupedElevated2), ("label2/elevated", Tok.label2, Tok.bgElevated),
            ("tint/grouped", Tok.tint, Tok.bgGroupedElevated), ("tint/row", Tok.tint, Tok.bgGroupedElevated2),
            ("red/row", Tok.red, Tok.bgGroupedElevated2), ("red/grouped", Tok.red, Tok.bgGroupedElevated), ("red/elevated", Tok.red, Tok.bgElevated),
            ("red step name on its row", Tok.red, sel), ("red text on the failure header (grouped)", Tok.red, Tok.bgGroupedElevated), ("label on the picked span row", Tok.label, sel), ("label2 on the picked row", Tok.label2, sel),
            ("white/tint-fill (selected list row)", .white, Tok.tintFill),
            ("label2 on expanded details (fill4 over row)", Tok.label2, flat(Tok.fill4, over: Tok.bgGroupedElevated2, a)),
            ("label on expanded details", Tok.label, flat(Tok.fill4, over: Tok.bgGroupedElevated2, a)),
            ("label2/search field (fill4 over grouped)", Tok.label2, flat(Tok.fill4, over: Tok.bgGroupedElevated, a)),
            ("red on banner (row fill)", Tok.red, Tok.bgGroupedElevated2),
            ("tint bar on the picked row (graphic, 3:1)", Tok.tint, sel), ("red step name on expanded details is not used (Status is plain label)", Tok.label, flat(Tok.fill4, over: Tok.bgGroupedElevated2, a)),
        ]
        for (name, fg, bg) in pairs {
            let r1 = contrast(fg, bg, a); print(String(format: "INFO %@ %@ %.2f", nm, name, r1))
            check("NFR \(nm) \(name) >= 4.5", r1 >= 4.5)
        }
        // Known limit, not a pass or a fail: the standard segmented control has no outline round its selected segment, so the
        // thumb against its well is whatever Apple's control gives. Measured and reported, never asserted.
        let well = flat(Tok.fill2, over: Tok.bgGroupedElevated, a)
        // Known limit: a selected row has no ring round its tile, so the tile against the selected row's fill is whatever the colours give.
        for (tn, tile) in [("failed trace", Tok.red), ("trace", Tok.gray), ("error", Tok.severity(.error)), ("warn", Tok.severity(.warn)), ("info", Tok.severity(.info)), ("debug", Tok.severity(.debug))] {
            print(String(format: "MEASURED known limit %@ %@ tile vs the selected row fill %.2f:1 (no ring; 3:1 not asserted)", nm, tn, contrast(tile, Tok.tintFill, a)))
        }
        print(String(format: "MEASURED known limit %@ selected segment (thumb) vs its well %.2f:1 (standard control, 3:1 not met; no outline added)", nm, contrast(Tok.thumb, well, a)))
    }
    print("\(n) checks")
    print(ok ? "ALL PASS" : "SOME FAILED")
    return ok
}
extension String { var capitalizedFirst: String { prefix(1).uppercased() + dropFirst() } }

// MARK: - Entry

func argument(_ name: String) -> String? {
    let a = CommandLine.arguments
    guard let i = a.firstIndex(of: name), i + 1 < a.count else { return nil }
    return a[i + 1]
}
let defaultKeys = "section:traces,trace:0"

@MainActor func renderGrab(to path: String) -> Bool {
    let parts = (argument("--size") ?? "1100x700").split(separator: "x").compactMap { Double($0) }
    guard parts.count == 2 else { return false }
    let view = TelemetryView(script: argument("--keys") ?? defaultKeys)
        .frame(width: parts[0], height: parts[1])
        .environment(\.colorScheme, argument("--appearance") == "dark" ? .dark : .light)
    let renderer = ImageRenderer(content: view)
    renderer.scale = 2
    guard let tiff = renderer.nsImage?.tiffRepresentation, let rep = NSBitmapImageRep(data: tiff),
          let png = rep.representation(using: .png, properties: [:]) else { return false }
    return (try? png.write(to: URL(fileURLWithPath: path))) != nil
}

@main
struct TelemetryApp: App {
    init() {
        if CommandLine.arguments.contains("--selftest") { exit(MainActor.assumeIsolated { selfTest() } ? 0 : 1) }
        if let out = argument("--render") { exit(MainActor.assumeIsolated { renderGrab(to: out) } ? 0 : 1) }
        NSApplication.shared.setActivationPolicy(.regular)
        DispatchQueue.main.async { NSApplication.shared.activate(ignoringOtherApps: true) }
    }
    var body: some Scene {
        WindowGroup("Telemetry") {
            TelemetryView(script: argument("--keys") ?? defaultKeys).frame(minWidth: 360, minHeight: 420)
        }
        .defaultSize(width: 1100, height: 700)
    }
}
