// Agents: a single-file SwiftUI prototype of the Agents window (designs/001-agents-window.md).
//
// Build and run (macOS 14 or later):
//   swiftc -parse-as-library -swift-version 5 -O Agents.swift -o /tmp/Agents && /tmp/Agents
// Check the story criteria without a window:
//   /tmp/Agents --selftest
// Render a screen grab at an exact size, with no window (used by the swift-prototypes capture script):
//   /tmp/Agents --render out.png --size 980x680 --appearance dark --keys 'chat:1,permission'
//
// `--keys` is a comma-separated script of states, applied in order. Tokens:
//   chat:<id> | newchat:<agent id> | col:sidebar|detail (narrow windows) | empty | nochats | loadfail
//   | streaming | permission | thoughts | earlier | blank-send | dockerdown
//   | add | form:remote|container|program | form-error | form-picture | edit:<agent id> | edit-dirty | discard
//   | menu | delete-chat | delete-container-chat | stop-bg | remove-agent | remove-remote
//   | longcontent (a chat whose content is wider than the screen, decision 013; `upto:5` stops at the reply that holds
//     the code block and table) | edit:21 (the long container agent's form)
//
// Built from the vault's stories, decisions and index, and the vos ui-styleguide (tokens, type ramp, rule ids in
// comments). Colours are the tokens in packages/ui/src/styles/tokens.css, written out here because SwiftUI cannot read
// CSS. The vos font (Inter) is replaced by the system font. In --render, text fields and scroll views are static
// stand-ins (ImageRenderer cannot draw AppKit controls); the live window uses real TextField and ScrollView. All data
// is invented: no agent is contacted, no token is real, and "streaming" is a state, not a connection.

import SwiftUI
import AppKit

// MARK: - Engine (no UI, so --selftest can drive it)

enum Kind: String, CaseIterable, Equatable {
    case remote, container, program
    var title: String { switch self { case .remote: "Remote"; case .container: "Container"; case .program: "Program" } }
    var symbol: String { switch self { case .remote: "network"; case .container: "shippingbox"; case .program: "terminal" } }
    var blurb: String {
        switch self {
        case .remote: "An agent already running somewhere, reached at its address."
        case .container: "An agent run from a Docker image, with its own container for each chat."
        case .program: "A program on this machine that speaks the Agent Client Protocol."
        }
    }
}
struct EnvRow: Equatable { var name = ""; var value = ""; var keychain = false; var service = ""; var account = "" }
struct McpServer: Equatable { var name = ""; var stdio = true; var command = ""; var args = ""; var url = "" }
struct Agent: Equatable, Identifiable {
    var id: Int; var kind: Kind; var name: String; var url = ""; var hasToken = false; var folder = ""; var command = ""
    var image = ""; var skillsDir = "/root/.claude/skills"; var skills: [String] = []; var env: [EnvRow] = []; var mcp: [McpServer] = []
    var picture: String? = nil
    var subtitle: String { switch kind { case .remote: url; case .container: "Container"; case .program: command } }
}
struct Chat: Equatable, Identifiable { var id: Int; var title: String; var agent: Int; var updated: Int; var background = false }

enum PlanState: Equatable { case done, active, todo }
struct PlanStep: Equatable { var text: String; var state: PlanState }
struct PermissionOption: Equatable { var id: String; var label: String; var allow: Bool }
struct PermissionRequest: Equatable { var title: String; var detail: String; var options: [PermissionOption]; var chosen: String? = nil }
enum Item: Equatable {
    case user(String), assistant(String), thought(String), plan([PlanStep]), file(String, Int, Int), tool(String), permission(PermissionRequest), note(String)
}
enum TranscriptRow: Equatable { case item(Item, Int), tools([String], Int) }
/// Consecutive tool items collapse into one quiet row (decision 010).
func transcriptRows(_ items: [Item]) -> [TranscriptRow] {
    var out: [TranscriptRow] = [], run: [String] = [], start = 0
    func flush() { if !run.isEmpty { out.append(.tools(run, start)); run = [] } }
    for (i, it) in items.enumerated() {
        if case .tool(let t) = it { if run.isEmpty { start = i }; run.append(t) } else { flush(); out.append(.item(it, i)) }
    }
    flush(); return out
}

/// What the page does with content wider than the screen (NFR, decision 013): nothing ever widens the page. Prose wraps
/// anywhere; a name, title or path is cut with an ellipsis (in the middle where the ending matters); a code block, table
/// or command scrolls sideways inside its own box; a text field scrolls its own text.
enum Fit: Equatable { case wrap, ellipsisTail, ellipsisMiddle, scrollInside, scrollsOwn }
enum Content: CaseIterable { case message, thought, planStep, note, codeBlock, table, command, toolRow, filePath, chatTitle, agentName, address, imageName, fieldText }
func fit(_ c: Content) -> Fit {
    switch c {
    case .message, .thought, .planStep, .note: .wrap
    case .codeBlock, .table, .command: .scrollInside
    case .chatTitle, .agentName: .ellipsisTail
    case .toolRow, .filePath, .address, .imageName: .ellipsisMiddle
    case .fieldText: .scrollsOwn
    }
}
/// A tool row's text in three parts: only the middle part (the first tool, a command or a path) is cut; the count and
/// "and N more" never are.
func toolSummary(_ tools: [String]) -> (lead: String, first: String, tail: String) {
    guard let first = tools.first else { return ("", "", "") }
    return tools.count == 1 ? ("", first, "") : ("\(tools.count) tools: ", first, " and \(tools.count - 1) more")
}
/// The composer's placeholder. A long agent name would make it wrap to several lines and the composer tall, so past 28
/// characters it says "the agent" (the strip above the transcript names the agent).
func composerPlaceholder(agent name: String, answering: Bool) -> String {
    answering ? "Answer the request above, or stop" : name.count <= 28 ? "Message \(name)" : "Message the agent"
}
enum Limits { static let name = 80, url = 2000, token = 4000, title = 48, chats = 200, avatar = 200_000 }
let defaultTitle = "New chat"
let defaultSkillsDir = "/root/.claude/skills"
/// The title a chat gets from its first message: the first line, clipped (decision 004).
func chatTitle(_ text: String) -> String {
    let line = text.components(separatedBy: .newlines).map { $0.trimmingCharacters(in: .whitespaces) }.first { !$0.isEmpty } ?? ""
    if line.isEmpty { return defaultTitle }
    return line.count > Limits.title ? String(line.prefix(Limits.title)).trimmingCharacters(in: .whitespaces) : line
}
func initials(_ name: String) -> String {
    let parts = name.split(separator: " ").prefix(2).compactMap { $0.first.map(String.init) }
    return parts.isEmpty ? "?" : parts.joined().uppercased()
}
func ago(_ minutes: Int) -> String {
    if minutes < 1 { return "now" }
    if minutes < 60 { return "\(minutes) min" }
    if minutes < 24 * 60 { return "\(minutes / 60) h" }
    if minutes < 48 * 60 { return "Yesterday" }
    return "\(minutes / (24 * 60)) d"
}

enum Field: Equatable { case name, picture, url, token, folder, image, command, env, mcp, docker }
struct FormIssue: Equatable { var field: Field; var text: String }

struct AgentForm: Equatable {
    var editing: Int? = nil; var kind: Kind
    var name = ""; var picture: String? = nil
    var url = ""; var token = ""; var hadToken = false; var removeToken = false
    var folder = ""; var command = ""; var image = ""; var skillsDir = defaultSkillsDir; var skills: [String] = []
    var env: [EnvRow] = []; var mcp: [McpServer] = []
    var serverIssue: FormIssue? = nil
    var title: String { editing == nil ? "New \(kind.title) Agent" : "Edit Agent" }
    init(kind: Kind) { self.kind = kind; if kind == .remote { folder = "/" } else if kind == .container { folder = "/workspace" } }
    init(_ a: Agent) {
        editing = a.id; kind = a.kind; name = a.name; picture = a.picture; url = a.url; hadToken = a.hasToken; folder = a.folder
        command = a.command; image = a.image; skillsDir = a.skillsDir; skills = a.skills; env = a.env; mcp = a.mcp
    }
}

let allowedPictureTypes = ["png", "jpg", "jpeg", "webp"]
func pictureIssue(_ file: String) -> String? {
    let ext = file.split(separator: ".").last.map { $0.lowercased() } ?? ""
    return allowedPictureTypes.contains(ext) ? nil : "Choose a PNG, JPEG or WebP picture."
}
/// The first problem with an address, as one sentence; nil when fine or blank (blank only gates the button).
func addressIssue(_ raw: String) -> String? {
    let u = raw.trimmingCharacters(in: .whitespaces)
    if u.isEmpty { return nil }
    if u.count > Limits.url { return "Use \(Limits.url) characters or fewer." }
    let schemes = ["ws://", "wss://"]
    guard let s = schemes.first(where: { u.lowercased().hasPrefix($0) }) else { return "Start with ws:// or wss://, like ws://example.com:5424/acp." }
    let rest = u.dropFirst(s.count), host = rest.split(separator: "/", maxSplits: 1, omittingEmptySubsequences: false).first.map(String.init) ?? ""
    if host.contains("@") { return "Take the user name and password out of the address; put a token in Token instead." }
    if (host.split(separator: ":", omittingEmptySubsequences: false).first.map(String.init) ?? "").isEmpty { return "Add a host after \(s), like example.com:5424/acp." }
    return nil
}
func folderIssue(_ raw: String) -> String? {
    let f = raw.trimmingCharacters(in: .whitespaces)
    if f.isEmpty { return nil }
    return f.hasPrefix("/") ? nil : "Use an absolute folder that starts with /, like /workspace."
}
func envIssue(_ rows: [EnvRow]) -> String? {
    var seen = Set<String>()
    for r in rows {
        let n = r.name.trimmingCharacters(in: .whitespaces)
        if n.isEmpty { if r.keychain ? !(r.service.isEmpty && r.account.isEmpty) : !r.value.isEmpty { return "Give every variable a name." }; continue }
        if !seen.insert(n).inserted { return "There is more than one variable named \(n)." }
        if r.keychain && (r.service.trimmingCharacters(in: .whitespaces).isEmpty || r.account.trimmingCharacters(in: .whitespaces).isEmpty) {
            return "Name the keychain item’s service and account for \(n)."
        }
    }
    return nil
}
func mcpIssue(_ list: [McpServer]) -> String? {
    var seen = Set<String>()
    for s in list {
        let n = s.name.trimmingCharacters(in: .whitespaces)
        if n.isEmpty { return "Give every MCP server a name." }
        if !seen.insert(n).inserted { return "There is more than one MCP server named \(n)." }
        if s.stdio && s.command.trimmingCharacters(in: .whitespaces).isEmpty { return "Add the command that starts \(n)." }
        if !s.stdio {
            let rest = s.url.hasPrefix("https://") ? s.url.dropFirst(8) : s.url.hasPrefix("http://") ? s.url.dropFirst(7) : nil
            let host = rest.flatMap { $0.split(separator: "/", omittingEmptySubsequences: false).first }.flatMap { $0.split(separator: ":", omittingEmptySubsequences: false).first }.map(String.init) ?? ""
            if host.isEmpty { return "Use an http:// or https:// address with a host for \(n), like https://example.com/mcp." }
        }
    }
    return nil
}
/// The first problem, in field order, found without asking the machine or the network. Blank is not an issue here.
func formIssue(_ f: AgentForm) -> FormIssue? {
    if f.name.trimmingCharacters(in: .whitespaces).count > Limits.name { return FormIssue(field: .name, text: "Use \(Limits.name) characters or fewer.") }
    if let p = f.picture, let t = pictureIssue(p) { return FormIssue(field: .picture, text: t) }
    if f.kind == .remote {
        if let t = addressIssue(f.url) { return FormIssue(field: .url, text: t) }
        if f.token.count > Limits.token { return FormIssue(field: .token, text: "Use \(Limits.token) characters or fewer.") }
    }
    if f.kind != .remote, let t = envIssue(f.env) { return FormIssue(field: .env, text: t) }
    if let t = folderIssue(f.folder) { return FormIssue(field: .folder, text: t) }
    if let t = mcpIssue(f.mcp) { return FormIssue(field: .mcp, text: t) }
    return nil
}
func requiredFilled(_ f: AgentForm) -> Bool {
    if f.name.trimmingCharacters(in: .whitespaces).isEmpty { return false }
    switch f.kind {
    case .remote: return !f.url.trimmingCharacters(in: .whitespaces).isEmpty
    case .container: return !f.image.trimmingCharacters(in: .whitespaces).isEmpty && !f.command.trimmingCharacters(in: .whitespaces).isEmpty
    case .program: return !f.command.trimmingCharacters(in: .whitespaces).isEmpty && !f.folder.trimmingCharacters(in: .whitespaces).isEmpty
    }
}
/// Folders that exist on the pretend machine; only a real machine can say, so this is checked at Save.
let machineFolders: Set<String> = ["/Users/sam/Projects", "/Users/sam/Projects/api", "/workspace"]

func deleteChatMessage(_ kind: Kind) -> String {
    kind == .container ? "This also removes the container and the data this chat used. It can’t be undone." : "The conversation is deleted from this list. It can’t be undone."
}
func removeAgentMessage(_ kind: Kind) -> String {
    switch kind {
    case .container: "Its chats, containers and volumes are deleted with it. The image stays."
    case .remote, .program: "Its chats stay readable, but you can’t continue them. Nothing on the agent’s side is changed."
    }
}

enum Col { case sidebar, detail }
enum Alert: Equatable { case deleteChat(Int), stopWork(Int), removeAgent(Int) }
let sampleSkills = ["code-review", "release-notes", "triage"]
let sampleImages = ["ghcr.io/example/coder:1.4", "node:22", "python:3.12"]

let sampleAgents: [Agent] = [
    Agent(id: 1, kind: .container, name: "Claude Code", folder: "/workspace", command: "claude-code-acp", image: "ghcr.io/example/coder:1.4", skills: ["code-review"],
          env: [EnvRow(name: "LOG_LEVEL", value: "info"), EnvRow(name: "GITHUB_TOKEN", keychain: true, service: "github", account: "sam")],
          mcp: [McpServer(name: "docs", stdio: false, url: "https://docs.example.com/mcp")]),
    Agent(id: 2, kind: .remote, name: "Build Bot", url: "ws://build.example.com:5424/acp", hasToken: true, folder: "/"),
    Agent(id: 3, kind: .program, name: "Local Helper", folder: "/Users/sam/Projects", command: "/usr/local/bin/helper-acp", picture: "helper.png"),
]
let sampleChats: [Chat] = [
    Chat(id: 11, title: "Fix the failing login test", agent: 1, updated: 996, background: true),
    Chat(id: 12, title: "Why is the nightly build red?", agent: 2, updated: 985),
    Chat(id: 13, title: "Summarise this week’s pull requests", agent: 3, updated: 940),
    Chat(id: 14, title: "Rename the settings module", agent: 1, updated: 700),
]
let sampleTranscripts: [Int: [Item]] = [
    11: [
        .user("The login test fails on CI but passes locally. Can you find out why?"),
        .thought("The test depends on the clock. CI runs in UTC, so a token that expires at midnight local time may already be expired."),
        .plan([PlanStep(text: "Read the test and the helper it uses", state: .done), PlanStep(text: "Reproduce with TZ=UTC", state: .done),
               PlanStep(text: "Fix the expiry maths", state: .active), PlanStep(text: "Run the suite", state: .todo)]),
        .tool("Read tests/login.test.ts"), .tool("Read src/session.ts"), .tool("Ran TZ=UTC npm test"),
        .assistant("The token’s expiry is computed with **local midnight**. Under UTC it is already in the past, so the test fails.\n\n## Fix\n- Compute expiry from `Date.now()`\n- Keep the one-hour window\n\nI am applying that now."),
        .file("src/session.ts", 6, 3),
        .permission(PermissionRequest(title: "Run npm test?", detail: "npm test", options: [
            PermissionOption(id: "once", label: "Allow Once", allow: true), PermissionOption(id: "always", label: "Always Allow", allow: true),
            PermissionOption(id: "no", label: "Refuse", allow: false)])),
    ],
    12: [.user("Why is the nightly build red?"), .assistant("The `lint` step fails on one unused import in `build/cache.ts`.")],
    14: [.user("Rename the settings module"), .assistant("Done: `settings` is now `preferences`, with imports updated.")],
]

// MARK: Long content (decision 013): data that does not fit, shown by `--keys longcontent`. The default state never has it.
let longAgentName = "The Platform Engineering Release Build And Deployment Assistant For All Our Team"   // exactly the 80-character limit
let longAddress = "ws://build-agents-eu-west-1.internal.example.com:5424/acp/v2/sessions/default-workspace-agent-endpoint-1"
let longImage = "registry.example.com/platform/engineering/release-tools/agent-runtime:2026.11.30-rc2-linux-arm64"
let longCommand = "/usr/local/lib/node_modules/@example/agent-cli/bin/agent-acp --workspace /Users/sam/Projects/platform --verbose"
let longUrl = "https://example.com/an/extremely/long/address/that/has/no/spaces/at/all/and/keeps/going/until/the/end/of/the/line/index.html?utm=1234567890"
let longWord = "AnUnbrokenWordThatHasNoSpacesAtAllAndKeepsGoingPastTheEdgeOfAnyPhoneScreenWithoutEverBreaking"
let longPath = "packages/platform/engineering/release-tools/src/deployment/pipelines/stages/verify/very-long-file-name.test.ts"
let longPermissionCommand = "docker run --rm -it -v $(pwd):/workspace -e API_TOKEN=\"$API_TOKEN\" registry.example.com/platform/tools:latest sh -c 'npm ci && npm test'"
let wideCodeLine = "let result = try await client.send(request, retries: 3, timeout: .seconds(30), headers: [\"X-Trace\": traceID, \"X-Tenant\": tenantID])"
let longAgents: [Agent] = [
    Agent(id: 21, kind: .container, name: longAgentName, folder: "/workspace/platform/engineering/release-tools/with/a/deeply/nested/folder", command: longCommand, image: longImage, skills: ["code-review"],
          env: [EnvRow(name: "AN_UNREASONABLY_LONG_ENVIRONMENT_VARIABLE_NAME", value: longUrl),
                EnvRow(name: "GITHUB_TOKEN", keychain: true, service: "github-enterprise-platform-engineering-service", account: "release-bot-account-with-a-long-name")],
          mcp: [McpServer(name: "a-docs-server-with-a-long-name", stdio: false, url: longUrl)]),
    Agent(id: 22, kind: .remote, name: "Build Bot EU", url: longAddress, hasToken: true, folder: "/"),
]
let longChat = Chat(id: 19, title: chatTitle("Please read \(longUrl) and tell me what changed"), agent: 21, updated: 998)
let longTranscript: [Item] = [
    .user("Please read \(longUrl) and tell me what changed, especially \(longWord)."),
    .thought("Checking \(longUrl) and \(longWord) against the release notes before I answer."),
    .tool("Read \(longPath)"), .tool("Read packages/platform/engineering/release-tools/README.md"),
    .assistant("The page at \(longUrl) lists three changes. The key word is \(longWord).\n\n```\n\(wideCodeLine)\n```\n\n| Name | Owner | Last run | Duration | Result | Notes |\n| --- | --- | --- | --- | --- | --- |\n| nightly-integration | platform | 2026-11-30 02:00 | 41m12s | passed | none |\n\n- Read \(longUrl)\n- The prose around the code and the table still wraps."),
    .tool("Ran TZ=UTC npm test -- --runInBand --coverage --reporters=default --reporters=jest-junit --testPathPattern=packages/platform"),
    .file(longPath, 12, 4),
    .permission(PermissionRequest(title: "Run a command that is far too long to read on one line?", detail: longPermissionCommand, options: [
        PermissionOption(id: "once", label: "Allow Once", allow: true), PermissionOption(id: "always", label: "Always Allow", allow: true),
        PermissionOption(id: "no", label: "Refuse", allow: false)])),
]

@MainActor final class Model: ObservableObject {
    @Published var agents: [Agent] = sampleAgents
    @Published var chats: [Chat] = sampleChats
    @Published var transcripts: [Int: [Item]] = sampleTranscripts
    @Published var openChat: Int?
    @Published var blankAgent: Int?
    @Published var column: Col = .sidebar
    @Published var composer = ""
    @Published var composerError: String?
    @Published var streaming = false
    @Published var form: AgentForm?
    @Published var baseline: AgentForm?
    @Published var picker = false
    @Published var discard = false
    @Published var alert: Alert?
    @Published var menu = false
    @Published var loadFailed = false
    @Published var dockerUp = true
    @Published var dockerAddress = ""
    @Published var thoughtsOpen = false
    @Published var earlier = false
    @Published var drafts: [String: String] = [:]
    @Published var info: Int?
    var now = 1000
    var nextId = 100

    func agent(_ id: Int) -> Agent? { agents.first { $0.id == id } }
    /// Newest used first; the list shows at most 200 (open question: what happens beyond).
    var sortedChats: [Chat] { Array(chats.sorted { $0.updated > $1.updated }.prefix(Limits.chats)) }
    var chat: Chat? { chats.first { $0.id == openChat } }
    var current: Agent? { agent(chat?.agent ?? blankAgent ?? -1) }
    var items: [Item] { openChat.flatMap { transcripts[$0] } ?? [] }
    func agentName(_ c: Chat) -> String { agent(c.agent)?.name ?? "Removed agent" }
    func engineDown(_ k: Kind?) -> Bool { k == .container && !dockerUp }

    var draftKey: String { openChat.map { "c\($0)" } ?? blankAgent.map { "b\($0)" } ?? "" }
    /// Each chat, and each blank chat, keeps its own unsent text.
    func stash() { if !draftKey.isEmpty { drafts[draftKey] = composer.isEmpty ? nil : composer } }
    func startBlank(_ agentId: Int) { stash(); blankAgent = agentId; openChat = nil; column = .detail; composer = drafts["b\(agentId)"] ?? ""; composerError = nil; streaming = false; info = nil }
    func open(_ id: Int) { stash(); openChat = id; blankAgent = nil; column = .detail; composer = drafts["c\(id)"] ?? ""; composerError = nil; streaming = false; info = nil }
    var orphan: Bool { chat != nil && agent(chat!.agent) == nil }
    var waiting: Bool { streaming || pendingPermission }
    func tick() -> Int { now += 1; return now }

    func send() {
        let text = composer.trimmingCharacters(in: .whitespacesAndNewlines)
        if streaming || pendingPermission { return }   // one turn at a time: Stop first
        if text.isEmpty { composer = ""; composerError = "Write something first."; return }
        if engineDown(current?.kind) { composerError = "Docker isn’t running, so this agent can’t start."; return }
        if let a = blankAgent {
            nextId += 1
            chats.append(Chat(id: nextId, title: chatTitle(text), agent: a, updated: tick()))
            transcripts[nextId] = [.user(text)]; drafts["b\(a)"] = nil; openChat = nextId; blankAgent = nil
        } else if let id = openChat, let i = chats.firstIndex(where: { $0.id == id }) {
            chats[i].updated = tick(); transcripts[id, default: []].append(.user(text))
        }
        composer = ""; composerError = nil; streaming = true
    }
    func reply(_ text: String) { streaming = false; if let id = openChat { transcripts[id, default: []].append(.assistant(text)) } }
    /// Stop asks the agent to stop; what it said stays (decision 003 keeps the chat).
    /// A request still waiting is marked as stopped (a proposal; see the index's open questions).
    func stop() {
        guard waiting, let id = openChat else { streaming = false; return }
        if var list = transcripts[id] {
            for i in list.indices { if case .permission(var p) = list[i], p.chosen == nil { p.chosen = "__stopped"; list[i] = .permission(p) } }
            list.append(.note("You stopped the agent.")); transcripts[id] = list
        }
        streaming = false
    }
    /// The agent took the connection but did not answer in time (the limit is an open question).
    func timeout() { streaming = false; if let id = openChat { transcripts[id, default: []].append(.note("The agent didn’t answer in time. Your message is above; send it again to retry.")) } }
    func freshSession() { if let id = openChat { transcripts[id, default: []].append(.note("This chat started afresh: the agent couldn’t reload the earlier conversation.")) } }
    func choosePermission(_ option: String, at index: Int) {
        guard let id = openChat, var list = transcripts[id], list.indices.contains(index), case .permission(var p) = list[index], p.chosen == nil else { return }
        p.chosen = option; list[index] = .permission(p); transcripts[id] = list
    }
    func retry() { loadFailed = false }
    func cancelAlert() { alert = nil }
    var pendingPermission: Bool { items.contains { if case .permission(let p) = $0 { return p.chosen == nil } else { return false } } }

    func requestDeleteChat(_ id: Int) { alert = .deleteChat(id) }
    /// Confirming the delete asks about background work first when the agent holds some.
    func confirmDeleteChat(_ id: Int) {
        if chats.first(where: { $0.id == id })?.background == true { alert = .stopWork(id) } else { deleteChat(id) }
    }
    func deleteChat(_ id: Int) {
        chats.removeAll { $0.id == id }; transcripts[id] = nil; alert = nil; drafts["c\(id)"] = nil
        if openChat == id { openChat = nil; column = .sidebar; streaming = false; composer = "" }
    }
    func removeAgent(_ id: Int) {
        let kind = agent(id)?.kind
        agents.removeAll { $0.id == id }
        if kind == .container { for c in chats where c.agent == id { transcripts[c.id] = nil }; chats.removeAll { $0.agent == id } }
        if blankAgent == id { blankAgent = nil }
        if openChat != nil, chat == nil { openChat = nil }
        alert = nil; form = nil; baseline = nil; column = .sidebar
    }

    // Forms
    func startAdd() { picker = true }
    func chooseType(_ k: Kind) { picker = false; form = AgentForm(kind: k); baseline = form }
    func startEdit(_ id: Int) { guard let a = agent(id) else { return }; form = AgentForm(a); baseline = form; menu = false }
    var dirty: Bool { form != nil && form != baseline }
    var issue: FormIssue? { form.flatMap { formIssue($0) } ?? form?.serverIssue }
    var canSave: Bool { guard let f = form else { return false }; return requiredFilled(f) && formIssue(f) == nil && !engineDown(f.kind) }
    func cancelForm() { if dirty { discard = true } else { closeForm() } }
    func closeForm() { form = nil; baseline = nil; discard = false; picker = false }
    func saveForm() {
        guard var f = form, canSave else { return }
        f.serverIssue = nil
        if f.kind == .program, !machineFolders.contains(f.folder.trimmingCharacters(in: .whitespaces)) {
            form?.serverIssue = FormIssue(field: .folder, text: "There is no folder at \(f.folder) on this machine. Choose one that exists."); return
        }
        let name = f.name.trimmingCharacters(in: .whitespaces)
        var a = Agent(id: f.editing ?? { nextId += 1; return nextId }(), kind: f.kind, name: name, url: f.url.trimmingCharacters(in: .whitespaces),
                      hasToken: !f.token.isEmpty || (f.hadToken && !f.removeToken), folder: f.folder.trimmingCharacters(in: .whitespaces),
                      command: f.command, image: f.image, skillsDir: f.skillsDir, skills: f.skills, env: f.env.filter { !$0.name.isEmpty }, mcp: f.mcp, picture: f.picture)
        if f.kind != .container { a.skills = []; a.image = "" }
        if let i = agents.firstIndex(where: { $0.id == a.id }) { agents[i] = a } else { agents.append(a) }
        closeForm()
    }

    func apply(script: String) {
        for t in script.split(separator: ",").map(String.init) {
            let k = t.split(separator: ":", maxSplits: 1).first.map(String.init) ?? t
            let v = t.contains(":") ? String(t[t.index(after: t.firstIndex(of: ":")!)...]) : ""
            switch k {
            case "chat": open(Int(v) ?? 11)
            case "newchat": startBlank(Int(v) ?? 1)
            case "col": column = v == "detail" ? .detail : .sidebar
            case "empty": agents = []; chats = []; transcripts = [:]; openChat = nil; blankAgent = nil
            case "nochats": chats = []; transcripts = [:]; openChat = nil
            case "loadfail": loadFailed = true
            case "streaming": streaming = true
            case "permission": break
            case "longcontent": agents = sampleAgents + longAgents; chats = sampleChats + [longChat]; transcripts[longChat.id] = longTranscript; open(longChat.id)
            case "orphan": removeAgent(2); open(12)
            case "timeout": streaming = true; timeout()
            case "fresh": freshSession()
            case "stopped": streaming = true; stop()
            case "info": info = Int(v) ?? 1
            case "upto": if let id = openChat, let n = Int(v) { transcripts[id] = Array((transcripts[id] ?? []).prefix(n)) }
            case "thoughts": thoughtsOpen = true
            case "earlier": earlier = true
            case "blank-send": composer = "  "; send()
            case "dockerdown": dockerUp = false
            case "add": picker = true
            case "form": chooseType(Kind(rawValue: v) ?? .remote)
            case "form-error":
                if var f = form { if f.kind == .remote { f.url = "ws://sam:pw@build.example.com/acp" } else if f.kind == .program { f.folder = "projects" } else { f.env = [EnvRow(name: "A", value: "1"), EnvRow(name: "A", value: "2")] }; form = f }
            case "fill":
                guard var f = form else { break }
                f.name = f.kind == .remote ? "Build Bot" : f.kind == .container ? "Claude Code" : "Local Helper"
                switch f.kind {
                case .remote: f.url = "ws://build.example.com:5424/acp"; f.hadToken = f.editing != nil
                case .container: f.image = "ghcr.io/example/coder:1.4"; f.command = "claude-code-acp"; f.skills = ["code-review"]
                    f.env = [EnvRow(name: "LOG_LEVEL", value: "info"), EnvRow(name: "GITHUB_TOKEN", keychain: true, service: "github", account: "sam")]
                case .program: f.command = "/usr/local/bin/helper-acp"; f.folder = "/Users/sam/Projects"
                }
                form = f; baseline = f
            case "form-picture": form?.picture = "logo.svg"
            case "edit": startEdit(Int(v) ?? 1)
            case "edit-dirty": form?.name += " 2"
            case "discard": discard = true
            case "menu": menu = true
            case "delete-chat": alert = .deleteChat(openChat ?? 12)
            case "delete-container-chat": alert = .deleteChat(openChat ?? 14)
            case "stop-bg": alert = .stopWork(11)
            case "remove-agent": alert = .removeAgent(1)
            case "remove-remote": alert = .removeAgent(2)
            default: break
            }
        }
    }
}

// MARK: - Shared building blocks (tokens, navigation bar, rows, alerts), as in the other vaults' prototypes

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
    var header: String?; var footer: String?; var footerError = false; var fill: Color = Color.groupedRow
    @ViewBuilder var content: Content
    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            if let h = header { Text(h.uppercased()).font(T.foot).foregroundStyle(Color.label2).padding(.horizontal, 16).accessibilityAddTraits(.isHeader) }
            VStack(spacing: 0) { content }.background(fill).clipShape(RoundedRectangle(cornerRadius: 10))
            if let f = footer {
                Text(f).font(T.foot).foregroundStyle(footerError ? Color.red : Color.label2).padding(.horizontal, 16)
                    .fixedSize(horizontal: false, vertical: true).accessibilityLabel(footerError ? "Error: \(f)" : f)
            }
        }
    }
}
struct Hairline: View { var inset: CGFloat = 16; var body: some View { Rectangle().fill(Color.sep).frame(height: 0.5).padding(.leading, inset) } }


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

enum Block: Equatable { case heading(Int, String), paragraph(String), bullets([String]), code(String), table(String) }
extension Block { var fit: Fit { switch self { case .code, .table: .scrollInside; default: .wrap } } }
/// A small Markdown block parser for the preview: headings, bullet lists, fenced code, tables, paragraphs.
func blocks(of md: String) -> [Block] {
    var out: [Block] = [], para: [String] = [], items: [String] = [], code: [String] = [], table: [String] = [], inCode = false
    func flush() {
        if !para.isEmpty { out.append(.paragraph(para.joined(separator: " "))); para = [] }
        if !items.isEmpty { out.append(.bullets(items)); items = [] }
        if !table.isEmpty { out.append(.table(table.joined(separator: "\n"))); table = [] }
    }
    for line in md.components(separatedBy: "\n") {
        if line.hasPrefix("```") { if inCode { out.append(.code(code.joined(separator: "\n"))); code = [] } else { flush() }; inCode.toggle(); continue }
        if inCode { code.append(line); continue }
        let t = line.trimmingCharacters(in: .whitespaces)
        if t.isEmpty { flush(); continue }
        if t.hasPrefix("|") { if !para.isEmpty || !items.isEmpty { flush() }; table.append(t); continue }
        if !table.isEmpty { flush() }
        if let h = t.firstIndex(where: { $0 != "#" }), t.hasPrefix("#"), t[h] == " " {
            flush(); out.append(.heading(min(t.distance(from: t.startIndex, to: h), 3), String(t[t.index(after: h)...]))); continue
        }
        if t.hasPrefix("- ") || t.hasPrefix("* ") { if !para.isEmpty { out.append(.paragraph(para.joined(separator: " "))); para = [] }; items.append(String(t.dropFirst(2))); continue }
        if !items.isEmpty { out.append(.bullets(items)); items = [] }
        para.append(t)
    }
    if inCode { out.append(.code(code.joined(separator: "\n"))) }
    flush()
    return out
}

func tileIndex(_ name: String) -> Int { name.unicodeScalars.reduce(0) { ($0 &* 31 &+ Int($1.value)) % 10_007 } % 9 }

// MARK: - Rendered markdown (the detail's reading view and the editor's Preview)

struct MarkdownView: View {
    var text: String
    func inline(_ s: String) -> Text {
        if let a = try? AttributedString(markdown: s, options: .init(interpretedSyntax: .inlineOnlyPreservingWhitespace)) { return Text(a) }
        return Text(s)
    }
    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            ForEach(Array(blocks(of: text).enumerated()), id: \.offset) { _, b in
                switch b {
                case .heading(let l, let s):
                    inline(s).font(l == 1 ? Font.system(size: 22, weight: .bold) : l == 2 ? T.title3 : T.headline).foregroundStyle(Color.label).padding(.top, l == 1 ? 0 : 6)
                        .accessibilityAddTraits(.isHeader)
                case .paragraph(let s): inline(s).font(T.body).foregroundStyle(Color.label).fixedSize(horizontal: false, vertical: true)
                case .bullets(let items):
                    VStack(alignment: .leading, spacing: 6) {
                        ForEach(Array(items.enumerated()), id: \.offset) { _, i in
                            HStack(alignment: .firstTextBaseline, spacing: 8) { Text("•").font(T.body).foregroundStyle(Color.label2); inline(i).font(T.body).foregroundStyle(Color.label).fixedSize(horizontal: false, vertical: true) }
                        }
                    }
                case .code(let s): ScrollBox(text: s)
                case .table(let s): ScrollBox(text: s)
                }
            }
        }.frame(maxWidth: 640, alignment: .leading)   // a readable measure (TYPE-36)
    }
}

/// The monospace line width, to decide whether a box has to scroll (the self-test asserts it).
func monoWidth(_ text: String, size: CGFloat) -> CGFloat {
    let f = NSFont.monospacedSystemFont(ofSize: size, weight: .regular)
    return text.components(separatedBy: "\n").map { ($0 as NSString).size(withAttributes: [.font: f]).width }.max() ?? 0
}
func needsScroll(_ text: String, size: CGFloat, container: CGFloat) -> Bool { monoWidth(text, size: size) > container }
/// A code block, table or command: it keeps its lines and scrolls sideways inside its own box, so a wide line never widens
/// the page (decision 013). ImageRenderer cannot draw a ScrollView, so the render shows the box clipped at its edge with a
/// scroll indicator inside the bottom padding whose length is the share of the line that is visible.
struct ScrollBox: View {
    var text: String; var small = false
    var size: CGFloat { small ? 13 : 15 }
    var pad: CGFloat { small ? 8 : 12 }
    var body: some View {
        let t = Text(text).font(small ? T.monoSmall : T.mono).foregroundStyle(Color.label).fixedSize(horizontal: true, vertical: true)
        Group {
            // The text has zero layout width (it overflows to the right, unclipped) so it cannot widen the page; the box takes the
            // width it is given and clips the text at its edge.
            if renderMode { t.frame(width: 0, alignment: .leading).frame(maxWidth: .infinity, alignment: .leading).clipped() }
            else { ScrollView(.horizontal) { t.padding(.bottom, 4) } }
        }
        .padding(pad).frame(maxWidth: .infinity, alignment: .leading).background(Color.fill4, in: RoundedRectangle(cornerRadius: 8))
        .overlay(alignment: .bottomLeading) {
            if renderMode {
                GeometryReader { g in
                    let visible = g.size.width - 2 * pad
                    if monoWidth(text, size: size) > visible {
                        Capsule().fill(Color.label3).frame(width: max(24, visible * visible / monoWidth(text, size: size)), height: 3).offset(x: pad, y: g.size.height - 6)
                    }
                }
            }
        }
        .accessibilityElement(children: .combine).accessibilityLabel("Scrolls sideways: \(text.components(separatedBy: "\n").first ?? "")")
    }
}

func tileGlyphNS(_ i: Int) -> NSColor { dyn(Tok.glyph(on: Tok.palette[i], .aqua), Tok.glyph(on: Tok.palette[i], .darkAqua)) }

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


// MARK: - Views

/// The banner with an optional Retry (a failed load is something the person can retry, FEED rules).
struct Banner: View {
    var text: String; var retry: (() -> Void)? = nil
    var body: some View {
        HStack(alignment: .top, spacing: 10) {
            Image(systemName: "exclamationmark.triangle.fill").foregroundStyle(Color.red).accessibilityHidden(true)
            Text(text).font(T.sub).foregroundStyle(Color.label).fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 0)
            if let r = retry { Button("Retry", action: r).buttonStyle(.plain).font(T.bodyBold).foregroundStyle(Color.tint).frame(minWidth: 44, minHeight: 44) }
        }.padding(14).background(Color.groupedRow, in: RoundedRectangle(cornerRadius: 14))
        .accessibilityElement(children: .contain).accessibilityLabel("Error: \(text)")
    }
}

/// A round avatar: the chosen picture (a stand-in here) or initials on a colour from the tile palette.
struct Avatar: View {
    var agent: Agent?; var size: CGFloat = 36
    var body: some View {
        let name = agent?.name ?? "?"; let i = tileIndex(name)
        Circle().fill(Color(nsColor: Tok.palette[i])).frame(width: size, height: size)
            .overlay {
                if agent?.picture != nil {
                    Circle().fill(LinearGradient(colors: [Color(nsColor: Tok.palette[(i + 3) % 9]), Color(nsColor: Tok.palette[(i + 5) % 9])], startPoint: .topLeading, endPoint: .bottomTrailing))
                        .overlay(Image(systemName: "photo").font(.system(size: size * 0.4, weight: .semibold)).foregroundStyle(Color.white))
                } else {
                    Text(initials(name)).font(.system(size: max(13, size * 0.42), weight: .bold)).foregroundStyle(Color(nsColor: tileGlyphNS(i)))
                }
            }.accessibilityHidden(true)
    }
}

@MainActor func relative(_ m: Model, _ c: Chat) -> String { ago(m.now - c.updated) }

/// The sidebar: agents (a row each, then Add Agent…), then Chats newest first. A sidebar list with tint pills (NAV-05).
/// The ⓘ button shows details in a popover and never navigates (LIST-08); Edit Agent… is inside it.
struct SidebarColumn: View {
    @ObservedObject var m: Model
    var collapsed: Bool
    func header(_ t: String) -> some View {
        Text(t).font(T.headline).foregroundStyle(Color.label).padding(.horizontal, 24).padding(.top, 22).padding(.bottom, 4).accessibilityAddTraits(.isHeader)
    }
    func agentRow(_ a: Agent) -> some View {
        let on = !collapsed && m.blankAgent == a.id
        return HStack(spacing: 0) {
            Button { m.startBlank(a.id) } label: {
                HStack(spacing: 12) {
                    Avatar(agent: a)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(a.name).font(T.body).foregroundStyle(on ? Color.white : Color.label).lineLimit(1)
                        Text(a.subtitle).font(T.sub).foregroundStyle(on ? Color.white : Color.label2).lineLimit(1).truncationMode(.middle)
                    }
                    Spacer(minLength: 4)
                }.padding(.leading, 12).padding(.vertical, 10).frame(minHeight: 44).contentShape(Rectangle())
            }.buttonStyle(.plain).accessibilityLabel("\(a.name), \(a.kind.title) agent, \(a.subtitle). Starts a new chat.")
            .accessibilityAddTraits(on ? [.isButton, .isSelected] : .isButton)
            Button { m.info = m.info == a.id ? nil : a.id } label: {
                Image(systemName: "info.circle").font(.system(size: 19)).foregroundStyle(on ? Color.white : Color.tint).frame(width: 44, height: 44).contentShape(Rectangle())
            }.buttonStyle(.plain).accessibilityLabel("Details of \(a.name)")
        }.background(on ? Color.tintFill : Color.clear, in: RoundedRectangle(cornerRadius: 10))
    }
    func chatRow(_ c: Chat) -> some View {
        let on = !collapsed && m.openChat == c.id
        return Button { m.open(c.id) } label: {
            HStack(spacing: 12) {
                Image(systemName: "bubble.left").font(.system(size: 17)).frame(width: 36).foregroundStyle(on ? Color.white : Color.tint).accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 2) {
                    Text(c.title).font(T.body).foregroundStyle(on ? Color.white : Color.label).lineLimit(1).truncationMode(.tail)
                    Text(m.agentName(c)).font(T.sub).foregroundStyle(on ? Color.white : Color.label2).lineLimit(1)
                }
                Spacer(minLength: 4)
                if c.background { Image(systemName: "gearshape.2").font(.system(size: 13)).foregroundStyle(on ? Color.white : Color.label2).accessibilityHidden(true) }
                Text(relative(m, c)).font(T.foot).foregroundStyle(on ? Color.white : Color.label2).lineLimit(1)
                if collapsed { Image(systemName: "chevron.right").font(.system(size: 13, weight: .semibold)).foregroundStyle(Color.label3) }
            }.padding(.horizontal, 12).padding(.vertical, 10).frame(minHeight: 44).contentShape(Rectangle()).background(on ? Color.tintFill : Color.clear, in: RoundedRectangle(cornerRadius: 10))
        }.buttonStyle(.plain).accessibilityLabel("\(c.title), \(m.agentName(c)), \(relative(m, c))\(c.background ? ", working in the background" : "")")
        .accessibilityAddTraits(on ? [.isButton, .isSelected] : .isButton)
    }
    func details(_ a: Agent) -> some View {
        let chatsCount = m.chats.filter { $0.agent == a.id }.count
        func line(_ k: String, _ v: String) -> some View {
            HStack(alignment: .firstTextBaseline) { Text(k).font(T.sub).foregroundStyle(Color.label2); Spacer(minLength: 8); Text(v).font(T.sub).foregroundStyle(Color.label).lineLimit(1).truncationMode(.middle) }.padding(.horizontal, 16).frame(minHeight: 36)
        }
        return VStack(spacing: 0) {
            Text(a.name).font(T.headline).foregroundStyle(Color.label).padding(.top, 12).padding(.bottom, 4)
            line("Type", a.kind.title)
            line(a.kind == .remote ? "Address" : a.kind == .container ? "Image" : "Command", a.kind == .container ? a.image : a.kind == .remote ? a.url : a.command)
            line("Work folder", a.folder.isEmpty ? "None" : a.folder)
            line("Chats", "\(chatsCount)")
            Rectangle().fill(Color.sep).frame(height: 0.5).padding(.top, 4)
            Button { m.startEdit(a.id) } label: { HStack { Text("Edit Agent…").font(T.body).foregroundStyle(Color.tint); Spacer(); Image(systemName: "pencil").foregroundStyle(Color.tint) }.padding(.horizontal, 16).frame(minHeight: 44).contentShape(Rectangle()) }.buttonStyle(.plain)
        }.frame(width: 290).background(Color.elevated, in: RoundedRectangle(cornerRadius: 14)).compositingGroup()
        .shadow(color: .black.opacity(0.2), radius: 20, y: 10).overlay(RoundedRectangle(cornerRadius: 14).stroke(Color.sep, lineWidth: 0.5))
        .accessibilityElement(children: .contain)
    }
    var body: some View {
        VStack(spacing: 0) {
            NavBar(title: "")
            Text("Agents").font(T.largeTitle).foregroundStyle(Color.label).frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, 24).padding(.bottom, 4).accessibilityAddTraits(.isHeader)
            if m.loadFailed {
                Banner(text: "Agents didn’t load. Check that the host is running.", retry: { m.retry() }).padding(.horizontal, 16).padding(.top, 8)
                Spacer()
            } else {
                Scroller {
                    VStack(alignment: .leading, spacing: 0) {
                        VStack(spacing: 2) {
                            ForEach(m.agents) { agentRow($0) }
                            Button { m.startAdd() } label: {
                                HStack(spacing: 12) {
                                    Image(systemName: "plus.circle.fill").font(.system(size: 22)).foregroundStyle(Color.tint).frame(width: 36)
                                    Text("Add Agent…").font(T.body).foregroundStyle(Color.tint)
                                    Spacer()
                                }.padding(.leading, 12).frame(minHeight: 44).contentShape(Rectangle())
                            }.buttonStyle(.plain).keyboardShortcut("n", modifiers: .command)
                        }.padding(.horizontal, 12)
                        header("Chats")
                        VStack(spacing: 2) {
                            if m.sortedChats.isEmpty {
                                Text("No Chats").font(T.body).foregroundStyle(Color.label2).frame(maxWidth: .infinity, minHeight: 44).accessibilityLabel("No chats yet")
                            } else { ForEach(m.sortedChats) { chatRow($0) } }
                        }.padding(.horizontal, 12)
                    }.padding(.bottom, 24)
                }
            }
        }.background(Color.grouped)
        .overlay(alignment: .topTrailing) {
            if let id = m.info, let i = m.agents.firstIndex(where: { $0.id == id }) {
                ZStack(alignment: .topTrailing) {
                    Color.clear.contentShape(Rectangle()).onTapGesture { m.info = nil }.accessibilityHidden(true)
                    details(m.agents[i]).padding(.top, 150 + 58 * CGFloat(i)).padding(.trailing, 14)
                }
            }
        }
    }
}

/// The chat: header, transcript, composer; or an empty state.
struct DetailColumn: View {
    @ObservedObject var m: Model
    var collapsed: Bool

    @ViewBuilder func rowView(_ r: TranscriptRow) -> some View {
        switch r {
        case .tools(let list, _): ToolsRow(tools: list)
        case .item(let it, let idx):
            switch it {
            case .user(let t):
                HStack { Spacer(minLength: 56)
                    Text(t).font(T.body).foregroundStyle(Color.white).fixedSize(horizontal: false, vertical: true).padding(.horizontal, 14).padding(.vertical, 9).background(Color.tintFill, in: RoundedRectangle(cornerRadius: 18))
                        .textSelection(.enabled)
                }.accessibilityLabel("You: \(t)")
            case .assistant(let t): MarkdownView(text: t).frame(maxWidth: .infinity, alignment: .leading).textSelection(.enabled)
            case .thought(let t):
                VStack(alignment: .leading, spacing: 4) {
                    Label("Thought", systemImage: "lightbulb").font(T.foot).foregroundStyle(Color.label2)
                    Text(t).font(T.sub).foregroundStyle(Color.label2).fixedSize(horizontal: false, vertical: true)
                }.frame(maxWidth: .infinity, alignment: .leading).accessibilityElement(children: .combine)
            case .note(let t):
                Text(t).font(T.foot).foregroundStyle(Color.label2).multilineTextAlignment(.center).frame(maxWidth: .infinity).fixedSize(horizontal: false, vertical: true)
            case .plan(let steps):
                Section_(fill: Color.grouped) {
                    Text("PLAN").font(T.foot).foregroundStyle(Color.label2).padding(.horizontal, 16).padding(.top, 10).accessibilityAddTraits(.isHeader)
                    ForEach(Array(steps.enumerated()), id: \.offset) { i, s in
                        HStack(spacing: 12) {
                            Image(systemName: s.state == .done ? "checkmark.circle.fill" : s.state == .active ? "circle.dotted" : "circle").foregroundStyle(s.state == .todo ? Color.label2 : Color.tint).frame(width: 24)
                            Text(s.text).font(T.body).foregroundStyle(s.state == .todo ? Color.label2 : Color.label).fixedSize(horizontal: false, vertical: true)
                            Spacer(minLength: 0)
                        }.padding(.horizontal, 16).padding(.vertical, 8).frame(minHeight: 44).accessibilityElement(children: .combine)
                            .accessibilityLabel("\(s.text), \(s.state == .done ? "done" : s.state == .active ? "in progress" : "to do")")
                        if i < steps.count - 1 { Hairline(inset: 52) }
                    }
                }
            case .file(let p, let a, let d):
                HStack(spacing: 12) {
                    Image(systemName: "doc.badge.gearshape").foregroundStyle(Color.tint).frame(width: 24)
                    Text(p).font(T.monoSmall).foregroundStyle(Color.label).lineLimit(1).truncationMode(.middle)
                    Spacer(minLength: 4)
                    Text("+\(a) −\(d)").font(T.foot).monospacedDigit().foregroundStyle(Color.label2).fixedSize()
                }.padding(.horizontal, 16).frame(minHeight: 44).background(Color.grouped, in: RoundedRectangle(cornerRadius: 10))
                    .accessibilityElement(children: .combine).accessibilityLabel("Changed \(p), \(a) added, \(d) removed")
            case .permission(let p): PermissionCard(m: m, p: p, index: idx)
            case .tool(let t): ToolsRow(tools: [t])
            }
        }
    }

    var composerView: some View {
        VStack(alignment: .leading, spacing: 6) {
            if let e = m.composerError { Text(e).font(T.foot).foregroundStyle(Color.red).padding(.horizontal, 20).accessibilityLabel("Error: \(e)") }
            HStack(alignment: .bottom, spacing: 8) {
                let name = m.current?.name ?? "agent"
                let placeholder = composerPlaceholder(agent: name, answering: m.pendingPermission && !m.streaming)
                Group {
                    if renderMode { Text(m.composer.trimmingCharacters(in: .whitespaces).isEmpty ? placeholder : m.composer).font(T.body).foregroundStyle(m.composer.trimmingCharacters(in: .whitespaces).isEmpty ? Color.label2 : Color.label).frame(maxWidth: .infinity, alignment: .leading) }
                    else { TextField(placeholder, text: $m.composer, axis: .vertical).textFieldStyle(.plain).font(T.body).lineLimit(1...5).onSubmit { m.send() }.accessibilityLabel("Message") }
                }.padding(.horizontal, 14).padding(.vertical, 10).frame(minHeight: 44).background(Color.fill4, in: RoundedRectangle(cornerRadius: 22))
                if m.waiting {
                    Button { m.stop() } label: { Image(systemName: "stop.circle.fill").font(.system(size: 32)).foregroundStyle(Color.tint).frame(width: 44, height: 44) }
                        .buttonStyle(.plain).accessibilityLabel("Stop").keyboardShortcut(".", modifiers: .command)
                } else {
                    Button { m.send() } label: { Image(systemName: "arrow.up.circle.fill").font(.system(size: 32)).foregroundStyle(Color.tint).frame(width: 44, height: 44) }
                        .buttonStyle(.plain).accessibilityLabel("Send")
                }
            }.padding(.horizontal, 12)
        }.padding(.vertical, 8).background(Color.elevated)
    }

    func transcript() -> some View {
        ChatScroller {
            VStack(alignment: .leading, spacing: 14) {
                if m.earlier { Label("Show Earlier Messages", systemImage: "arrow.up.circle").font(T.sub).foregroundStyle(Color.tint).frame(maxWidth: .infinity) }
                ForEach(Array(transcriptRows(m.items).enumerated()), id: \.offset) { _, r in rowView(r) }
                if m.streaming { Label("Working…", systemImage: "ellipsis").font(T.sub).foregroundStyle(Color.label2).accessibilityLabel("The agent is working") }
            }.padding(.horizontal, 16).padding(.vertical, 16).frame(maxWidth: .infinity, alignment: .leading)
        }.background(Color.elevated)
    }
    func strip(_ a: Agent?) -> some View {
        HStack(spacing: 8) {
            Avatar(agent: a, size: 24)
            Text(a.map { "\($0.name) · \($0.kind.title)" } ?? "Removed agent").font(T.foot).foregroundStyle(Color.label2).lineLimit(1)
            Spacer()
        }.padding(.horizontal, 16).frame(height: 32).background(Color.elevated)
    }
    var menuItems: [MenuItem] {
        var items: [MenuItem] = []
        if let a = m.current { items.append(MenuItem(title: "Edit Agent…", symbol: "info.circle") { m.startEdit(a.id) }) }
        if m.openChat != nil { items.append(MenuItem(title: "Delete Chat", symbol: "trash", danger: true) { if let id = m.openChat { m.requestDeleteChat(id) } }) }
        return items
    }
    var back: [BarItem] { collapsed ? [BarItem(title: "‹ Agents", label: "Agents", action: { m.column = .sidebar })] : [] }

    var body: some View {
        VStack(spacing: 0) {
            if m.orphan, let c = m.chat {
                NavBar(title: c.title, leading: back, trailing: [BarItem(symbol: "ellipsis.circle", label: "More for chat", action: { m.menu = true })])
                strip(nil)
                Divider()
                transcript()
                Divider()
                Text("This agent was removed, so this chat can’t continue. You can still read it or delete it.").font(T.foot).foregroundStyle(Color.label2).multilineTextAlignment(.center)
                    .padding(.horizontal, 20).padding(.vertical, 14).frame(maxWidth: .infinity).background(Color.elevated)
            } else if let a = m.current {
                NavBar(title: m.chat?.title ?? defaultTitle, leading: back, trailing: [BarItem(symbol: "ellipsis.circle", label: "More for chat", action: { m.menu = true })])
                strip(a)
                Divider()
                if m.openChat == nil {
                    EmptyState(symbol: "bubble.left.and.text.bubble.right", title: "Start a Chat", message: "Ask \(a.name) a question or describe a task. The chat is saved when you send the first message.")
                } else { transcript() }
                if m.engineDown(a.kind) { Divider(); EngineDown(m: m) } else { Divider(); composerView }
            } else {
                NavBar(title: "", leading: back)
                if m.loadFailed {
                    EmptyState(symbol: "exclamationmark.triangle", title: "Nothing to Show", message: "Agents and chats didn’t load. Use Retry.")
                } else if m.agents.isEmpty {
                    EmptyState(symbol: "person.crop.circle.badge.questionmark", title: "No Chat Open", message: "Add an agent to chat with: one at its ACP address, one in a container, or a program on this machine.", action: ("Add Agent", { m.startAdd() }))
                } else {
                    EmptyState(symbol: "bubble.left.and.bubble.right", title: "No Chat Open", message: "Pick an agent in the sidebar to start a chat.")
                }
            }
        }
        .background(Color.elevated)
        .overlay(alignment: .topTrailing) {
            if m.menu { PullDown(items: menuItems, dismiss: { m.menu = false }).padding(.top, 50).padding(.trailing, 12) }
        }
    }
}

struct ToolsRow: View {
    var tools: [String]
    var body: some View {
        let sm = toolSummary(tools)
        HStack(spacing: 8) {
            Image(systemName: "wrench.and.screwdriver").font(.system(size: 13)).foregroundStyle(Color.label2)
            Group {
                if tools.count == 1 { Text(sm.first).lineLimit(1).truncationMode(.middle) }
                else {   // whole when it fits; otherwise the first tool is cut in the middle and "and N more" stays
                    ViewThatFits(in: .horizontal) {
                        Text(sm.lead + sm.first + sm.tail).lineLimit(1).fixedSize(horizontal: true, vertical: false)
                        HStack(spacing: 0) { Text(sm.lead).fixedSize(); Text(sm.first).lineLimit(1).truncationMode(.middle); Text(sm.tail).fixedSize() }
                    }
                }
            }.font(T.foot).foregroundStyle(Color.label2)
            Spacer(minLength: 0)
        }.frame(minHeight: 28).accessibilityElement(children: .combine).accessibilityLabel(tools.count == 1 ? "Tool: \(tools[0])" : "\(tools.count) tools")
    }
}

/// One prominent button per view (CTRL-02): the first allowing option is filled, other allowing options are grey, a refusal is plain.
struct PermissionCard: View {
    @ObservedObject var m: Model; var p: PermissionRequest; var index: Int
    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Label(p.title, systemImage: "hand.raised").font(T.headline).foregroundStyle(Color.label)
            ScrollBox(text: p.detail, small: true)
            if let c = p.chosen {
                Text(c == "__stopped" ? "Stopped before you answered." : "You chose \(p.options.first { $0.id == c }?.label ?? c).").font(T.sub).foregroundStyle(Color.label2)
            } else {
                let firstAllow = p.options.first { $0.allow }?.id
                VStack(spacing: 8) {
                    ForEach(p.options, id: \.id) { o in
                        let primary = o.id == firstAllow
                        Button { m.choosePermission(o.id, at: index) } label: {
                            Text(o.label).font(primary ? T.bodyBold : T.body).foregroundStyle(primary ? Color.white : o.allow ? Color.label : Color.tint).frame(maxWidth: .infinity, minHeight: 44)
                                .background(primary ? Color.tintFill : o.allow ? Color.fill3 : Color.clear, in: RoundedRectangle(cornerRadius: 12))
                        }.buttonStyle(.plain)
                    }
                }
            }
        }.padding(14).frame(maxWidth: 520, alignment: .leading).background(Color.grouped, in: RoundedRectangle(cornerRadius: 14))
            .accessibilityElement(children: .contain)
    }
}

/// Anchors a transcript to its newest end (the live window scrolls there).
struct ChatScroller<Content: View>: View {
    @ViewBuilder var content: Content
    var body: some View {
        if renderMode { Color.clear.frame(maxWidth: .infinity, maxHeight: .infinity).overlay(alignment: .bottom) { content.fixedSize(horizontal: false, vertical: true) }.clipped().mask(VStack(spacing: 0) { LinearGradient(colors: [.clear, .black], startPoint: .top, endPoint: .bottom).frame(height: 28); Rectangle() }) }
        else { ScrollViewReader { r in ScrollView { content; Color.clear.frame(height: 1).id("end") }.onAppear { r.scrollTo("end", anchor: .bottom) } } }
    }
}

/// Docker is unreachable: in place of the composer, so the transcript stays readable (story 017). A field takes another address.
struct EngineDown: View {
    @ObservedObject var m: Model
    var body: some View {
        VStack(spacing: 10) {
            Label("Docker Isn’t Running", systemImage: "shippingbox").font(T.headline).foregroundStyle(Color.label)
            Text("This agent runs in a container, so it needs Docker. Start Docker, or enter the address of another Docker engine.").font(T.sub).foregroundStyle(Color.label2).multilineTextAlignment(.center).fixedSize(horizontal: false, vertical: true)
            HStack {
                if renderMode { Text(m.dockerAddress.isEmpty ? "tcp://docker.example.com:2375" : m.dockerAddress).font(T.body).foregroundStyle(Color.label2).frame(maxWidth: .infinity, alignment: .leading) }
                else { TextField("tcp://docker.example.com:2375", text: $m.dockerAddress).textFieldStyle(.plain).font(T.body).accessibilityLabel("Docker address") }
            }.padding(.horizontal, 12).frame(minHeight: 44).background(Color.fill4, in: RoundedRectangle(cornerRadius: 10)).frame(maxWidth: 360)
            Button("Try Again") { m.dockerUp = true }.buttonStyle(FilledStyle())
            Text("Remote and program agents never need Docker.").font(T.foot).foregroundStyle(Color.label2)
        }.padding(16).frame(maxWidth: .infinity).background(Color.elevated).accessibilityElement(children: .contain)
    }
}

/// A pull-down menu; --render draws only its label (ImageRenderer cannot draw AppKit menus).
struct PullMenu<Label: View, Content: View>: View {
    @ViewBuilder var content: Content; @ViewBuilder var label: Label
    var body: some View {
        if renderMode { label } else { Menu { content } label: { label }.menuStyle(.borderlessButton).menuIndicator(.hidden) }
    }
}

// MARK: - Sheets: type picker and the agent form

struct TypePicker: View {
    @ObservedObject var m: Model
    var body: some View {
        VStack(spacing: 0) {
            NavBar(title: "Add Agent", leading: [BarItem(title: "Cancel", label: "Cancel", shortcut: (.escape, []), action: { m.picker = false })])
            VStack(alignment: .leading, spacing: 8) {
                Section_(header: "Where does the agent run?", footer: "The type can’t be changed later.") {
                    ForEach(Array(Kind.allCases.enumerated()), id: \.element) { i, k in
                        Button { m.chooseType(k) } label: {
                            HStack(spacing: 12) {
                                Image(systemName: k.symbol).font(.system(size: 14, weight: .semibold)).foregroundStyle(Color(nsColor: tileGlyphNS([8, 4, 3][i]))).frame(width: 29, height: 29)
                                    .background(Color(nsColor: Tok.palette[[8, 4, 3][i]]), in: RoundedRectangle(cornerRadius: 6)).accessibilityHidden(true)
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(k.title).font(T.body).foregroundStyle(Color.label)
                                    Text(k.blurb).font(T.sub).foregroundStyle(Color.label2).fixedSize(horizontal: false, vertical: true)
                                }
                                Spacer(minLength: 4)
                                Image(systemName: "chevron.right").font(.system(size: 13, weight: .semibold)).foregroundStyle(Color.label3)
                            }.padding(.horizontal, 16).padding(.vertical, 10).frame(minHeight: 44).contentShape(Rectangle())
                        }.buttonStyle(.plain).accessibilityLabel("\(k.title). \(k.blurb)")
                        if i < 2 { Hairline(inset: 57) }
                    }
                }
            }.padding(16)
        }.background(Color.grouped, in: RoundedRectangle(cornerRadius: 14)).shadow(color: .black.opacity(0.2), radius: 20, y: 10)
    }
}

struct FormView: View {
    @ObservedObject var m: Model
    @Binding var f: AgentForm
    func field(_ label: String, _ text: Binding<String>, _ placeholder: String, _ a11y: String, mono: Bool = false, secure: Bool = false, invalid: Bool = false) -> some View {
        HStack(spacing: 12) {
            Text(label).font(T.body).foregroundStyle(Color.label).frame(width: 104, alignment: .leading)
            if renderMode {
                let shown = secure && !text.wrappedValue.isEmpty ? String(repeating: "•", count: min(text.wrappedValue.count, 12)) : text.wrappedValue
                Text(shown.isEmpty ? placeholder : shown).font(mono ? T.mono : T.body).foregroundStyle(shown.isEmpty ? Color.label2 : invalid ? Color.red : Color.label).lineLimit(1).truncationMode(.middle).frame(maxWidth: .infinity, alignment: .leading)
            } else if secure { SecureField(placeholder, text: text).textFieldStyle(.plain).font(T.body).accessibilityLabel(a11y) }
            else { TextField(placeholder, text: text).textFieldStyle(.plain).font(mono ? T.mono : T.body).accessibilityLabel(a11y) }
        }.padding(.horizontal, 16).frame(minHeight: 44)
    }
    func footer(_ fields: [Field], _ plain: String? = nil) -> (String?, Bool) {
        if let i = m.issue, fields.contains(i.field) { return (i.text, true) }
        return (plain, false)
    }
    func envSection(_ plain: String) -> some View {
        let (ft, fe) = footer([.env], plain)
        return Section_(header: "Environment", footer: ft, footerError: fe) {
            ForEach(Array(f.env.enumerated()), id: \.offset) { i, r in
                VStack(spacing: 0) {
                    HStack(spacing: 8) {
                        if renderMode { Text(r.name.isEmpty ? "NAME" : r.name).font(T.monoSmall).foregroundStyle(r.name.isEmpty ? Color.label2 : Color.label).lineLimit(1).truncationMode(.middle).frame(width: 112, alignment: .leading) }
                        else { TextField("NAME", text: $f.env[i].name).textFieldStyle(.plain).font(T.monoSmall).frame(width: 112).accessibilityLabel("Variable name") }
                        if r.keychain && !renderMode {
                            HStack(spacing: 6) {
                                Image(systemName: "key.fill").foregroundStyle(Color.label2).accessibilityHidden(true)
                                TextField("Service", text: $f.env[i].service).textFieldStyle(.plain).font(T.sub).accessibilityLabel("Keychain service")
                                TextField("Account", text: $f.env[i].account).textFieldStyle(.plain).font(T.sub).accessibilityLabel("Keychain account")
                            }.frame(maxWidth: .infinity, alignment: .leading)
                        } else if r.keychain {
                            Label(r.service.isEmpty ? "Keychain item" : "\(r.service) / \(r.account)", systemImage: "key.fill").font(T.sub).foregroundStyle(Color.label2).lineLimit(1).frame(maxWidth: .infinity, alignment: .leading)
                        } else if renderMode { Text(r.value.isEmpty ? "Value" : r.value).font(T.sub).foregroundStyle(r.value.isEmpty ? Color.label2 : Color.label).lineLimit(1).truncationMode(.middle).frame(maxWidth: .infinity, alignment: .leading) }
                        else { TextField("Value", text: $f.env[i].value).textFieldStyle(.plain).font(T.sub).accessibilityLabel("Value") }
                        Button { f.env.remove(at: i) } label: { Image(systemName: "minus.circle.fill").foregroundStyle(Color.red).frame(width: 44, height: 44) }.buttonStyle(.plain).accessibilityLabel("Remove variable")
                    }.padding(.leading, 16).frame(minHeight: 44)
                    Hairline()
                }
            }
            PullMenu {
                Button("Typed Value") { f.env.append(EnvRow()) }
                Button("Keychain Item") { f.env.append(EnvRow(keychain: true)) }
            } label: { HStack { Image(systemName: "plus.circle.fill"); Text("Add Variable"); Spacer() }.font(T.body).foregroundStyle(Color.tint).padding(.horizontal, 16).frame(minHeight: 44) }
        }
    }
    func mcpSection() -> some View {
        let (ft, fe) = footer([.mcp], "Tools the agent can use in this chat, started or reached when a chat connects.")
        return Section_(header: "MCP Servers", footer: ft, footerError: fe) {
            ForEach(Array(f.mcp.enumerated()), id: \.offset) { i, s in
                VStack(spacing: 0) {
                    HStack(spacing: 10) {
                        Image(systemName: s.stdio ? "terminal" : "network").foregroundStyle(Color.label2).frame(width: 24)
                        if renderMode {
                            VStack(alignment: .leading, spacing: 2) {
                                Text(s.name.isEmpty ? "Name" : s.name).font(T.body).foregroundStyle(s.name.isEmpty ? Color.label2 : Color.label)
                                Text(s.stdio ? (s.command.isEmpty ? "Command" : "\(s.command) \(s.args)") : s.url).font(T.sub).foregroundStyle(Color.label2).lineLimit(1).truncationMode(.middle)
                            }
                        } else {
                            VStack(alignment: .leading, spacing: 2) {
                                TextField("Name", text: $f.mcp[i].name).textFieldStyle(.plain).font(T.body).accessibilityLabel("MCP server name")
                                if s.stdio {
                                    TextField("Command", text: $f.mcp[i].command).textFieldStyle(.plain).font(T.sub).accessibilityLabel("MCP command")
                                    TextField("Arguments", text: $f.mcp[i].args).textFieldStyle(.plain).font(T.sub).accessibilityLabel("MCP arguments")
                                } else { TextField("https://example.com/mcp", text: $f.mcp[i].url).textFieldStyle(.plain).font(T.sub).accessibilityLabel("MCP address") }
                            }
                        }
                        Spacer(minLength: 4)
                        Button { f.mcp.remove(at: i) } label: { Image(systemName: "minus.circle.fill").foregroundStyle(Color.red).frame(width: 44, height: 44) }.buttonStyle(.plain).accessibilityLabel("Remove \(s.name)")
                    }.padding(.leading, 16).padding(.vertical, 10).frame(minHeight: 44)
                    Hairline(inset: 50)
                }
            }
            PullMenu {
                Button("Program (stdio)") { f.mcp.append(McpServer(name: "server\(f.mcp.count + 1)", stdio: true, command: "npx")) }
                Button("Web Address (http)") { f.mcp.append(McpServer(name: "server\(f.mcp.count + 1)", stdio: false, url: "https://")) }
            } label: { HStack { Image(systemName: "plus.circle.fill"); Text("Add MCP Server"); Spacer() }.font(T.body).foregroundStyle(Color.tint).padding(.horizontal, 16).frame(minHeight: 44) }
        }
    }
    var body: some View {
        let identity = footer([.name, .picture])
        VStack(alignment: .leading, spacing: 24) {
            Section_(footer: identity.0, footerError: identity.1) {
                field("Name", $f.name, "Required", "Agent name", invalid: m.issue?.field == .name)
                Hairline()
                HStack(spacing: 12) {
                    Text("Picture").font(T.body).foregroundStyle(Color.label).frame(width: 104, alignment: .leading)
                    if let pic = f.picture { Text(pic).font(T.body).foregroundStyle(m.issue?.field == .picture ? Color.red : Color.label2).lineLimit(1).truncationMode(.tail) }
                    Spacer()
                    Button { f.picture = f.picture == nil ? "avatar.png" : nil } label: { Text(f.picture == nil ? "Choose…" : "Remove").lineLimit(1).fixedSize() }.buttonStyle(.plain).font(T.body).foregroundStyle(f.picture == nil ? Color.tint : Color.red).frame(minWidth: 44, minHeight: 44).layoutPriority(1)
                }.padding(.horizontal, 16).frame(minHeight: 44)
            }
            switch f.kind {
            case .remote:
                let u = footer([.url, .token], "Where the agent listens, like ws://example.com:5424/acp. Tokens are kept in the keychain.")
                Section_(header: "Connection", footer: u.0, footerError: u.1) {
                    field("Address", $f.url, "ws://example.com:5424/acp", "Agent address", mono: true, invalid: m.issue?.field == .url)
                    Hairline()
                    field("Token", $f.token, f.hadToken && !f.removeToken ? "Unchanged" : "None", "Token", secure: true, invalid: m.issue?.field == .token)
                    if f.hadToken && !f.removeToken {
                        Hairline()
                        Button { f.removeToken = true } label: { Text("Remove Token").font(T.body).foregroundStyle(Color.red).frame(maxWidth: .infinity, alignment: .leading).padding(.horizontal, 16).frame(minHeight: 44).contentShape(Rectangle()) }.buttonStyle(.plain)
                    }
                }
            case .container:
                if !m.dockerUp { DockerNote() }
                let c = footer([.image, .command], "The command starts the agent inside the container.")
                Section_(header: "Container", footer: c.0, footerError: c.1) {
                    HStack(spacing: 12) {
                        Text("Image").font(T.body).foregroundStyle(Color.label).frame(width: 104, alignment: .leading)
                        if renderMode { Text(f.image.isEmpty ? "Choose or type" : f.image).font(T.mono).foregroundStyle(f.image.isEmpty ? Color.label2 : Color.label).lineLimit(1).truncationMode(.middle).frame(maxWidth: .infinity, alignment: .leading) }
                        else { TextField("Choose or type", text: $f.image).textFieldStyle(.plain).font(T.mono).accessibilityLabel("Image") }
                        PullMenu { ForEach(sampleImages, id: \.self) { i in Button(i) { f.image = i } } } label: { Image(systemName: "chevron.up.chevron.down").foregroundStyle(Color.tint).frame(width: 44, height: 44) }
                            .accessibilityLabel("Choose an image from Docker")
                    }.padding(.leading, 16).frame(minHeight: 44)
                    Hairline()
                    field("Command", $f.command, "Required", "Command", mono: true)
                }
                envSection("Typed values, or an item from the keychain.")
                let s = footer([.folder], "Where the agent starts in its container.")
                Section_(header: "Workspace", footer: s.0, footerError: s.1) { field("Work Folder", $f.folder, "/workspace", "Work folder", mono: true, invalid: m.issue?.field == .folder) }
                Section_(header: "Skills", footer: "Chosen from the Skills app. They are placed in \(f.skillsDir) in the container.") {
                    field("Folder", $f.skillsDir, defaultSkillsDir, "Skills folder", mono: true)
                    ForEach(Array(sampleSkills.enumerated()), id: \.element) { i, s in
                        Hairline()
                        Button { if f.skills.contains(s) { f.skills.removeAll { $0 == s } } else { f.skills.append(s) } } label: {
                            HStack { Text(s).font(T.body).foregroundStyle(Color.label); Spacer(); if f.skills.contains(s) { Image(systemName: "checkmark").foregroundStyle(Color.tint) } }
                                .padding(.horizontal, 16).frame(minHeight: 44).contentShape(Rectangle())
                        }.buttonStyle(.plain).accessibilityAddTraits(f.skills.contains(s) ? [.isButton, .isSelected] : .isButton)
                    }
                }
                mcpSection()
            case .program:
                let c = footer([.command], "The program is started on this machine for each chat.")
                Section_(header: "Program", footer: c.0, footerError: c.1) { field("Command", $f.command, "Required", "Command", mono: true, invalid: m.issue?.field == .command) }
                envSection("Typed values, or an item from the keychain.")
                let s = footer([.folder], "The folder must already exist.")
                Section_(header: "Workspace", footer: s.0, footerError: s.1) { field("Work Folder", $f.folder, "Required", "Work folder", mono: true, invalid: m.issue?.field == .folder) }
                mcpSection()
            }
            if f.kind == .remote {
                let s = footer([.folder], "Where the agent should work on its side.")
                Section_(header: "Workspace", footer: s.0, footerError: s.1) { field("Work Folder", $f.folder, "/", "Work folder", mono: true, invalid: m.issue?.field == .folder) }
                mcpSection()
            }
            if let id = f.editing {
                Section_(footer: "Removing \(m.agent(id)?.name ?? "this agent") can’t be undone.") {
                    Button { m.alert = .removeAgent(id) } label: { Text("Remove Agent").font(T.body).foregroundStyle(Color.red).frame(maxWidth: .infinity, minHeight: 44).contentShape(Rectangle()) }.buttonStyle(.plain)
                }
            }
        }.padding(.horizontal, 16).padding(.top, 8).padding(.bottom, 28)
    }
}
struct DockerNote: View {
    var body: some View {
        HStack(alignment: .top, spacing: 10) {
            Image(systemName: "exclamationmark.triangle.fill").foregroundStyle(Color.red).accessibilityHidden(true)
            Text("Docker isn’t running, so images can’t be listed and this agent can’t be saved. Start Docker, then try again.").font(T.sub).foregroundStyle(Color.label).fixedSize(horizontal: false, vertical: true)
        }.padding(14).background(Color.groupedRow, in: RoundedRectangle(cornerRadius: 14)).accessibilityLabel("Error: Docker isn’t running")
    }
}

struct FormSheet: View {
    @ObservedObject var m: Model
    @State var f: AgentForm
    init(m: Model, form: AgentForm) { self.m = m; _f = State(initialValue: form) }
    var body: some View {
        VStack(spacing: 0) {
            NavBar(title: f.title, leading: [BarItem(title: "Cancel", label: "Cancel", shortcut: (.escape, []), action: { m.form = f; m.cancelForm() })],
                   trailing: [BarItem(title: "Save", label: "Save", confirm: true, enabled: m.canSave, shortcut: ("s", .command), action: { m.form = f; m.saveForm() })])
            Divider()
            Scroller { FormView(m: m, f: $f) }
        }
        .background(Color.grouped, in: RoundedRectangle(cornerRadius: 14)).shadow(color: .black.opacity(0.2), radius: 20, y: 10)
        .onChange(of: f) { _, v in m.form = v }
    }
}

// MARK: - Root

struct AgentsView: View {
    @StateObject var m: Model
    init(script: String) { let model = Model(); model.apply(script: script); _m = StateObject(wrappedValue: model) }
    var modal: Bool { m.form != nil || m.picker || m.alert != nil }
    var body: some View {
        GeometryReader { geo in
            let w = geo.size.width; let collapsed = w < railWidth
            let compact = collapsed
            ZStack {
                Color.grouped
                Group {
                    if collapsed {
                        if m.column == .sidebar { SidebarColumn(m: m, collapsed: true) } else { DetailColumn(m: m, collapsed: true) }
                    } else {
                        HStack(spacing: 0) {
                            SidebarColumn(m: m, collapsed: false).frame(width: min(340, max(280, w * 0.34)))
                            Rectangle().fill(Color.sep).frame(width: 0.5)
                            DetailColumn(m: m, collapsed: false).frame(maxWidth: .infinity)
                        }
                    }
                }.disabled(modal).accessibilityHidden(modal)
                if m.menu { Color.clear.contentShape(Rectangle()).onTapGesture { m.menu = false }.accessibilityHidden(true) }
                overlays(compact: compact, geo: geo.size)
            }
        }
    }
    @ViewBuilder func overlays(compact: Bool, geo: CGSize) -> some View {
        if m.picker {
            Color.black.opacity(0.4).ignoresSafeArea()
            TypePicker(m: m).frame(maxWidth: min(540, geo.width - 32)).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: compact ? .top : .center).padding(.top, compact ? 24 : 0)
        }
        if let f = m.form {
            Color.black.opacity(0.4).ignoresSafeArea()
            FormSheet(m: m, form: f).id(f.title + f.kind.rawValue).frame(maxWidth: min(540, geo.width - 32), maxHeight: max(300, geo.height - (compact ? 48 : 96)))
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: compact ? .top : .center).padding(.top, compact ? 24 : 0)
        }
        if let a = m.alert {
            Color.black.opacity(0.4).ignoresSafeArea()
            switch a {
            case .deleteChat(let id):
                let k = m.chats.first { $0.id == id }.flatMap { m.agent($0.agent)?.kind } ?? .remote
                AlertView(title: "Delete this chat?", message: deleteChatMessage(k), confirm: "Delete", cancel: { m.alert = nil }, perform: { m.confirmDeleteChat(id) })
            case .stopWork(let id):
                AlertView(title: "Stop the work in the background?", message: "The agent is still working on this chat. Deleting it stops that work.", confirm: "Stop and Delete", cancel: { m.alert = nil }, perform: { m.deleteChat(id) })
            case .removeAgent(let id):
                let ag = m.agent(id)
                AlertView(title: "Remove “\(ag?.name ?? "agent")”?", message: removeAgentMessage(ag?.kind ?? .remote), confirm: "Remove", cancel: { m.alert = nil }, perform: { m.removeAgent(id) })
            }
        }
        if m.discard {
            if compact { Color.black.opacity(0.4).ignoresSafeArea() } else { Color.clear.contentShape(Rectangle()).onTapGesture { m.discard = false }.accessibilityHidden(true) }
            ActionSheet(title: "You have unsaved changes to this agent.", destructive: "Discard Changes", cancel: "Keep Editing", popover: !compact,
                        onDestructive: { m.closeForm() }, onCancel: { m.discard = false })
                .compositingGroup().shadow(color: .black.opacity(compact ? 0 : 0.25), radius: 20, y: 8)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: compact ? .bottom : .topLeading)
                .padding(.top, compact ? 0 : 100).padding(.leading, compact ? 0 : (geo.width - min(540, geo.width - 32)) / 2 + 12)
        }
    }
}

// MARK: - Self-test

@MainActor func selfTest() -> Bool {
    var ok = true
    func check(_ name: String, _ c: Bool) { print((c ? "PASS " : "FAIL ") + name); if !c { ok = false } }

    // 001 browse
    let m1 = Model()
    check("001 chats are newest used first", m1.sortedChats.map(\.id) == [11, 12, 13, 14])
    check("001 agent subtitle: address, Container, command", sampleAgents.map(\.subtitle) == ["Container", "ws://build.example.com:5424/acp", "/usr/local/bin/helper-acp"])
    check("001 initials from the name", initials("Claude Code") == "CC" && initials("helper") == "H" && initials("") == "?")
    check("001 relative times", ago(0) == "now" && ago(5) == "5 min" && ago(120) == "2 h" && ago(30 * 60) == "Yesterday" && ago(3 * 24 * 60) == "3 d")
    check("001 chat list shows at most 200", { let m = Model(); m.chats = (0..<250).map { Chat(id: $0, title: "c\($0)", agent: 1, updated: $0) }; return m.sortedChats.count == 200 && m.sortedChats.first?.id == 249 }())
    check("001 empty: no chat open and no agents", { let m = Model(); m.apply(script: "empty"); return m.agents.isEmpty && m.chats.isEmpty && m.openChat == nil }())
    check("001 a removed agent's chat still names something", { let m = Model(); m.chats.append(Chat(id: 50, title: "x", agent: 99, updated: 1)); return m.agentName(m.chats.last!) == "Removed agent" }())

    // 002 add: type first
    let m2 = Model(); m2.startAdd()
    check("002 add opens the type picker with three types", m2.picker && Kind.allCases.count == 3 && m2.form == nil)
    m2.chooseType(.container)
    check("002 choosing a type opens its form and closes the picker", !m2.picker && m2.form?.kind == .container && m2.form?.editing == nil)
    check("002 default folders: / remote, /workspace container, none for program", AgentForm(kind: .remote).folder == "/" && AgentForm(kind: .container).folder == "/workspace" && AgentForm(kind: .program).folder == "")
    check("002 save is off until the name and required fields are filled", !m2.canSave)
    check("002 required fields per type", !requiredFilled(AgentForm(kind: .remote)) && { var f = AgentForm(kind: .remote); f.name = "a"; f.url = "ws://h/x"; return requiredFilled(f) }()
          && { var f = AgentForm(kind: .container); f.name = "a"; f.image = "i"; return !requiredFilled(f) }() && { var f = AgentForm(kind: .container); f.name = "a"; f.image = "i"; f.command = "c"; return requiredFilled(f) }()
          && { var f = AgentForm(kind: .program); f.name = "a"; f.command = "c"; f.folder = "/x"; return requiredFilled(f) }() && { var f = AgentForm(kind: .program); f.name = "a"; f.command = "c"; f.folder = ""; return !requiredFilled(f) }())
    check("002 a blank name alone is not an error (it only gates Save)", formIssue(AgentForm(kind: .remote)) == nil)
    check("002 name over 80 refused", { var f = AgentForm(kind: .remote); f.name = String(repeating: "n", count: 81); return formIssue(f)?.field == .name }() && { var f = AgentForm(kind: .remote); f.name = String(repeating: "n", count: 80); return formIssue(f) == nil }())
    check("002 picture types: PNG, JPEG, WebP only", pictureIssue("a.png") == nil && pictureIssue("a.JPG") == nil && pictureIssue("a.webp") == nil && pictureIssue("a.svg") != nil && pictureIssue("a") != nil)

    // 003 remote
    check("003 ws and wss accepted", addressIssue("ws://example.com:5424/acp") == nil && addressIssue("wss://example.com/acp") == nil && addressIssue("WS://x.io") == nil)
    check("003 http refused with an example", addressIssue("http://example.com")?.contains("ws://example.com:5424/acp") == true)
    check("003 embedded user and password refused and say where the token goes", addressIssue("ws://sam:pw@host/acp")?.contains("Token") == true && addressIssue("ws://sam@host")?.contains("Token") == true)
    check("003 no host refused", addressIssue("ws://") != nil && addressIssue("ws:///path") != nil)
    check("003 address over 2000 refused", addressIssue("ws://h/" + String(repeating: "a", count: 2000)) != nil)
    check("003 token over 4000 refused", { var f = AgentForm(kind: .remote); f.token = String(repeating: "t", count: 4001); return formIssue(f)?.field == .token }())
    check("003 first problem only, in field order", { var f = AgentForm(kind: .remote); f.name = String(repeating: "n", count: 81); f.url = "http://x"; return formIssue(f)?.field == .name }())
    let m3 = Model(); m3.chooseType(.remote); m3.form!.name = "Bot"; m3.form!.url = "ws://b.example.com/acp"; m3.form!.token = "fake-token-0000"
    check("003 save enabled when valid", m3.canSave)
    m3.saveForm()
    check("003 saved agent appears and the form closes", m3.agents.last?.name == "Bot" && m3.agents.last?.hasToken == true && m3.form == nil)
    check("003 the token value is not kept on the agent record", !String(describing: m3.agents.last!).contains("fake-token-0000"))
    let m3b = Model(); m3b.startEdit(2)
    check("003 token placeholder is Unchanged when one is kept, None otherwise", m3b.form!.hadToken && AgentForm(kind: .remote).hadToken == false)
    m3b.form!.removeToken = true; m3b.saveForm()
    check("003 Remove Token clears it", m3b.agent(2)?.hasToken == false)
    let m3c = Model(); m3c.startEdit(2); m3c.form!.name = "Build Bot 2"; m3c.saveForm()
    check("003 editing without touching the token keeps it", m3c.agent(2)?.hasToken == true)

    // 004 container
    let m4 = Model(); m4.chooseType(.container); m4.form!.name = "Coder"; m4.form!.image = "node:22"; m4.form!.command = "agent"
    check("004 save enabled with name, image and command", m4.canSave)
    check("004 skills folder defaults to /root/.claude/skills", m4.form!.skillsDir == "/root/.claude/skills")
    m4.form!.folder = "workspace"
    check("004 relative work folder refused with an example", formIssue(m4.form!)?.field == .folder && formIssue(m4.form!)!.text.contains("/workspace"))
    m4.form!.folder = "/workspace"; m4.saveForm()
    check("004 container agent saved with its image", m4.agents.last?.image == "node:22" && m4.agents.last?.kind == .container)

    // 005 program
    let m5 = Model(); m5.chooseType(.program); m5.form!.name = "Helper"; m5.form!.command = "helper"
    check("005 folder is required for a program", !m5.canSave)
    m5.form!.folder = "/nowhere/at/all"
    check("005 a folder that does not exist passes the format check", m5.canSave && formIssue(m5.form!) == nil)
    m5.saveForm()
    check("005 Save reports a missing folder in the form footer and stays open", m5.form != nil && m5.issue?.field == .folder && m5.issue!.text.contains("/nowhere/at/all") && !m5.agents.contains { $0.name == "Helper" })
    m5.form!.folder = "/Users/sam/Projects"; m5.form!.serverIssue = nil; m5.saveForm()
    check("005 an existing folder saves", m5.agents.contains { $0.name == "Helper" } && m5.form == nil)

    // 006 edit
    let m6 = Model(); m6.startEdit(1)
    check("006 edit opens the agent's own values and cannot change type", m6.form?.kind == .container && m6.form?.name == "Claude Code" && m6.form?.editing == 1 && m6.form?.title == "Edit Agent")
    check("006 an untouched edit is not dirty", !m6.dirty)
    m6.form!.name = "Claude Code 2"; m6.saveForm()
    check("006 saving edits the agent in place", m6.agent(1)?.name == "Claude Code 2" && m6.agents.count == 3 && m6.chats.count == 4)
    check("006 editing keeps the agent's chats", m6.chats.filter { $0.agent == 1 }.count == 2)
    check("006 edit is reachable from the chat menu and the row", { let m = Model(); m.open(11); m.menu = true; m.startEdit(m.current!.id); return m.form?.editing == 1 && !m.menu }())

    // 007 remove
    check("007 container message names chats, containers, volumes and the image", removeAgentMessage(.container).contains("containers") && removeAgentMessage(.container).contains("volumes") && removeAgentMessage(.container).contains("image stays"))
    check("007 remote and program keep chats readable", removeAgentMessage(.remote).contains("readable") && removeAgentMessage(.program).contains("readable") && removeAgentMessage(.remote) == removeAgentMessage(.program))
    let m7 = Model(); m7.open(12); m7.removeAgent(2)
    check("007 removing a remote agent keeps its chats", m7.agent(2) == nil && m7.chats.contains { $0.id == 12 } && m7.transcripts[12] != nil)
    let m7b = Model(); m7b.removeAgent(1)
    check("007 removing a container agent deletes its chats", m7b.chats.map(\.id) == [12, 13] && m7b.transcripts[11] == nil && m7b.transcripts[14] == nil)
    check("007 removal closes the form and returns to the sidebar", m7b.form == nil && m7b.column == .sidebar)

    // 008 discard
    let m8 = Model(); m8.startEdit(2); m8.cancelForm()
    check("008 cancel on an untouched form leaves at once", m8.form == nil && !m8.discard)
    m8.startEdit(2); m8.form!.name += "!"; m8.cancelForm()
    check("008 cancel on a changed form asks", m8.form != nil && m8.discard)
    m8.discard = false; check("008 Keep Editing keeps the changes", m8.form!.name.hasSuffix("!"))
    m8.cancelForm(); m8.closeForm()
    check("008 Discard Changes leaves the agent unchanged", m8.form == nil && m8.agent(2)?.name == "Build Bot")
    let m8b = Model(); m8b.startAdd(); m8b.chooseType(.remote); m8b.cancelForm()
    check("008 a new blank form leaves without asking", m8b.form == nil && !m8b.discard)

    // 009 start a chat
    let m9 = Model(); m9.startBlank(3)
    check("009 tapping an agent opens a blank chat and creates nothing", m9.blankAgent == 3 && m9.openChat == nil && m9.chats.count == 4 && m9.column == .detail)
    check("009 a blank chat has no stored chat yet and shows the New chat title", m9.chat == nil && m9.current?.id == 3 && defaultTitle == "New chat")
    m9.startBlank(2); check("009 a second blank chat replaces the first, still none created", m9.blankAgent == 2 && m9.chats.count == 4)
    check("009 opening an existing chat clears the blank one", { m9.open(13); return m9.blankAgent == nil && m9.openChat == 13 }())

    // 010 send
    let m10 = Model(); m10.startBlank(3); m10.composer = "   "; m10.send()
    check("010 blank message says Write something first and creates nothing", m10.composerError == "Write something first." && m10.chats.count == 4 && !m10.streaming)
    m10.composer = "Summarise the open issues\nand group them by label"; m10.send()
    check("010 first message creates the chat, titled by its first line", m10.chat?.title == "Summarise the open issues" && m10.chats.count == 5 && m10.blankAgent == nil)
    check("010 the new chat is at the top of the list", m10.sortedChats.first?.id == m10.openChat)
    check("010 the message is in the transcript and the agent is working", m10.items == [.user("Summarise the open issues\nand group them by label")] && m10.streaming && m10.composer == "")
    check("010 title clipped to 48", chatTitle(String(repeating: "a", count: 60)).count == 48 && chatTitle(String(repeating: "a", count: 48)).count == 48 && chatTitle("short") == "short")
    check("010 title skips leading blank lines; empty falls back", chatTitle("\n\n  hello \nworld") == "hello" && chatTitle("  \n ") == defaultTitle)
    m10.reply("Here is a summary.")
    check("010 reply is appended and working ends", m10.items.last == .assistant("Here is a summary.") && !m10.streaming)
    let before = m10.chats.first { $0.id == m10.openChat }!.updated
    let m10b = Model(); m10b.open(14); m10b.composer = "And the tests?"; m10b.send()
    check("010 a later message moves the chat to the top and keeps its title", m10b.sortedChats.first?.id == 14 && m10b.chat?.title == "Rename the settings module" && m10b.chat!.updated > before - 1)
    check("010 transcripts group consecutive tools into one row", transcriptRows([.user("a"), .tool("x"), .tool("y"), .tool("z"), .assistant("b"), .tool("q")]).count == 4 && transcriptRows([.tool("x"), .tool("y")]) == [.tools(["x", "y"], 0)])
    check("010 a lone tool stays a row of its own", transcriptRows([.tool("x"), .assistant("b")]) == [.tools(["x"], 0), .item(.assistant("b"), 1)])
    check("010 the sample transcript shows its 3 tools as one row", transcriptRows(sampleTranscripts[11]!).filter { if case .tools = $0 { return true } else { return false } }.count == 1)

    // 011 permission
    let m11 = Model(); m11.open(11)
    check("011 the open request is pending", m11.pendingPermission)
    m11.choosePermission("once", at: m11.items.count - 1)
    check("011 choosing records the option and ends the request", !m11.pendingPermission && { if case .permission(let p) = m11.items.last! { return p.chosen == "once" } else { return false } }())
    check("011 the agent's options are offered as given (allow and refuse)", { if case .permission(let p) = sampleTranscripts[11]!.last! { return p.options.map(\.label) == ["Allow Once", "Always Allow", "Refuse"] && p.options.last?.allow == false } else { return false } }())

    // 012 stop
    let m12 = Model(); m12.open(12); m12.composer = "go"; m12.send(); m12.stop()
    check("012 Stop ends working, keeps what was said and notes that it stopped", !m12.streaming && m12.items.count == 4 && m12.items.contains(.user("go")) && m12.items.last == .note("You stopped the agent."))

    // 013 come back
    check("013 a chat reopens with its transcript", { let m = Model(); m.open(11); return m.items.count == sampleTranscripts[11]!.count }())
    check("013 a chat with no stored items opens empty rather than failing", { let m = Model(); m.open(13); return m.items.isEmpty && m.chat?.title != nil }())

    // 014 delete chat
    check("014 container chats mention container and data", deleteChatMessage(.container).contains("container") && deleteChatMessage(.container).contains("data"))
    check("014 other chats do not mention a container", !deleteChatMessage(.remote).contains("container") && !deleteChatMessage(.program).contains("container"))
    let m14 = Model(); m14.open(12); m14.requestDeleteChat(12); m14.confirmDeleteChat(12)
    check("014 deleting removes the chat and its transcript and returns to the list", !m14.chats.contains { $0.id == 12 } && m14.transcripts[12] == nil && m14.openChat == nil && m14.column == .sidebar)
    let m14b = Model(); m14b.open(11); m14b.requestDeleteChat(11); m14b.confirmDeleteChat(11)
    check("014 background work asks a second question first and keeps the chat", m14b.alert == .stopWork(11) && m14b.chats.contains { $0.id == 11 })
    m14b.deleteChat(11); check("014 confirming the second question deletes", !m14b.chats.contains { $0.id == 11 } && m14b.alert == nil)
    let m14c = Model(); m14c.open(11); m14c.requestDeleteChat(11); m14c.cancelAlert()
    check("014 cancelling changes nothing", m14c.chats.count == 4 && m14c.openChat == 11)

    // 015 env and MCP
    check("015 env names must be unique", envIssue([EnvRow(name: "A", value: "1"), EnvRow(name: "A", value: "2")])?.contains("A") == true && envIssue([EnvRow(name: "A", value: "1"), EnvRow(name: "B", value: "2")]) == nil)
    check("015 a keychain row needs service and account", envIssue([EnvRow(name: "K", keychain: true, service: "github")]) != nil && envIssue([EnvRow(name: "K", keychain: true, service: "github", account: "sam")]) == nil)
    check("015 a value with no name is refused; an empty row is ignored", envIssue([EnvRow(name: "", value: "x")]) != nil && envIssue([EnvRow()]) == nil)
    check("015 MCP names unique", mcpIssue([McpServer(name: "a", command: "x"), McpServer(name: "a", command: "y")]) != nil && mcpIssue([McpServer(name: "a", command: "x"), McpServer(name: "b", command: "y")]) == nil)
    check("015 stdio needs a command; http needs an http(s) address", mcpIssue([McpServer(name: "a")]) != nil && mcpIssue([McpServer(name: "a", stdio: false, url: "ftp://x")]) != nil && mcpIssue([McpServer(name: "a", stdio: false, url: "https://x/mcp")]) == nil)
    check("015 remote agents do not take environment rows", { var f = AgentForm(kind: .remote); f.env = [EnvRow(name: "A", value: "1"), EnvRow(name: "A", value: "2")]; return formIssue(f) == nil }())
    check("015 sample keychain row shows service and account, never a value", sampleAgents[0].env[1].keychain && sampleAgents[0].env[1].value.isEmpty)

    // 016 skills
    let m16 = Model(); m16.chooseType(.container); m16.form!.name = "S"; m16.form!.image = "i"; m16.form!.command = "c"; m16.form!.skills = ["triage"]; m16.saveForm()
    check("016 chosen skills are saved on a container agent", m16.agents.last?.skills == ["triage"])
    let m16b = Model(); m16b.chooseType(.remote); m16b.form!.name = "R"; m16b.form!.url = "ws://h/a"; m16b.form!.skills = ["triage"]; m16b.saveForm()
    check("016 other types never keep skills or an image", m16b.agents.last?.skills == [])

    // 017 Docker
    let m17 = Model(); m17.dockerUp = false
    check("017 only container agents need Docker", m17.engineDown(.container) && !m17.engineDown(.remote) && !m17.engineDown(.program) && !m17.engineDown(nil))
    m17.startBlank(1); m17.composer = "hi"; m17.send()
    check("017 sending to a container agent with Docker down is refused and says why", m17.composerError?.contains("Docker") == true && m17.chats.count == 4)
    m17.startBlank(2); m17.composer = "hi"; m17.send()
    check("017 a remote agent chats with Docker down", m17.chats.count == 5 && m17.composerError == nil)
    m17.chooseType(.container); m17.form!.name = "C"; m17.form!.image = "i"; m17.form!.command = "c"
    check("017 a container form cannot be saved with Docker down", !m17.canSave)
    m17.chooseType(.remote); m17.form!.name = "R"; m17.form!.url = "ws://h/a"; check("017 a remote form can", m17.canSave)

    // 018 failure
    let m18 = Model(); m18.apply(script: "loadfail"); check("018 a load failure is shown with Retry and clears on retry", m18.loadFailed && { m18.retry(); return !m18.loadFailed }())
    check("018 a save refused by the machine keeps what was typed", m5.form == nil && { let m = Model(); m.chooseType(.program); m.form!.name = "P"; m.form!.command = "c"; m.form!.folder = "/missing"; m.saveForm(); return m.form?.name == "P" && m.form?.folder == "/missing" && m.dirty }())


    // review round 1
    let mo = Model(); mo.apply(script: "orphan")
    check("007 a removed agent's chat stays openable, read-only, and can be deleted", mo.orphan && mo.current == nil && !mo.items.isEmpty && { mo.deleteChat(12); return mo.chat == nil }())
    let md1 = Model(); md1.startBlank(1); md1.composer = "draft a"; md1.open(12)
    check("010 a draft stays with its own chat", md1.composer == "" && { md1.startBlank(1); return md1.composer == "draft a" }() && { md1.composer = ""; md1.open(12); md1.composer = "b"; md1.open(11); md1.open(12); return md1.composer == "b" }())
    let mw = Model(); mw.open(12); mw.composer = "x"; mw.send(); mw.composer = "y"; mw.send()
    check("010 a second message is not sent while the agent works", mw.items.filter { if case .user = $0 { return true } else { return false } }.count == 2 && mw.composer == "y")
    let mp = Model(); mp.open(11); mp.transcripts[11]!.append(.permission(PermissionRequest(title: "Second?", detail: "ls", options: [PermissionOption(id: "ok", label: "Allow Once", allow: true)])))
    let firstIdx = mp.items.count - 2, secondIdx = mp.items.count - 1
    mp.choosePermission("ok", at: secondIdx)
    check("011 choosing answers the request that was tapped, not the last one", { if case .permission(let p) = mp.items[firstIdx], p.chosen == nil { return true } else { return false } }() && { if case .permission(let p) = mp.items[secondIdx] { return p.chosen == "ok" } else { return false } }())
    let mq = Model(); mq.open(11); mq.transcripts[11]!.append(.assistant("later")); mq.transcripts[11]!.append(.tool("x"))
    check("011 a request stays pending however many items follow it", mq.pendingPermission)
    mq.composer = "hello"; mq.send()
    check("011 a pending request counts as waiting: no send, and Stop is offered", mq.waiting && mq.items.last == .tool("x"))
    mq.stop()
    check("012 Stop with a request waiting marks it stopped", !mq.pendingPermission && !mq.waiting && mq.items.contains { if case .permission(let p) = $0 { return p.chosen == "__stopped" } else { return false } })
    let mt = Model(); mt.open(12); mt.composer = "go"; mt.send(); mt.timeout()
    check("010 giving up on a silent agent ends working and says so, keeping the message", !mt.streaming && mt.items.contains(.user("go")) && { if case .note(let s) = mt.items.last! { return s.contains("didn’t answer") } else { return false } }())
    let mf = Model(); mf.open(11); mf.freshSession()
    check("013 a fresh session is announced in the chat", { if case .note(let s) = mf.items.last! { return s.contains("afresh") } else { return false } }())
    let mdm = Model(); mdm.open(12); mdm.composer = "go"; mdm.send(); mdm.deleteChat(12)
    check("014 deleting the open chat mid-turn ends the work indicator", !mdm.streaming && mdm.openChat == nil && mdm.composer == "")
    let mtk = Model(); mtk.startEdit(2); mtk.form!.removeToken = true; mtk.form!.token = "fake-new-token"; mtk.saveForm()
    check("003 Remove Token then typing a new one keeps the new one", mtk.agent(2)?.hasToken == true)
    check("007 form errors follow the order the sections are drawn (environment before folder)", { var f = AgentForm(kind: .container); f.folder = "x"; f.env = [EnvRow(name: "A", value: "1"), EnvRow(name: "A", value: "2")]; return formIssue(f)?.field == .env }())
    check("015 an MCP address with no host is refused", mcpIssue([McpServer(name: "a", stdio: false, url: "https://")]) != nil && mcpIssue([McpServer(name: "a", stdio: false, url: "http://:80/x")]) != nil)
    check("003 an address with a port but no host is refused", addressIssue("ws://:5424/acp") != nil && addressIssue("ws://h:5424/acp") == nil)
    let mb = Model(); mb.startBlank(3); mb.composer = "   "; mb.send()
    check("010 a blank send clears the spaces so the placeholder returns", mb.composer == "" && mb.composerError == "Write something first.")
    check("001 the details popover is per agent and clears when a chat starts", { let m = Model(); m.info = 2; m.startBlank(3); return m.info == nil }())

    // long content (decision 013): the rules, the fixtures that exercise them, and what the engine can measure.
    // What the self-test cannot measure is how SwiftUI wraps and cuts text; the images show it.
    check("013 the rules: prose wraps; names and titles are cut at the end; paths, addresses, tool rows and image names in the middle; code, tables and commands scroll in their box; fields scroll their own text",
          fit(.message) == .wrap && fit(.thought) == .wrap && fit(.planStep) == .wrap && fit(.note) == .wrap
          && fit(.chatTitle) == .ellipsisTail && fit(.agentName) == .ellipsisTail
          && fit(.filePath) == .ellipsisMiddle && fit(.address) == .ellipsisMiddle && fit(.toolRow) == .ellipsisMiddle && fit(.imageName) == .ellipsisMiddle
          && fit(.codeBlock) == .scrollInside && fit(.table) == .scrollInside && fit(.command) == .scrollInside && fit(.fieldText) == .scrollsOwn)
    check("013 every kind of content has a rule, and none of them widens the page", Content.allCases.count == 14 && Content.allCases.allSatisfy { [.wrap, .ellipsisTail, .ellipsisMiddle, .scrollInside, .scrollsOwn].contains(fit($0)) })
    let longReply = longTranscript.compactMap { item -> [Block]? in if case .assistant(let t) = item { return blocks(of: t) } else { return nil } }.first ?? []
    func isCode(_ b: Block) -> Bool { if case .code = b { return true } else { return false } }
    func isTable(_ b: Block) -> Bool { if case .table = b { return true } else { return false } }
    func isProse(_ b: Block) -> Bool { switch b { case .paragraph, .bullets, .heading: return true; default: return false } }
    check("013 a reply with a fenced code block and a table has one of each, and both scroll inside their box", longReply.filter(isCode).count == 1 && longReply.filter(isTable).count == 1 && longReply.filter { isCode($0) || isTable($0) }.allSatisfy { $0.fit == .scrollInside })
    check("013 prose, headings and bullets in a reply wrap", !longReply.filter(isProse).isEmpty && longReply.filter(isProse).allSatisfy { $0.fit == .wrap })
    check("013 a table row is not read as prose", blocks(of: "| a | b |\n| - | - |\n| 1 | 2 |\nafter").map { $0.fit } == [.scrollInside, .wrap])
    check("013 a tool row cuts only the first tool: one tool is cut whole, a group keeps its count and 'and N more'", toolSummary(["Read x"]) == ("", "Read x", "") && toolSummary(["a", "b", "c"]) == ("3 tools: ", "a", " and 2 more") && toolSummary([]) == ("", "", ""))
    check("013 the long fixtures sit at the limits, not past them", longAgentName.count == Limits.name && longAddress.count <= Limits.url && longChat.title.count <= Limits.title && longChat.title.count > 40 && longUrl.count > 100 && longWord.count > 80)
    check("013 a wide code line needs to scroll at the narrowest width (360 less 16 margins and 12 box padding each side)", needsScroll(wideCodeLine, size: 15, container: 360 - 32 - 24) && !needsScroll("npm test", size: 15, container: 360 - 32 - 24))
    check("013 a long command in a permission request needs to scroll; a short one does not", needsScroll(longPermissionCommand, size: 13, container: 360 - 32 - 28 - 16) && !needsScroll("npm test", size: 13, container: 360 - 32 - 28 - 16))
    check("013 a long path in a changed-file row is wider than the row, so the row cuts it in the middle", monoWidth(longPath, size: 13) > 360 - 32 - 24 - 32 - 60)
    check("013 the composer's placeholder names a short agent, says 'the agent' past 28 characters so the composer never grows, and keeps 'or stop' whole", composerPlaceholder(agent: "Build Bot", answering: false) == "Message Build Bot" && composerPlaceholder(agent: longAgentName, answering: false) == "Message the agent"
          && composerPlaceholder(agent: String(repeating: "a", count: 28), answering: false).hasPrefix("Message a") && composerPlaceholder(agent: longAgentName, answering: true) == "Answer the request above, or stop")
    let mlc = Model(); mlc.apply(script: "longcontent")
    check("013 longcontent opens the long chat with the long agents beside the usual ones", mlc.openChat == 19 && mlc.agents.count == 5 && mlc.agent(21)?.name == longAgentName && mlc.chat?.agent == 21 && mlc.column == .detail)
    check("013 the usual state has none of it", Model().agents.count == 3 && Model().chats.count == 4 && Model().transcripts[19] == nil && !Model().agents.contains { $0.name == longAgentName })
    check("013 the long transcript has the content kinds the rule covers: a message with a URL and an unbroken word, a thought, tool rows, a changed file and a pending request",
          longTranscript.contains { if case .user(let t) = $0 { return t.contains(longUrl) && t.contains(longWord) } else { return false } } && longTranscript.contains { if case .thought = $0 { return true } else { return false } }
          && longTranscript.contains { if case .file = $0 { return true } else { return false } } && mlc.pendingPermission && transcriptRows(longTranscript).filter { if case .tools = $0 { return true } else { return false } }.count == 2)
    let mlf = Model(); mlf.apply(script: "longcontent,edit:21")
    check("013 the long container agent's form opens with every long value kept whole (the fields cut or scroll them; nothing is shortened)", mlf.form?.name == longAgentName && mlf.form?.image == longImage && mlf.form?.command == longCommand && mlf.form?.env.first?.value == longUrl)

    // contrast, computed from the real colours
    for (n, a) in [("light", NSAppearance.Name.aqua), ("dark", NSAppearance.Name.darkAqua)] {
        for (i, tile) in Tok.palette.enumerated() {
            let g = Tok.glyph(on: tile, a); check("NFR \(n) avatar initials on tile \(i) >= 4.5", contrast(g, tile, a) >= 4.5)
        }
        let pairs: [(String, NSColor, NSColor)] = [
            ("label/grouped", Tok.label, Tok.bgGroupedElevated), ("label/elevated", Tok.label, Tok.bgElevated),
            ("label2/grouped", Tok.label2, Tok.bgGroupedElevated), ("label2/row", Tok.label2, Tok.bgGroupedElevated2), ("label2/elevated", Tok.label2, Tok.bgElevated),
            ("tint/grouped", Tok.tint, Tok.bgGroupedElevated), ("tint/row", Tok.tint, Tok.bgGroupedElevated2), ("tint/elevated", Tok.tint, Tok.bgElevated),
            ("red/row", Tok.red, Tok.bgGroupedElevated2), ("red/elevated", Tok.red, Tok.bgElevated), ("red/grouped", Tok.red, Tok.bgGroupedElevated),
            ("white/tint-fill (own message, Allow, selected row)", .white, Tok.tintFill),
            ("label/fill3 (secondary permission button)", Tok.label, flat(Tok.fill3, over: Tok.bgGroupedElevated2, a)),
            ("label2/composer field (fill4 over elevated)", Tok.label2, flat(Tok.fill4, over: Tok.bgElevated, a)),
            ("label/code block (fill4 over row)", Tok.label, flat(Tok.fill4, over: Tok.bgGroupedElevated2, a)),
            ("label2/thought on elevated", Tok.label2, Tok.bgElevated),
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

func argument(_ name: String) -> String? {
    let a = CommandLine.arguments
    guard let i = a.firstIndex(of: name), i + 1 < a.count else { return nil }
    return a[i + 1]
}
let defaultKeys = "chat:11"

@MainActor func renderGrab(to path: String) -> Bool {
    let parts = (argument("--size") ?? "980x680").split(separator: "x").compactMap { Double($0) }
    guard parts.count == 2 else { return false }
    let view = AgentsView(script: argument("--keys") ?? defaultKeys)
        .frame(width: parts[0], height: parts[1])
        .environment(\.colorScheme, argument("--appearance") == "dark" ? .dark : .light)
    let renderer = ImageRenderer(content: view)
    renderer.scale = 2
    guard let tiff = renderer.nsImage?.tiffRepresentation, let rep = NSBitmapImageRep(data: tiff),
          let png = rep.representation(using: .png, properties: [:]) else { return false }
    return (try? png.write(to: URL(fileURLWithPath: path))) != nil
}

@main
struct AgentsApp: App {
    init() {
        if CommandLine.arguments.contains("--selftest") { exit(MainActor.assumeIsolated { selfTest() } ? 0 : 1) }
        if let out = argument("--render") { exit(MainActor.assumeIsolated { renderGrab(to: out) } ? 0 : 1) }
        NSApplication.shared.setActivationPolicy(.regular)
        DispatchQueue.main.async { NSApplication.shared.activate(ignoringOtherApps: true) }
    }
    var body: some Scene {
        WindowGroup("Agents") {
            AgentsView(script: argument("--keys") ?? defaultKeys).frame(minWidth: 360, minHeight: 420)
        }
        .defaultSize(width: 980, height: 680)
    }
}
