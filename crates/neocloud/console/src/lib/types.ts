export type Project = {
  name: string; revision: string | null; label: string | null; deployed_at: number;
  modules: number; assets: number; crons: string[]; queues: string[]; vars: number; secrets: number;
  kv: number; tables: number; revisions: number;
};
export type LoadedApp = { revision: string; vms: number; memory_bytes: number; idle_secs: number; load_ms: number; loaded_from: string };
export type Node = { name: string; heartbeat_age_secs: number; healthy: boolean; loaded: Record<string, LoadedApp> };
export type Cluster = { served_by: string; nodes: Node[] };
export type Platform = {
  node: string;
  adapters: Record<string, string | string[]>;
  modules: { platform: string[]; library: string[] };
  limits: { call_budget_ms: number; vm_memory_mb: number; pool_size: number; idle_evict_secs: number; bundle_bytes: number };
  security: { api_token: boolean; secrets_encrypted: boolean };
};
export type Revision = { id: string; label: string; created_at: number; active: boolean };
export type Bundle = { entry: string; files: Record<string, string>; vars: Record<string, string>; crons: string[]; queues: Record<string, { max_retries?: number | null }> };
export type LogLine = { id: number; revision: string; node: string; level: string; message: string; at: number };
export type Adapter = { name: string; port: string; sha256: string; config: unknown; grants: string[]; active: boolean; installed_at: number; bytes: number };
export type DeadLetter = { id: number; queue: string; body: unknown; attempts: number; reason: string; at: number };
export type KvEntry = { key: string; value: unknown; expires_in_secs: number | null };
