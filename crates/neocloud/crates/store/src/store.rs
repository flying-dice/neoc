//! The platform store: apps, revisions and the active pointer, secrets, cron claims and node heartbeats. Always
//! Postgres, the one required dependency. App-facing data (KV, queues) lives behind ports (see `ports`).

use crate::{GrantChange, Listener, PostgresCache, PostgresKv, PostgresQueue, PostgresSql, logs, schema};
use neocloud_domain::{bundle::Bundle, sealed::Sealer, token::random_hex};
use neocloud_ports::{Logs, Record};
use serde::Serialize;
use sqlx::{
    PgPool, Row,
    postgres::{PgListener, PgPoolOptions},
};
use std::{collections::BTreeMap, sync::Arc};
use tokio::sync::mpsc;

/// The channel a deploy, rollback or secret change is announced on: the payload is the app's name.
pub const CHANNEL: &str = "neocloud_deploy";

/// The name the secret the app SQL logins' passwords derive from is kept under in `platform_settings`.
const APPS_SECRET: &str = "apps_secret";

#[derive(Clone)]
pub struct Store {
    pub(crate) pool: PgPool,
    pub(crate) sealer: Arc<Sealer>,
    /// What the passwords of the app SQL logins derive from (see [`PostgresSql`]).
    apps_secret: Arc<str>,
}

#[derive(Serialize)]
pub struct RevisionSummary {
    pub id: String,
    pub label: String,
    pub created_at: f64,
    pub active: bool,
    /// The catalog release this revision was built from (`tag`, `asset`, `web_url`), if it was.
    pub release: Option<serde_json::Value>,
    /// A rollback to this revision is held for approval: the modules it needs that the app isn't granted.
    pub held: Option<Vec<String>>,
}

#[derive(Serialize)]
pub struct NodeStatus {
    pub name: String,
    pub heartbeat_age_secs: f64,
    pub healthy: bool,
    pub loaded: serde_json::Value,
    /// The native modules installed on the node.
    pub native: Vec<String>,
}

impl Store {
    /// Connect, waiting for Postgres to come up, and create the schema once (an advisory lock keeps three nodes
    /// starting together from racing each other).
    pub async fn connect(url: &str, sealer: Sealer) -> anyhow::Result<Self> {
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
        for fragment in schema::ALL {
            sqlx::raw_sql(*fragment).execute(&mut *tx).await?;
        }
        let apps_secret = Self::platform_secret(&mut tx, &sealer, APPS_SECRET).await?;
        Self::migrate_to_zero_trust(&mut tx).await?;
        tx.commit().await?;
        Ok(Self { pool, sealer: Arc::new(sealer), apps_secret: apps_secret.into() })
    }

    /// A random secret kept (sealed) in `platform_settings`, made the first time any node asks.
    async fn platform_secret(
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        sealer: &Sealer,
        name: &str,
    ) -> anyhow::Result<String> {
        let stored: Option<String> =
            sqlx::query_scalar("SELECT value FROM platform_settings WHERE name = $1")
                .bind(name)
                .fetch_optional(&mut **tx)
                .await?;
        if let Some(stored) = stored {
            return sealer.open(&stored);
        }
        let secret = random_hex(32)?;
        sqlx::query("INSERT INTO platform_settings (name, value) VALUES ($1, $2)")
            .bind(name)
            .bind(sealer.seal(&secret)?)
            .execute(&mut **tx)
            .await?;
        Ok(secret)
    }

    /// The `kv` port on this store.
    pub fn kv(&self) -> PostgresKv {
        PostgresKv::new(self.pool.clone())
    }

    /// The `queue` port on this store.
    pub fn queue(&self) -> PostgresQueue {
        PostgresQueue::new(self.pool.clone())
    }

    /// The `cache` port on this store.
    pub fn cache(&self) -> PostgresCache {
        PostgresCache::new(self.pool.clone())
    }

    /// The `sql` port on this store: each app's schema, on its own login.
    pub fn sql(&self) -> PostgresSql {
        PostgresSql::new(self.pool.clone(), &self.apps_secret)
    }

    /// Start the log writer and return the handle apps' records are queued on. `fanout` receives every batch too
    /// (the telemetry sinks).
    pub fn start_logs(&self, fanout: mpsc::Sender<Vec<Record>>) -> Logs {
        logs::start(self.pool.clone(), fanout)
    }

    /// Lines of an app's log, oldest first, newest `limit` after `after`.
    pub async fn log_lines(
        &self,
        app: &str,
        after: i64,
        level: Option<&str>,
        limit: i64,
    ) -> anyhow::Result<Vec<logs::Line>> {
        logs::query(&self.pool, app, after, level, limit).await
    }

    /// Drop log records older than `retention_days` (any node may run it).
    pub async fn sweep_logs(&self, retention_days: i32) -> anyhow::Result<u64> {
        logs::sweep(&self.pool, retention_days).await
    }

    /// A connection that hears the announcements on `channels`.
    pub async fn listen(&self, channels: &[&str]) -> anyhow::Result<Listener> {
        let mut listener = PgListener::connect_with(&self.pool).await?;
        listener.listen_all(channels.iter().copied()).await?;
        Ok(Listener::new(listener))
    }

    /// Delete an app and everything it owns: revisions, grants and their history, secrets, logs, KV (its default
    /// namespace and the named ones), queued messages and dead letters, cron claims, its catalog source and releases,
    /// and its SQL databases (each role with its schema). The rest of the platform is untouched; the caller announces it.
    pub async fn delete_app(&self, app: &str) -> anyhow::Result<bool> {
        // first, so a failure leaves the app in place and the deletion can be tried again
        PostgresSql::drop_databases(&self.pool, app).await?;
        let mut tx = self.pool.begin().await?;
        // the named namespaces are kept as `<app>.<name>`; the prefix is compared as text, since in `LIKE` an underscore
        // in the app's name would match any character
        sqlx::query("DELETE FROM kv WHERE app = $1 OR starts_with(app, $1 || '.')")
            .bind(app)
            .execute(&mut *tx)
            .await?;
        for table in [
            "revisions",
            "deployments",
            "secrets",
            "cron_runs",
            "queue_messages",
            "dead_letters",
            "logs",
            "app_grants",
            "grant_history",
            "held_rollbacks",
            "sources",
            "source_releases",
        ] {
            sqlx::query(sqlx::AssertSqlSafe(format!("DELETE FROM {table} WHERE app = $1")))
                .bind(app)
                .execute(&mut *tx)
                .await?;
        }
        let existed = sqlx::query("DELETE FROM apps WHERE name = $1")
            .bind(app)
            .execute(&mut *tx)
            .await?
            .rows_affected()
            > 0;
        tx.commit().await?;
        Ok(existed)
    }

    /// Remove log lines of an app that no longer exists: records still queued on some node when it was deleted land
    /// after the deletion, so the caller runs this again once the writers have flushed.
    pub async fn purge_orphan_logs(&self, app: &str) -> anyhow::Result<u64> {
        let done = sqlx::query(
            "DELETE FROM logs WHERE app = $1 AND NOT EXISTS (SELECT 1 FROM apps WHERE name = $1)",
        )
        .bind(app)
        .execute(&self.pool)
        .await?;
        Ok(done.rows_affected())
    }

    /// Whether Postgres answers.
    pub async fn ping(&self) -> anyhow::Result<()> {
        sqlx::query("SELECT 1").execute(&self.pool).await?;
        Ok(())
    }

    /// Store a revision and make it active, in one transaction, then announce it. Returns the revision id. `grants`
    /// changes the app's grants in the same transaction, so the nodes that rebuild see both.
    pub async fn deploy(
        &self,
        app: &str,
        label: &str,
        bundle: &Bundle,
        grants: &GrantChange<'_>,
    ) -> anyhow::Result<String> {
        let mut tx = self.pool.begin().await?;
        let revision = Self::store_in(&mut tx, app, label, bundle).await?;
        grants.apply(&mut tx, app).await?;
        Self::activate_in(&mut tx, app, &revision, "deploy").await?;
        tx.commit().await?;
        Ok(revision)
    }

    /// Store a revision without making it active: a preview. Returns the revision id.
    pub async fn store_revision(&self, app: &str, label: &str, bundle: &Bundle) -> anyhow::Result<String> {
        let mut tx = self.pool.begin().await?;
        let revision = Self::store_in(&mut tx, app, label, bundle).await?;
        tx.commit().await?;
        Ok(revision)
    }

    async fn store_in(
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        app: &str,
        label: &str,
        bundle: &Bundle,
    ) -> anyhow::Result<String> {
        let revision = bundle.revision()?;
        sqlx::query("INSERT INTO apps (name) VALUES ($1) ON CONFLICT DO NOTHING")
            .bind(app)
            .execute(&mut **tx)
            .await?;
        sqlx::query(
            "INSERT INTO revisions (app, id, label, bundle) VALUES ($1, $2, $3, $4) ON CONFLICT DO NOTHING",
        )
        .bind(app)
        .bind(&revision)
        .bind(label)
        .bind(serde_json::to_value(bundle)?)
        .execute(&mut **tx)
        .await?;
        Ok(revision)
    }

    /// Make a stored revision active and announce it (a catalog release built before, deployed again).
    pub async fn activate(
        &self,
        app: &str,
        revision: &str,
        action: &str,
        grants: &GrantChange<'_>,
    ) -> anyhow::Result<()> {
        let mut tx = self.pool.begin().await?;
        grants.apply(&mut tx, app).await?;
        Self::activate_in(&mut tx, app, revision, action).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Point the app at an earlier revision, changing its grants in the same step as `grants` says. Data is
    /// untouched.
    pub async fn rollback(
        &self,
        app: &str,
        revision: &str,
        grants: &GrantChange<'_>,
    ) -> anyhow::Result<bool> {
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
        grants.apply(&mut tx, app).await?;
        Self::activate_in(&mut tx, app, revision, "rollback").await?;
        tx.commit().await?;
        Ok(true)
    }

    /// Hold a rollback for approval, in place of any held before (only the newest waits). The live revision stays.
    pub async fn hold_rollback(&self, app: &str, revision: &str, extra: &[String]) -> anyhow::Result<()> {
        sqlx::query(
            "INSERT INTO held_rollbacks (app, revision, extra) VALUES ($1, $2, $3) \
             ON CONFLICT (app) DO UPDATE SET revision = excluded.revision, extra = excluded.extra, at = now()",
        )
        .bind(app)
        .bind(revision)
        .bind(serde_json::json!(extra))
        .execute(&self.pool)
        .await?;
        Ok(())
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
        // whatever was waiting to be rolled back to is overtaken
        sqlx::query("DELETE FROM held_rollbacks WHERE app = $1").bind(app).execute(&mut **tx).await?;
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
            .map(|row| row.try_get::<Option<String>, _>(0))
            .transpose()?
            .flatten())
    }

    /// Each app's active revision and what it holds, summarised in SQL from the stored bundle.
    pub async fn projects(&self) -> anyhow::Result<serde_json::Value> {
        Ok(sqlx::query_scalar(
            "SELECT coalesce(json_agg(p ORDER BY p.name), '[]'::json) FROM ( \
               SELECT a.name, a.active_revision AS revision, r.label, extract(epoch from a.updated_at)::float8 AS deployed_at, \
                 (SELECT count(*) FROM jsonb_object_keys(coalesce(r.bundle->'files', '{}')) k WHERE k LIKE '%.luau')::int AS modules, \
                 (SELECT count(*) FROM jsonb_object_keys(coalesce(r.bundle->'files', '{}')) k WHERE k LIKE 'public/%')::int AS assets, \
                 coalesce(r.bundle->'crons', '[]'::jsonb) AS crons, \
                 coalesce(r.bundle->'apis', '[]'::jsonb) AS apis, \
                 (SELECT coalesce(json_agg(g.module ORDER BY g.module), '[]'::json) FROM app_grants g WHERE g.app = a.name) AS granted, \
                 (SELECT coalesce(json_agg(d ORDER BY d), '[]'::json) FROM jsonb_array_elements_text(coalesce(r.bundle->'apis', '[]'::jsonb)) d \
                  WHERE NOT EXISTS (SELECT 1 FROM app_grants g WHERE g.app = a.name AND g.module = d)) AS pending, \
                 (SELECT coalesce(json_agg(k), '[]'::json) FROM jsonb_object_keys(coalesce(r.bundle->'queues', '{}')) k) AS queues, \
                 (SELECT count(*) FROM jsonb_object_keys(coalesce(r.bundle->'vars', '{}')))::int AS vars, \
                 (SELECT count(*) FROM secrets s WHERE s.app = a.name)::int AS secrets, \
                 (SELECT count(*) FROM kv WHERE kv.app = a.name)::int AS kv, \
                 (SELECT count(*) FROM pg_tables t WHERE t.schemaname = 'nc_app_' || replace(a.name, '-', '_'))::int AS tables, \
                 (SELECT count(*) FROM revisions r2 WHERE r2.app = a.name)::int AS revisions, \
                 (SELECT json_build_object('kind', s.kind, 'location', s.location, \
                    'auto_deploy', s.auto_deploy, 'title', s.title, 'description', s.description, 'sync_error', s.sync_error, \
                    'live', (SELECT sr.tag FROM source_releases sr WHERE sr.app = a.name AND sr.revision = a.active_revision \
                             ORDER BY sr.published_at DESC NULLS LAST LIMIT 1), \
                    'live_asset', (SELECT sr.asset FROM source_releases sr WHERE sr.app = a.name AND sr.revision = a.active_revision \
                             ORDER BY sr.published_at DESC NULLS LAST LIMIT 1), \
                    'latest', (SELECT sr.tag FROM source_releases sr WHERE sr.app = a.name AND NOT sr.prerelease AND sr.asset IS NOT NULL \
                               ORDER BY sr.published_at DESC NULLS LAST LIMIT 1), \
                    'needs_approval', (SELECT sr.tag FROM source_releases sr WHERE sr.app = a.name AND sr.status = 'needs-approval' \
                               ORDER BY sr.published_at DESC NULLS LAST LIMIT 1), \
                    'extra', (SELECT sr.extra FROM source_releases sr WHERE sr.app = a.name AND sr.status = 'needs-approval' \
                               ORDER BY sr.published_at DESC NULLS LAST LIMIT 1)) \
                  FROM sources s WHERE s.app = a.name) AS source \
               FROM apps a LEFT JOIN revisions r ON r.app = a.name AND r.id = a.active_revision) p",
        )
        .fetch_one(&self.pool)
        .await?)
    }

    pub async fn active_revisions(&self) -> anyhow::Result<BTreeMap<String, String>> {
        let rows = sqlx::query("SELECT name, active_revision FROM apps WHERE active_revision IS NOT NULL")
            .fetch_all(&self.pool)
            .await?;
        Ok(rows
            .into_iter()
            .map(|row| Ok((row.try_get(0)?, row.try_get(1)?)))
            .collect::<Result<_, sqlx::Error>>()?)
    }

    pub async fn bundle(&self, app: &str, revision: &str) -> anyhow::Result<Option<Bundle>> {
        let row = sqlx::query("SELECT bundle FROM revisions WHERE app = $1 AND id = $2")
            .bind(app)
            .bind(revision)
            .fetch_optional(&self.pool)
            .await?;
        Ok(match row {
            Some(row) => Some(serde_json::from_value(row.try_get::<serde_json::Value, _>(0)?)?),
            None => None,
        })
    }

    pub async fn revisions(&self, app: &str) -> anyhow::Result<Vec<RevisionSummary>> {
        let active = self.active_revision(app).await?;
        let rows = sqlx::query(
            "SELECT r.id, r.label, extract(epoch from r.created_at)::float8, \
               (SELECT json_build_object('tag', sr.tag, 'asset', sr.asset, 'web_url', sr.web_url, 'version', sr.version) \
                FROM source_releases sr WHERE sr.app = r.app AND sr.revision = r.id \
                ORDER BY sr.published_at DESC NULLS LAST LIMIT 1), \
               (SELECT h.extra FROM held_rollbacks h WHERE h.app = r.app AND h.revision = r.id) \
             FROM revisions r WHERE r.app = $1 ORDER BY r.created_at DESC",
        )
        .bind(app)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| {
                let id: String = row.try_get(0)?;
                Ok(RevisionSummary {
                    active: active.as_deref() == Some(id.as_str()),
                    id,
                    label: row.try_get(1)?,
                    created_at: row.try_get(2)?,
                    release: row.try_get(3)?,
                    held: row
                        .try_get::<Option<serde_json::Value>, _>(4)?
                        .and_then(|extra| serde_json::from_value(extra).ok()),
                })
            })
            .collect::<Result<_, sqlx::Error>>()?)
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
                let crons: Vec<String> = serde_json::from_value(row.try_get(1)?).unwrap_or_default();
                Ok((row.try_get(0)?, crons))
            })
            .collect::<Result<_, sqlx::Error>>()?)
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
        let rows = sqlx::query("SELECT name, value FROM secrets WHERE app = $1")
            .bind(app)
            .fetch_all(&self.pool)
            .await?;
        rows.into_iter()
            .map(|row| {
                let (name, stored): (String, String) = (row.try_get(0)?, row.try_get(1)?);
                Ok((name, self.sealer.open(&stored)?))
            })
            .collect()
    }

    pub async fn secret_names(&self, app: &str) -> anyhow::Result<Vec<String>> {
        Ok(sqlx::query_scalar("SELECT name FROM secrets WHERE app = $1 ORDER BY name")
            .bind(app)
            .fetch_all(&self.pool)
            .await?)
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

    pub async fn heartbeat(
        &self,
        node: &str,
        loaded: serde_json::Value,
        native: &[String],
    ) -> anyhow::Result<()> {
        sqlx::query(
            "INSERT INTO nodes (name, loaded, native) VALUES ($1, $2, $3) \
             ON CONFLICT (name) DO UPDATE SET heartbeat_at = now(), loaded = excluded.loaded, native = excluded.native",
        )
        .bind(node)
        .bind(loaded)
        .bind(serde_json::json!(native))
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn nodes(&self) -> anyhow::Result<Vec<NodeStatus>> {
        let rows = sqlx::query(
            "SELECT name, extract(epoch from now() - heartbeat_at)::float8, loaded, native FROM nodes ORDER BY name",
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| {
                let age: f64 = row.try_get(1)?;
                Ok(NodeStatus {
                    name: row.try_get(0)?,
                    heartbeat_age_secs: age,
                    healthy: age < 15.0,
                    loaded: row.try_get(2)?,
                    native: serde_json::from_value(row.try_get(3)?).unwrap_or_default(),
                })
            })
            .collect::<Result<_, sqlx::Error>>()?)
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
}
