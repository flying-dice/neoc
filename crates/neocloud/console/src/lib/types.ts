export type Project = {
  /** The app's qualified name (`<namespace>~<name>`, or the bare name in the default namespace): what the API and the
   * console's links name it by. `namespace` is empty for the default namespace; `name` is the bare name. */
  app: string; namespace: string; name: string; revision: string | null; label: string | null; deployed_at: number;
  modules: number; assets: number; crons: string[]; queues: string[]; vars: number; secrets: number;
  kv: number; tables: number; revisions: number;
  /** The modules the live revision declares, those granted to the app, and the declared ones not granted yet. */
  apis: string[]; granted: string[]; pending: string[];
  source: ProjectSource | null;
};
type ProjectSource = {
  kind: string; location: string; auto_deploy: boolean; title: string | null; description: string | null;
  sync_error: string | null; live: string | null; live_asset: string | null; latest: string | null;
  /** The tag of a release held until its extra modules are accepted, and those modules. */
  needs_approval: string | null; extra: string[];
};
type LoadedApp = { revision: string; vms: number; memory_bytes: number; idle_secs: number; load_ms: number; loaded_from: string };
/** `native` lists the native modules the node offers: none until an app carries its own in its `.app.ntar` (NEOC-768). */
export type ClusterNode = { name: string; heartbeat_age_secs: number; healthy: boolean; loaded: Record<string, LoadedApp>; native: string[] };
export type Cluster = { served_by: string; nodes: ClusterNode[] };
export type Platform = {
  node: string;
  /** Each namespace's own listener, for the namespaces that have one: its bound port and public URL. */
  namespaces?: Record<string, { port: number; url: string | null }>;
  package_uploads?: boolean;
  adapters: Record<string, string | string[]>;
  modules: { platform: string[]; library: string[]; native: string[] };
  limits: { call_budget_ms: number; vm_memory_mb: number; pool_size: number; idle_evict_secs: number; bundle_bytes: number };
  security: { api_token: boolean; secrets_encrypted: boolean };
};
type RevisionRelease = { tag: string; asset: string | null; web_url: string | null; version: string | null };
/** `held`: a rollback to this revision waits for approval; the modules it needs that the app is not granted. */
export type Revision = { id: string; label: string; created_at: number; active: boolean; release: RevisionRelease | null; held: string[] | null };
/** One change to an app's modules and who or what made it (console, cli, dev, mcp or install). */
export type GrantEvent = { module: string; action: "granted" | "revoked"; by: string; at: number };
export type Share = "*" | string[];
export type Grant = { share?: Share; access?: "read" | "write" };
type Binding = { kv?: string; queue?: string; sql?: string };
export type Bundle = {
  entry: string; files: Record<string, string>; vars: Record<string, string>; crons: string[];
  queues: Record<string, { max_retries?: number | null; share?: Share }>;
  /** The modules the app declares it needs. */
  apis?: string[];
  resources?: { kv?: Record<string, Grant>; sql?: Record<string, Grant> };
  bindings?: Record<string, Binding>;
  resource_allowlist?: string[];
  exports?: Record<string, { share?: Share }>;
};
export type LogLine = { id: number; revision: string; node: string; level: string; message: string; at: number };
export type Adapter = { name: string; port: string; sha256: string; config: unknown; grants: string[]; active: boolean; installed_at: number; bytes: number };
export type DeadLetter = { id: number; queue: string; body: unknown; attempts: number; reason: string; at: number };
export type KvEntry = { key: string; value: unknown; expires_in_secs: number | null };
export type SourceKind = { kind: string; title: string };
export type CatalogRelease = {
  tag: string; name: string; prerelease: boolean; published_at: number | null; asset: string | null; asset_size: number | null;
  web_url: string | null;
  status: "available" | "building" | "deployed" | "preview" | "failed" | "no-asset" | "needs-approval" | "superseded";
  revision: string | null; error: string | null; version: string | null; built_at: number | null; live: boolean;
  /** Held: it declares modules beyond the app's grants, listed in `extra`. A newer held release supersedes it (status `superseded`, not held). */
  needs_approval: boolean; extra: string[];
};
export type CatalogApp = {
  app: string; kind: string; source_title: string | null; api: string; host: string; location: string; asset: string;
  token: boolean; who: string | null;
  auto_deploy: boolean; previews: boolean; title: string | null; description: string | null;
  sync_error: string | null; synced_at: number | null; polling_secs: number | null;
  webhook: { path: string; help: string | null };
  live: string | null; latest: string | null; update_available: boolean; releases: CatalogRelease[];
};

/** `native` modules are shared libraries an app carries in its `.app.ntar`. None is offered until NEOC-768: native grants are refused. */
export type ModuleKind = "platform" | "neoc" | "lute" | "native";
export type OfferedModule = { module: string; kind: ModuleKind; summary: string };
/** An app's module grants: what is switched on, what the live revision declares, and the declared ones still off. */
export type Grants = { granted: string[]; declared: string[]; pending: string[]; offered: OfferedModule[] };
/** What a console deploy answers: the new revision, and the declared modules still not granted. */
export type DeployResult = { revision: string; granted?: string[]; pending?: string[]; skipped?: string[] };
/** A module as the Environment page shows it: granted or not, and whether the app asks for it. */
export type ModuleView = OfferedModule & { on: boolean; requested: boolean };
export type ModuleGroup = { kind: ModuleKind; title: string; modules: ModuleView[] };
/** A module a held release adds, with what it is for. */
export type ExtraModule = { module: string; summary: string };

/** A resource the app owns, with who it is shared with in words. */
export type ResourceEntry = { kind: string; name: string; sharing: string };
export type BindingEntry = { name: string; kind: string; owner: string | undefined; resource: string };
export type Row = Record<string, unknown>;
export type InvokeResult = { status: number; node: string; headers: Record<string, string>; body: string; ms: number };
export type QueueSnapshot = { adapter: string; pending: Record<string, number>; dead_letters: DeadLetter[] };
export type SqlTable = { name: string; rows: number };
export type SourceValues = { host: string; location: string; token: string; asset?: string };
export type Glance = { modules: number; assets: number; keys: number; tables: number; vars: number; secrets: number; queues: string[]; crons: string[] };
export type SourceChanges = Partial<Pick<CatalogApp, "asset" | "auto_deploy" | "previews">> & { token?: string };
export type NewSource = { name: string; kind: string; host: string; location: string; token: string; asset: string; autoDeploy: boolean };
export type NewAdapter = { name: string; source: string; config: string; grants: string };

/** A node as the pages show it: what is loaded as a list, and its memory already summed. */
type NodeApp = { key: string; app: string; vms: number; memory_bytes: number; idle_secs: number; load_ms: number; loaded_from: string };
export type NodeView = { name: string; healthy: boolean; heartbeat_age_secs: number; memory_bytes: number; apps: NodeApp[]; native: string[] };
/** A project card's data: the project, whether its source has a newer release than the live one, and what waits for approval. */
export type ProjectView = Project & { updateAvailable: boolean; pendingModules: string[]; heldRelease: string | null };
/** What a release's row may do and how big its archive is, decided by the controller. */
export type ReleaseRow = CatalogRelease & { size: string; canPreview: boolean; canDeploy: boolean; extraModules: ExtraModule[] };
/** What the releases page is busy with: a change to the source, or building one release. */
export type ReleaseAction = { kind: "settings" | "source" | "sync" | "remove" } | { kind: "deploy" | "preview" | "accept"; tag: string };
/** How a source kind reads in forms: its default host and the placeholders. */
export type SourceHints = { defaultHost: string; hostPlaceholder: string; locationPlaceholder: string; tokenPlaceholder: string };
export type SourceKindView = SourceKind & SourceHints;
/** The app's secret webhook URL, and the same with the secret masked for the screen. */
export type WebhookView = { url: string; display: string; help: string | null };
