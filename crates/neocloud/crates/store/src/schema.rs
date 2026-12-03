//! The schema, one fragment per owner. [`ALL`] is applied in order under an advisory lock when a node connects.

/// Apps, revisions, deployments, secrets, cron claims, node heartbeats and the platform settings.
pub(crate) const CORE: &str = r"
CREATE TABLE IF NOT EXISTS apps (
  name TEXT PRIMARY KEY,
  active_revision TEXT,
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE IF NOT EXISTS revisions (
  app TEXT NOT NULL REFERENCES apps(name),
  id TEXT NOT NULL,
  label TEXT NOT NULL,
  bundle JSONB NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  PRIMARY KEY (app, id)
);
CREATE TABLE IF NOT EXISTS deployments (
  seq BIGSERIAL PRIMARY KEY,
  app TEXT NOT NULL,
  revision TEXT NOT NULL,
  action TEXT NOT NULL,
  at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE IF NOT EXISTS secrets (
  app TEXT NOT NULL,
  name TEXT NOT NULL,
  value TEXT NOT NULL,
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  PRIMARY KEY (app, name)
);
CREATE TABLE IF NOT EXISTS cron_runs (
  app TEXT NOT NULL,
  cron TEXT NOT NULL,
  scheduled_at BIGINT NOT NULL,
  node TEXT NOT NULL,
  PRIMARY KEY (app, cron, scheduled_at)
);
CREATE TABLE IF NOT EXISTS nodes (
  name TEXT PRIMARY KEY,
  started_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  heartbeat_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  loaded JSONB NOT NULL DEFAULT '{}'::jsonb
);
ALTER TABLE nodes ADD COLUMN IF NOT EXISTS adapters JSONB NOT NULL DEFAULT '{}'::jsonb;
ALTER TABLE nodes ADD COLUMN IF NOT EXISTS native JSONB NOT NULL DEFAULT '[]'::jsonb;
CREATE TABLE IF NOT EXISTS platform_settings (
  name TEXT PRIMARY KEY,
  value TEXT NOT NULL
);
";

/// The kv port's Postgres adapter.
pub(crate) const KV: &str = r"
CREATE TABLE IF NOT EXISTS kv (
  app TEXT NOT NULL,
  key TEXT NOT NULL,
  value JSONB NOT NULL,
  expires_at TIMESTAMPTZ,
  PRIMARY KEY (app, key)
);
CREATE INDEX IF NOT EXISTS kv_expiry ON kv (expires_at) WHERE expires_at IS NOT NULL;
";

/// The queue port's Postgres adapter, and the dead letters every queue adapter shares.
pub(crate) const QUEUE: &str = r"
CREATE TABLE IF NOT EXISTS queue_messages (
  id BIGSERIAL PRIMARY KEY,
  app TEXT NOT NULL,
  queue TEXT NOT NULL,
  body JSONB NOT NULL,
  attempts INT NOT NULL DEFAULT 0,
  visible_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS queue_due ON queue_messages (visible_at);
CREATE TABLE IF NOT EXISTS dead_letters (
  id BIGSERIAL PRIMARY KEY,
  app TEXT NOT NULL,
  queue TEXT NOT NULL,
  body JSONB NOT NULL,
  attempts INT NOT NULL,
  reason TEXT NOT NULL,
  at TIMESTAMPTZ NOT NULL DEFAULT now()
);
";

/// The cache port's Postgres adapter.
pub(crate) const CACHE: &str = r"
-- the cache port's Postgres adapter: UNLOGGED (fast, emptied after a crash), which is a cache's contract
CREATE UNLOGGED TABLE IF NOT EXISTS cache_strings (
  app TEXT NOT NULL, key TEXT NOT NULL, value TEXT NOT NULL, expires_at TIMESTAMPTZ,
  PRIMARY KEY (app, key)
) WITH (fillfactor = 70);
CREATE INDEX IF NOT EXISTS cache_strings_expiry ON cache_strings (expires_at) WHERE expires_at IS NOT NULL;
CREATE UNLOGGED TABLE IF NOT EXISTS cache_hashes (
  app TEXT NOT NULL, key TEXT NOT NULL, field TEXT NOT NULL, value TEXT NOT NULL,
  PRIMARY KEY (app, key, field)
);
CREATE UNLOGGED TABLE IF NOT EXISTS cache_zsets (
  app TEXT NOT NULL, key TEXT NOT NULL, member TEXT NOT NULL, score DOUBLE PRECISION NOT NULL,
  PRIMARY KEY (app, key, member)
);
CREATE INDEX IF NOT EXISTS cache_zsets_score ON cache_zsets (app, key, score, member);
";

/// Per-app logs.
pub(crate) const LOGS: &str = r"
CREATE TABLE IF NOT EXISTS logs (
  id BIGSERIAL PRIMARY KEY,
  app TEXT NOT NULL,
  revision TEXT NOT NULL,
  node TEXT NOT NULL,
  level TEXT NOT NULL,
  message TEXT NOT NULL,
  at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS logs_app ON logs (app, id);
";

/// The Kafka queue adapter's coordination state: partition leases and committed offsets.
pub(crate) const KAFKA: &str = r"
-- the queue port's Kafka adapter keeps partition leases and committed offsets in the platform store
CREATE TABLE IF NOT EXISTS kafka_leases (
  topic TEXT NOT NULL, partition INT NOT NULL, node TEXT NOT NULL, expires_at TIMESTAMPTZ NOT NULL,
  PRIMARY KEY (topic, partition)
);
CREATE TABLE IF NOT EXISTS kafka_offsets (
  topic TEXT NOT NULL, partition INT NOT NULL, next_offset BIGINT NOT NULL,
  PRIMARY KEY (topic, partition)
);
";

/// Installed Luau adapters.
pub(crate) const ADAPTERS: &str = r"
-- installed Luau adapters
CREATE TABLE IF NOT EXISTS adapters (
  name TEXT NOT NULL,
  port TEXT NOT NULL,
  sha256 TEXT NOT NULL,
  source TEXT NOT NULL,
  config JSONB NOT NULL DEFAULT '{}'::jsonb,
  grants JSONB NOT NULL DEFAULT '[]'::jsonb,
  active BOOLEAN NOT NULL DEFAULT false,
  installed_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  PRIMARY KEY (name)
);
";

/// The source port: catalog apps and the releases synced for each.
pub(crate) const CATALOG: &str = r"
-- the source port: catalog apps, each with its own source (host, location, token), and the releases synced for each
CREATE TABLE IF NOT EXISTS sources (
  app TEXT PRIMARY KEY,
  kind TEXT NOT NULL,
  api TEXT NOT NULL,
  location TEXT NOT NULL,
  token TEXT,
  who TEXT,
  asset TEXT NOT NULL DEFAULT '',
  auto_deploy BOOLEAN NOT NULL DEFAULT true,
  previews BOOLEAN NOT NULL DEFAULT true,
  hook_token TEXT NOT NULL,
  etag TEXT,
  title TEXT,
  description TEXT,
  synced_at TIMESTAMPTZ,
  sync_error TEXT,
  checked_at TIMESTAMPTZ NOT NULL DEFAULT 'epoch',
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
-- an early store kept shared connections: each app takes its connection's host and token, and the table goes
ALTER TABLE sources ADD COLUMN IF NOT EXISTS kind TEXT;
ALTER TABLE sources ADD COLUMN IF NOT EXISTS api TEXT;
ALTER TABLE sources ADD COLUMN IF NOT EXISTS token TEXT;
ALTER TABLE sources ADD COLUMN IF NOT EXISTS who TEXT;
DO $$ BEGIN
  IF to_regclass('connections') IS NOT NULL
     AND EXISTS (SELECT 1 FROM information_schema.columns WHERE table_name = 'sources' AND column_name = 'connection') THEN
    EXECUTE 'UPDATE sources s SET kind = c.kind, api = c.api, token = c.token, who = c.who FROM connections c WHERE c.name = s.connection';
    ALTER TABLE sources DROP COLUMN connection;
    DROP TABLE connections;
  END IF;
END $$;
CREATE TABLE IF NOT EXISTS source_releases (
  app TEXT NOT NULL,
  tag TEXT NOT NULL,
  name TEXT NOT NULL,
  prerelease BOOLEAN NOT NULL,
  published_at TIMESTAMPTZ,
  asset TEXT,
  asset_url TEXT,
  asset_size BIGINT,
  status TEXT NOT NULL,
  revision TEXT,
  version TEXT,
  error TEXT,
  built_at TIMESTAMPTZ,
  PRIMARY KEY (app, tag)
);
ALTER TABLE source_releases ADD COLUMN IF NOT EXISTS web_url TEXT;
-- a release held for approval: the modules it declares beyond the app's grants, and the manifest's name and description
ALTER TABLE source_releases ADD COLUMN IF NOT EXISTS extra JSONB;
ALTER TABLE source_releases ADD COLUMN IF NOT EXISTS manifest JSONB;
";

/// Zero-trust module grants: the modules an app's VM may `require`.
pub(crate) const GRANTS: &str = r"
CREATE TABLE IF NOT EXISTS app_grants (
  app TEXT NOT NULL,
  module TEXT NOT NULL,
  granted_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  granted_by TEXT NOT NULL,
  PRIMARY KEY (app, module)
);
-- every change to an app's modules, with who or what made it (`console`, `cli`, `dev`, `mcp`, `install`)
CREATE TABLE IF NOT EXISTS grant_history (
  seq BIGSERIAL PRIMARY KEY,
  app TEXT NOT NULL,
  module TEXT NOT NULL,
  action TEXT NOT NULL,
  by TEXT NOT NULL,
  at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS grant_history_app ON grant_history (app, seq);
-- a rollback held for approval: the revision and the modules it needs that the app isn't granted (one per app)
CREATE TABLE IF NOT EXISTS held_rollbacks (
  app TEXT PRIMARY KEY,
  revision TEXT NOT NULL,
  extra JSONB NOT NULL,
  at TIMESTAMPTZ NOT NULL DEFAULT now()
);
";

pub(crate) const ALL: &[&str] = &[CORE, KV, QUEUE, CACHE, LOGS, KAFKA, ADAPTERS, CATALOG, GRANTS];
