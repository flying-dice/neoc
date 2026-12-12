import { bindingsOf, glanceOf, resourcesOf } from "../bundle";
import { nodeView } from "../nodes";
import { projectView, releaseRows, sourceHints, sourceKindView, webhookView } from "../sources";
import type {
  Adapter, Bundle, CatalogApp, CatalogRelease, Cluster, DeadLetter, GrantEvent, Grants, InvokeResult, KvEntry, LogLine, OfferedModule, Platform, Project, ProjectView, QueueSnapshot,
  ReleaseRow, Revision, Row, WebhookView,
} from "$lib/types";
import type { Settings } from "$lib/appearance";

/** Sample data for Storybook: a small cluster, five projects (one of them in the `dev` namespace), and one project's every page. */
const now = () => Math.floor(Date.now() / 1000);

export const projects: Project[] = [
  {
    app: "notes", namespace: "", name: "notes", revision: "9f3a21c7b8d4", label: "release v1.4.0", deployed_at: now() - 3 * 3600, modules: 6, assets: 14, crons: ["*/5 * * * *"], queues: ["thumbs"],
    vars: 3, secrets: 2, kv: 128, tables: 4, revisions: 7,
    apis: ["neocloud:http", "neocloud:kv", "neocloud:env", "@neoc/json"], granted: ["neocloud:http", "neocloud:kv", "neocloud:env", "@neoc/json"], pending: [],
    source: { kind: "github", location: "flying-dice/neocloud-notes", auto_deploy: true, title: "Notes", description: "Framework7 notes", sync_error: null, live: "v1.4.0", live_asset: "notes-1.4.0.tar.gz", latest: "v1.4.0", needs_approval: null, extra: [] },
  },
  {
    app: "desktop", namespace: "", name: "desktop", revision: "41b7d0e9aa13", label: "release v0.9.2", deployed_at: now() - 26 * 3600, modules: 3, assets: 40, crons: [], queues: [],
    vars: 0, secrets: 0, kv: 12, tables: 0, revisions: 2,
    apis: ["neocloud:http", "neocloud:kv"], granted: ["neocloud:http", "neocloud:kv"], pending: [],
    source: { kind: "gitlab", location: "team/desktop", auto_deploy: false, title: null, description: null, sync_error: null, live: "v0.9.2", live_asset: null, latest: "v0.10.0", needs_approval: "v0.10.0", extra: ["@neoc/http", "@neoc/websocket"] },
  },
  {
    app: "scratch", namespace: "", name: "scratch", revision: null, label: null, deployed_at: 0, modules: 0, assets: 0, crons: [], queues: [], vars: 0, secrets: 0, kv: 0, tables: 0, revisions: 0,
    apis: [], granted: [], pending: [],
    source: null,
  },
  {
    app: "mirror", namespace: "", name: "mirror", revision: "00aa11bb22cc", label: "release v2.0.0", deployed_at: now() - 90, modules: 2, assets: 0, crons: [], queues: [], vars: 1, secrets: 0, kv: 0, tables: 0, revisions: 1,
    apis: ["neocloud:http", "@neoc/websocket"], granted: ["neocloud:http"], pending: ["@neoc/websocket"],
    source: { kind: "github", location: "acme/mirror", auto_deploy: true, title: null, description: null, sync_error: "401 from api.github.com: bad credentials", live: "v2.0.0", live_asset: null, latest: "v2.0.0", needs_approval: null, extra: [] },
  },
  {
    app: "dev~notes", namespace: "dev", name: "notes", revision: "5c2e90d1f47a", label: "deploy", deployed_at: now() - 600, modules: 6, assets: 14, crons: ["*/5 * * * *"], queues: ["thumbs"],
    vars: 3, secrets: 1, kv: 9, tables: 4, revisions: 23,
    apis: ["neocloud:http", "neocloud:kv", "neocloud:env", "@neoc/json"], granted: ["neocloud:http", "neocloud:kv", "neocloud:env", "@neoc/json"], pending: [],
    source: null,
  },
];

export const cluster: Cluster = {
  served_by: "node-a",
  nodes: [
    { name: "node-a", heartbeat_age_secs: 0.8, healthy: true, native: ["hello_native", "sqlite_ext"], loaded: {
      notes: { revision: "9f3a21c7b8d4", vms: 2, memory_bytes: 14_680_064, idle_secs: 3, load_ms: 41, loaded_from: "postgres" },
      "notes@41b7d0e9": { revision: "41b7d0e9", vms: 1, memory_bytes: 7_340_032, idle_secs: 120, load_ms: 38, loaded_from: "postgres" },
    } },
    { name: "node-b", heartbeat_age_secs: 1.4, healthy: true, native: ["hello_native"], loaded: { desktop: { revision: "41b7d0e9aa13", vms: 1, memory_bytes: 9_437_184, idle_secs: 12, load_ms: 52, loaded_from: "bundle cache" } } },
    { name: "node-c", heartbeat_age_secs: 31.2, healthy: false, native: [], loaded: {} },
  ],
};

export const platform: Platform = {
  package_uploads: true,
  node: "node-a",
  adapters: { cache: "postgres", queue: "kafka", source: "github, gitlab", telemetry: ["webhook"] },
  modules: { platform: ["neocloud:http", "neocloud:kv", "neocloud:cache", "neocloud:sql", "neocloud:queue", "neocloud:cron", "neocloud:env"], library: ["@neoc/json", "@neoc/unicode", "@neoc/http"], native: ["hello_native", "sqlite_ext"] },
  limits: { call_budget_ms: 5000, vm_memory_mb: 64, pool_size: 2, idle_evict_secs: 300, bundle_bytes: 8_388_608 },
  security: { api_token: true, secrets_encrypted: true },
};

export const adapters: Adapter[] = [
  { name: "webhook", port: "telemetry", sha256: "3b1f0c7aa9e4d2158c6f0a7de91b34f2", config: { url: "https://collector.example.com/ingest" }, grants: ["collector.example.com:443"], active: true, installed_at: now() - 5 * 86400, bytes: 1536 },
  { name: "audit", port: "telemetry", sha256: "c0ffee00deadbeef1122334455667788", config: {}, grants: [], active: false, installed_at: now() - 3600, bytes: 812 },
];

export const templates = ["hello"];
export const kinds = [{ kind: "github", title: "GitHub Releases" }, { kind: "gitlab", title: "GitLab Releases" }];

export const revisions: Revision[] = [
  { id: "9f3a21c7b8d4", label: "release v1.4.0", created_at: now() - 3 * 3600, active: true, release: { tag: "v1.4.0", asset: "notes-1.4.0.tar.gz", web_url: "https://github.com/flying-dice/neocloud-notes/releases/tag/v1.4.0", version: "1.4.0" }, held: null },
  { id: "41b7d0e9aa13", label: "variables changed", created_at: now() - 2 * 86400, active: false, release: null, held: null },
  { id: "a77c0e12d3f9", label: "edited in the console", created_at: now() - 9 * 86400, active: false, release: null, held: null },
];

/** The revision a deploy made in a story becomes. */
export const savedRevision = "c0ffee123456";

/** The same revisions with a rollback to one of them held: it needs modules the app has since lost. */
export const heldRevisions: Revision[] = revisions.map((r) => (r.id === "a77c0e12d3f9" ? { ...r, held: ["@neoc/http", "neocloud:queue"] } : r));

/** The changes to the notes app's modules, newest first: who or what made each. */
export const grantHistory: GrantEvent[] = [
  { module: "@neoc/json", action: "granted", by: "mcp", at: now() - 240 },
  { module: "neocloud:env", action: "granted", by: "install", at: now() - 3 * 3600 },
  { module: "@neoc/http", action: "revoked", by: "console", at: now() - 2 * 86400 },
  { module: "neocloud:kv", action: "granted", by: "cli", at: now() - 9 * 86400 },
  { module: "neocloud:http", action: "granted", by: "dev", at: now() - 9 * 86400 },
];

export const bundle: Bundle = {
  entry: "main.luau",
  files: {
    "main.luau": 'local http = require("neocloud:http")\nlocal kv = require("neocloud:kv")\n\nreturn {\n\tfetch = function(request)\n\t\treturn http.json({ ok = true })\n\tend,\n}\n',
    "notes.luau": 'local kv = require("neocloud:kv")\n\nreturn { list = function() return kv.list("note:") end }\n',
    "public/index.html": "<!doctype html>\n<title>Notes</title>\n<h1>Notes</h1>\n",
    "public/app.css": "body { font-family: system-ui; }\n",
  },
  vars: { GREETING: "hello", REGION: "eu" },
  apis: ["neocloud:http", "neocloud:kv", "neocloud:env", "@neoc/json"],
  crons: ["*/5 * * * *"],
  queues: { thumbs: { max_retries: 5, share: ["desktop"] }, emails: { max_retries: null } },
  resources: { kv: { registry: { share: "*", access: "read" }, drafts: {} }, sql: { archive: { share: ["desktop"] } } },
  bindings: { APPS: { kv: "desktop/registry" }, JOBS: { queue: "jobs" } },
};

export const kvEntries: KvEntry[] = [
  { key: "note:1", value: { title: "Shopping", body: "milk, eggs", tags: ["home"] }, expires_in_secs: null },
  { key: "note:2", value: { title: "Ideas", body: "ship the console in atomic design" }, expires_in_secs: null },
  { key: "session:ab12", value: "user-7", expires_in_secs: 1740 },
];

export const sqlTables = [{ name: "notes", rows: 128 }, { name: "tags", rows: 17 }];
export const sqlRows: Row[] = [
  { id: 1, title: "Shopping", pinned: true, meta: { colour: "yellow" }, deleted_at: null },
  { id: 2, title: "Ideas", pinned: false, meta: { colour: "blue" }, deleted_at: null },
];

export const deadLetters: DeadLetter[] = [
  { id: 1, queue: "thumbs", body: { note: 12, size: "large" }, attempts: 5, reason: "runtime error: attempt to index nil with 'width'\n  at thumbs.luau:14", at: now() - 600 },
  { id: 2, queue: "emails", body: "welcome", attempts: 3, reason: "smtp: connection refused", at: now() - 7200 },
];
export const queueSnapshot: QueueSnapshot = { adapter: "postgres", pending: { thumbs: 4, emails: 0 }, dead_letters: deadLetters };

const levels = ["info", "info", "warn", "error", "debug"];
export const logLines: LogLine[] = Array.from({ length: 24 }, (_, i) => ({
  id: i + 1, revision: "9f3a21c7b8d4", node: i % 3 === 0 ? "node-b" : "node-a", level: levels[i % levels.length]!,
  message: i % 5 === 3 ? "handler failed: attempt to index nil with 'title'\n  at notes.luau:9" : `request GET /api/notes ${200 + (i % 2)} in ${12 + i} ms`,
  at: now() - (24 - i) * 20,
}));

const release = (tag: string, over: Partial<CatalogRelease>): CatalogRelease => ({
  tag, name: tag, prerelease: false, published_at: now() - 86400, asset: `notes-${tag.slice(1)}.tar.gz`, asset_size: 48_200, web_url: `https://github.com/flying-dice/neocloud-notes/releases/tag/${tag}`,
  status: "available", revision: null, error: null, version: tag.slice(1), built_at: null, live: false, needs_approval: false, extra: [], ...over,
});

export const catalog: CatalogApp = {
  app: "notes", kind: "github", source_title: "GitHub Releases", api: "https://api.github.com", host: "", location: "flying-dice/neocloud-notes", asset: "notes-*.tar.gz",
  token: true, who: "fd-shockwave-bot", auto_deploy: true, previews: false, title: "Notes", description: "A Framework7 notes app on NeoCloud.",
  sync_error: null, synced_at: now() - 40, polling_secs: 60,
  webhook: { path: `/api/webhooks/notes/${"ab12cd34".repeat(8)}`, help: "On GitHub: Settings, Webhooks, content type application/json, event: Releases." },
  live: "v1.4.0", latest: "v1.5.0-rc.1", update_available: true,
  releases: [
    release("v1.5.0-rc.1", { prerelease: true, name: "1.5.0 release candidate" }),
    release("v1.4.0", { status: "deployed", revision: "9f3a21c7b8d4", built_at: now() - 3 * 3600, live: true }),
    release("v1.3.0", { status: "preview", revision: "41b7d0e9aa13", built_at: now() - 2 * 86400 }),
    release("v1.2.1", { status: "superseded", extra: ["@neoc/http"] }),
    release("v1.2.0", { status: "failed", error: "neocloud.json is missing from the archive root" }),
    release("v1.1.0", { status: "building" }),
    release("v1.0.0", { status: "no-asset", asset: null, asset_size: null, version: null }),
  ],
};

/** What NeoCloud offers apps, as the grants endpoint lists it. */
const offer = (kind: OfferedModule["kind"], names: Record<string, string>): OfferedModule[] =>
  Object.entries(names).map(([name, summary]) => ({ module: kind === "platform" ? `neocloud:${name}` : `@${kind}/${name}`, kind, summary }));
export const offered: OfferedModule[] = [
  ...offer("platform", {
    http: "Handle HTTP requests and build responses", kv: "Key-value storage in the app's own and bound namespaces", cache: "Fast shared cache: strings, hashes and sorted sets",
    sql: "SQL in the app's own Postgres schema, and bound databases", queue: "Send and consume messages on queues", cron: "Run scheduled work on cron expressions",
    env: "Read the app's variables and secrets", node: "Which node, app and revision is running",
  }),
  ...offer("neoc", { collections: "Sets, deques and other collections", io: "Standard streams and in-memory readers and writers", path: "Build and take apart file paths (no file access)", task: "Run async tasks and wait on them", time: "Clocks, sleeping and durations" }),
  ...offer("neoc", {
    base64: "Base64 encoding and decoding", crypto: "Encryption, signing and key derivation", hash: "SHA-2, SHA-3 and other digests", http: "Make outgoing HTTP requests to any host",
    json: "JSON handles onto Rust-held documents", log: "Write leveled log lines", regex: "Regular expressions", unicode: "Unicode text: graphemes, normalisation, width",
    url: "Parse and build URLs", websocket: "Outgoing WebSocket connections to any host",
  }),
  // the shape NEOC-768 will offer once an app carries natives in its `.app.ntar`; a real node offers none today
  { module: "hello_native", kind: "native", summary: "Greets people, natively" },
  { module: "sqlite_ext", kind: "native", summary: "Native module from an app's .app.ntar" },
];
/** An app's grants as the endpoint answers: pending is the declared modules not granted. */
export const grantsOf = (granted: string[], declared: string[]): Grants => ({ granted, declared, pending: declared.filter((m) => !granted.includes(m)), offered });
export const allGranted = grantsOf(["neocloud:http", "neocloud:kv", "neocloud:env", "@neoc/json"], ["neocloud:http", "neocloud:kv", "neocloud:env", "@neoc/json"]);
export const somePending = grantsOf(["neocloud:http", "@neoc/json"], ["neocloud:http", "neocloud:kv", "neocloud:sql", "@neoc/json"]);
export const noneGranted = grantsOf([], ["neocloud:http", "neocloud:kv"]);

export const settings: Settings = { mode: "light", accent: null, radius: 0.625 };

// What the controllers derive from the API's answers, derived here the same way so a story shows what a page shows.
export const nodeViews = cluster.nodes.map(nodeView);
export const projectViews: ProjectView[] = projects.map(projectView);
export const kindViews = kinds.map(sourceKindView);
export const githubHints = sourceHints("github");
export const gitlabHints = sourceHints("gitlab");
export const resources = resourcesOf(bundle);
export const bindings = bindingsOf(bundle, "notes");
export const glance = glanceOf(bundle, projects[0]);
export const emptyGlance = glanceOf(undefined, undefined);
export const secrets = ["API_KEY", "SMTP_PASSWORD"];
export const invokeResult: InvokeResult = { status: 200, node: "node-a", ms: 18, headers: { "content-type": "application/json" }, body: JSON.stringify({ ok: true, notes: 128 }) };
/** The same catalog with its newest release held until its extra modules are accepted. */
export const heldCatalog: CatalogApp = {
  ...catalog,
  releases: catalog.releases.map((r) => (r.tag === "v1.5.0-rc.1" ? { ...r, status: "needs-approval" as const, needs_approval: true, extra: ["@neoc/http", "neocloud:queue"] } : r)),
};
const summaries = Object.fromEntries(offered.map((m) => [m.module, m.summary]));
export const catalogRows: ReleaseRow[] = releaseRows(catalog.releases, summaries);
export const heldRows: ReleaseRow[] = releaseRows(heldCatalog.releases, summaries);
export const webhook: WebhookView = webhookView("http://127.0.0.1:3100", catalog.webhook);
