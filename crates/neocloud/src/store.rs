//! The platform store: apps, revisions and the active pointer, secrets, cron claims and node heartbeats. Always
//! Postgres, the one required dependency. App-facing data (KV, queues) lives behind ports (see `ports`).

use crate::bundle::Bundle;
use serde::Serialize;
use sqlx::{PgPool, Row, postgres::PgPoolOptions};
use std::collections::BTreeMap;

/// The channel a deploy, rollback or secret change is announced on: the payload is the app's name.
pub const CHANNEL: &str = "neocloud_deploy";

const SCHEMA: &str = r"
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
CREATE TABLE IF NOT EXISTS kv (
  app TEXT NOT NULL,
  key TEXT NOT NULL,
  value JSONB NOT NULL,
  expires_at TIMESTAMPTZ,
  PRIMARY KEY (app, key)
);
CREATE INDEX IF NOT EXISTS kv_expiry ON kv (expires_at) WHERE expires_at IS NOT NULL;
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
-- the queue port's Kafka adapter keeps partition leases and committed offsets in the platform store
CREATE TABLE IF NOT EXISTS kafka_leases (
  topic TEXT NOT NULL, partition INT NOT NULL, node TEXT NOT NULL, expires_at TIMESTAMPTZ NOT NULL,
  PRIMARY KEY (topic, partition)
);
CREATE TABLE IF NOT EXISTS kafka_offsets (
  topic TEXT NOT NULL, partition INT NOT NULL, next_offset BIGINT NOT NULL,
  PRIMARY KEY (topic, partition)
);
CREATE TABLE IF NOT EXISTS kafka_topics (
  app TEXT NOT NULL, queue TEXT NOT NULL, PRIMARY KEY (app, queue)
);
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

/// The channel adapter changes are announced on.
pub const ADAPTER_CHANNEL: &str = "neocloud_adapters";

#[derive(Clone)]
pub struct Store {
    pub pool: PgPool,
    sealer: std::sync::Arc<crate::sealed::Sealer>,
}

#[derive(Serialize)]
pub struct RevisionInfo {
    pub id: String,
    pub label: String,
    pub created_at: f64,
    pub active: bool,
}

#[derive(Serialize)]
pub struct NodeInfo {
    pub name: String,
    pub heartbeat_age_secs: f64,
    pub healthy: bool,
    pub loaded: serde_json::Value,
}

impl Store {
    /// Connect, waiting for Postgres to come up, and create the schema once (an advisory lock keeps three nodes
    /// starting together from racing each other).
    pub async fn connect(url: &str, sealer: crate::sealed::Sealer) -> anyhow::Result<Self> {
        let mut attempt = 0;
        let pool = loop {
            match PgPoolOptions::new().max_connections(16).connect(url).await {
                Ok(pool) => break pool,
                Err(error) if attempt < 30 => {
                    attempt += 1;
                    tracing::info!(%error, "waiting for Postgres");
                    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                }
                Err(error) => return Err(error.into()),
            }
        };
        let mut tx = pool.begin().await?;
        sqlx::query("SELECT pg_advisory_xact_lock(4242)").execute(&mut *tx).await?;
        sqlx::raw_sql(SCHEMA).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(Self { pool, sealer: std::sync::Arc::new(sealer) })
    }

    /// Store a revision and make it active, in one transaction, then announce it. Returns the revision id.
    pub async fn deploy(&self, app: &str, label: &str, bundle: &Bundle) -> anyhow::Result<String> {
        let revision = bundle.revision()?;
        let mut tx = self.pool.begin().await?;
        sqlx::query("INSERT INTO apps (name) VALUES ($1) ON CONFLICT DO NOTHING")
            .bind(app)
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            "INSERT INTO revisions (app, id, label, bundle) VALUES ($1, $2, $3, $4) ON CONFLICT DO NOTHING",
        )
        .bind(app)
        .bind(&revision)
        .bind(label)
        .bind(serde_json::to_value(bundle)?)
        .execute(&mut *tx)
        .await?;
        Self::activate_in(&mut tx, app, &revision, "deploy").await?;
        tx.commit().await?;
        Ok(revision)
    }

    /// Point the app at an earlier revision. Data is untouched.
    pub async fn rollback(&self, app: &str, revision: &str) -> anyhow::Result<bool> {
        let mut tx = self.pool.begin().await?;
        let exists = sqlx::query("SELECT 1 FROM revisions WHERE app = $1 AND id = $2")
            .bind(app)
            .bind(revision)
            .fetch_optional(&mut *tx)
            .await?
            .is_some();
        if !exists {
            return Ok(false);
        }
        Self::activate_in(&mut tx, app, revision, "rollback").await?;
        tx.commit().await?;
        Ok(true)
    }

    async fn activate_in(
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        app: &str,
        revision: &str,
        action: &str,
    ) -> anyhow::Result<()> {
        sqlx::query("UPDATE apps SET active_revision = $2, updated_at = now() WHERE name = $1")
            .bind(app)
            .bind(revision)
            .execute(&mut **tx)
            .await?;
        sqlx::query("INSERT INTO deployments (app, revision, action) VALUES ($1, $2, $3)")
            .bind(app)
            .bind(revision)
            .bind(action)
            .execute(&mut **tx)
            .await?;
        // delivered when the transaction commits, so no node can hear of a revision it cannot read yet
        sqlx::query("SELECT pg_notify($1, $2)").bind(CHANNEL).bind(app).execute(&mut **tx).await?;
        Ok(())
    }

    /// Announce that an app's loaded VMs must be rebuilt (a secret changed).
    pub async fn announce(&self, app: &str) -> anyhow::Result<()> {
        sqlx::query("SELECT pg_notify($1, $2)").bind(CHANNEL).bind(app).execute(&self.pool).await?;
        Ok(())
    }

    pub async fn active_revision(&self, app: &str) -> anyhow::Result<Option<String>> {
        Ok(sqlx::query("SELECT active_revision FROM apps WHERE name = $1")
            .bind(app)
            .fetch_optional(&self.pool)
            .await?
            .and_then(|row| row.get::<Option<String>, _>(0)))
    }

    /// Each app's active revision and what it holds, summarised in SQL from the stored bundle.
    pub async fn projects(&self) -> anyhow::Result<serde_json::Value> {
        Ok(sqlx::query_scalar(
            "SELECT coalesce(json_agg(p ORDER BY p.name), '[]'::json) FROM ( \
               SELECT a.name, a.active_revision AS revision, r.label, extract(epoch from a.updated_at)::float8 AS deployed_at, \
                 (SELECT count(*) FROM jsonb_object_keys(coalesce(r.bundle->'files', '{}')) k WHERE k LIKE '%.luau')::int AS modules, \
                 (SELECT count(*) FROM jsonb_object_keys(coalesce(r.bundle->'files', '{}')) k WHERE k LIKE 'public/%')::int AS assets, \
                 coalesce(r.bundle->'crons', '[]'::jsonb) AS crons, \
                 (SELECT coalesce(json_agg(k), '[]'::json) FROM jsonb_object_keys(coalesce(r.bundle->'queues', '{}')) k) AS queues, \
                 (SELECT count(*) FROM jsonb_object_keys(coalesce(r.bundle->'vars', '{}')))::int AS vars, \
                 (SELECT count(*) FROM secrets s WHERE s.app = a.name)::int AS secrets, \
                 (SELECT count(*) FROM kv WHERE kv.app = a.name)::int AS kv, \
                 (SELECT count(*) FROM pg_tables t WHERE t.schemaname = 'nc_app_' || replace(a.name, '-', '_'))::int AS tables, \
                 (SELECT count(*) FROM revisions r2 WHERE r2.app = a.name)::int AS revisions \
               FROM apps a LEFT JOIN revisions r ON r.app = a.name AND r.id = a.active_revision) p",
        )
        .fetch_one(&self.pool)
        .await?)
    }

    pub async fn active_revisions(&self) -> anyhow::Result<BTreeMap<String, String>> {
        let rows = sqlx::query("SELECT name, active_revision FROM apps WHERE active_revision IS NOT NULL")
            .fetch_all(&self.pool)
            .await?;
        Ok(rows.into_iter().map(|row| (row.get(0), row.get(1))).collect())
    }

    pub async fn bundle(&self, app: &str, revision: &str) -> anyhow::Result<Option<Bundle>> {
        let row = sqlx::query("SELECT bundle FROM revisions WHERE app = $1 AND id = $2")
            .bind(app)
            .bind(revision)
            .fetch_optional(&self.pool)
            .await?;
        Ok(match row {
            Some(row) => Some(serde_json::from_value(row.get::<serde_json::Value, _>(0))?),
            None => None,
        })
    }

    pub async fn revisions(&self, app: &str) -> anyhow::Result<Vec<RevisionInfo>> {
        let active = self.active_revision(app).await?;
        let rows = sqlx::query(
            "SELECT id, label, extract(epoch from created_at)::float8 FROM revisions WHERE app = $1 ORDER BY created_at DESC",
        )
        .bind(app)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| {
                let id: String = row.get(0);
                RevisionInfo {
                    active: active.as_deref() == Some(id.as_str()),
                    id,
                    label: row.get(1),
                    created_at: row.get(2),
                }
            })
            .collect())
    }

    /// Apps whose active revision declares crons, with those crons.
    pub async fn scheduled(&self) -> anyhow::Result<Vec<(String, Vec<String>)>> {
        let rows = sqlx::query(
            "SELECT a.name, r.bundle->'crons' FROM apps a JOIN revisions r ON r.app = a.name AND r.id = a.active_revision \
             WHERE jsonb_array_length(coalesce(r.bundle->'crons', '[]'::jsonb)) > 0",
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| {
                let crons: Vec<String> = serde_json::from_value(row.get(1)).unwrap_or_default();
                (row.get(0), crons)
            })
            .collect())
    }

    /// Claim one occurrence of a cron: exactly one node wins, with no leader.
    pub async fn claim_cron(&self, app: &str, cron: &str, minute: i64, node: &str) -> anyhow::Result<bool> {
        Ok(sqlx::query("INSERT INTO cron_runs (app, cron, scheduled_at, node) VALUES ($1, $2, $3, $4) ON CONFLICT DO NOTHING")
            .bind(app)
            .bind(cron)
            .bind(minute)
            .bind(node)
            .execute(&self.pool)
            .await?
            .rows_affected()
            == 1)
    }

    /// The app's secrets, decrypted, for building its VMs. Values never leave the node otherwise.
    pub async fn secrets(&self, app: &str) -> anyhow::Result<BTreeMap<String, String>> {
        let rows = sqlx::query("SELECT name, value FROM secrets WHERE app = $1").bind(app).fetch_all(&self.pool).await?;
        rows.into_iter()
            .map(|row| {
                let (name, stored): (String, String) = (row.get(0), row.get(1));
                Ok((name, self.sealer.open(&stored)?))
            })
            .collect()
    }

    pub async fn secret_names(&self, app: &str) -> anyhow::Result<Vec<String>> {
        let rows = sqlx::query("SELECT name FROM secrets WHERE app = $1 ORDER BY name")
            .bind(app)
            .fetch_all(&self.pool)
            .await?;
        Ok(rows.into_iter().map(|row| row.get(0)).collect())
    }

    pub async fn set_secret(&self, app: &str, name: &str, value: &str) -> anyhow::Result<()> {
        sqlx::query(
            "INSERT INTO secrets (app, name, value) VALUES ($1, $2, $3) \
             ON CONFLICT (app, name) DO UPDATE SET value = excluded.value, updated_at = now()",
        )
        .bind(app)
        .bind(name)
        .bind(self.sealer.seal(value)?)
        .execute(&self.pool)
        .await?;
        self.announce(app).await
    }

    pub async fn delete_secret(&self, app: &str, name: &str) -> anyhow::Result<bool> {
        let removed = sqlx::query("DELETE FROM secrets WHERE app = $1 AND name = $2")
            .bind(app)
            .bind(name)
            .execute(&self.pool)
            .await?
            .rows_affected()
            > 0;
        if removed {
            self.announce(app).await?;
        }
        Ok(removed)
    }

    pub async fn heartbeat(&self, node: &str, loaded: serde_json::Value) -> anyhow::Result<()> {
        sqlx::query(
            "INSERT INTO nodes (name, loaded) VALUES ($1, $2) \
             ON CONFLICT (name) DO UPDATE SET heartbeat_at = now(), loaded = excluded.loaded",
        )
        .bind(node)
        .bind(loaded)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn nodes(&self) -> anyhow::Result<Vec<NodeInfo>> {
        let rows = sqlx::query(
            "SELECT name, extract(epoch from now() - heartbeat_at)::float8, loaded FROM nodes ORDER BY name",
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| {
                let age: f64 = row.get(1);
                NodeInfo {
                    name: row.get(0),
                    heartbeat_age_secs: age,
                    healthy: age < 15.0,
                    loaded: row.get(2),
                }
            })
            .collect())
    }
}

impl Store {
    /// Revisions exist for previews even when they aren't active.
    pub async fn has_revision(&self, app: &str, revision: &str) -> anyhow::Result<bool> {
        Ok(sqlx::query("SELECT 1 FROM revisions WHERE app = $1 AND id = $2")
            .bind(app)
            .bind(revision)
            .fetch_optional(&self.pool)
            .await?
            .is_some())
    }

    pub async fn set_adapters(&self, node: &str, adapters: serde_json::Value) -> anyhow::Result<()> {
        sqlx::query("UPDATE nodes SET adapters = $2 WHERE name = $1").bind(node).bind(adapters).execute(&self.pool).await?;
        Ok(())
    }
}
