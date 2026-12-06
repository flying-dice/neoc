//! Zero-trust module grants: which modules each app's VM may `require`. The rules (what can be declared, what exceeds
//! a grant) are the domain's (`neocloud_domain::apis`); this is where grants are kept and announced.

use crate::{Store, store::CHANNEL};
use neocloud_domain::apis;
use serde::Serialize;
use sqlx::{Postgres, Row, Transaction};
use std::collections::{BTreeMap, BTreeSet};

/// What a deploy or an activation does to the app's grants, in the same transaction.
pub enum GrantChange<'a> {
    /// Leave them as they are.
    Keep,
    /// Grant these as well.
    Add { modules: &'a [String], by: &'a str },
    /// Grant exactly these.
    Replace { modules: &'a [String], by: &'a str },
}

/// The name the migration's completion is kept under in `platform_settings`.
const MIGRATED: &str = "zero_trust_migrated";

impl GrantChange<'_> {
    pub(crate) async fn apply(&self, tx: &mut Transaction<'_, Postgres>, app: &str) -> anyhow::Result<()> {
        let (modules, by) = match self {
            Self::Keep => return Ok(()),
            Self::Add { modules, by } => (*modules, *by),
            Self::Replace { modules, by } => {
                let taken: Vec<String> = sqlx::query_scalar(
                    "DELETE FROM app_grants WHERE app = $1 AND module <> ALL($2) RETURNING module",
                )
                .bind(app)
                .bind(modules)
                .fetch_all(&mut **tx)
                .await?;
                for module in &taken {
                    Self::record(tx, app, module, "revoked", by).await?;
                }
                (*modules, *by)
            }
        };
        for module in modules {
            let added = sqlx::query(
                "INSERT INTO app_grants (app, module, granted_by) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING",
            )
            .bind(app)
            .bind(module)
            .bind(by)
            .execute(&mut **tx)
            .await?
            .rows_affected()
                > 0;
            if added {
                Self::record(tx, app, module, "granted", by).await?;
            }
        }
        Ok(())
    }

    async fn record(
        tx: &mut Transaction<'_, Postgres>,
        app: &str,
        module: &str,
        action: &str,
        by: &str,
    ) -> anyhow::Result<()> {
        sqlx::query("INSERT INTO grant_history (app, module, action, by) VALUES ($1, $2, $3, $4)")
            .bind(app)
            .bind(module)
            .bind(action)
            .bind(by)
            .execute(&mut **tx)
            .await?;
        Ok(())
    }
}

/// One change to an app's modules, as the history shows it.
#[derive(Serialize)]
pub struct GrantEvent {
    pub module: String,
    /// `granted` or `revoked`.
    pub action: String,
    /// Who or what made the change: `console`, `cli`, `dev`, `mcp` or `install`.
    pub by: String,
    /// Unix seconds.
    pub at: f64,
}

impl Store {
    /// The modules granted to the app.
    pub async fn granted_modules(&self, app: &str) -> anyhow::Result<BTreeSet<String>> {
        let rows = sqlx::query_scalar("SELECT module FROM app_grants WHERE app = $1")
            .bind(app)
            .fetch_all(&self.pool)
            .await?;
        Ok(rows.into_iter().collect())
    }

    /// Every app's grants (the refresh's backstop for a missed announcement).
    pub async fn all_granted(&self) -> anyhow::Result<BTreeMap<String, BTreeSet<String>>> {
        let mut all: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for row in sqlx::query("SELECT app, module FROM app_grants").fetch_all(&self.pool).await? {
            all.entry(row.try_get(0)?).or_default().insert(row.try_get(1)?);
        }
        Ok(all)
    }

    /// The app's module changes, newest first, at most `limit`.
    pub async fn grant_history(&self, app: &str, limit: i64) -> anyhow::Result<Vec<GrantEvent>> {
        let rows = sqlx::query("SELECT module, action, by, extract(epoch from at)::float8 FROM grant_history WHERE app = $1 ORDER BY seq DESC LIMIT $2")
            .bind(app)
            .bind(limit)
            .fetch_all(&self.pool)
            .await?;
        Ok(rows
            .into_iter()
            .map(|row| {
                Ok(GrantEvent {
                    module: row.try_get(0)?,
                    action: row.try_get(1)?,
                    by: row.try_get(2)?,
                    at: row.try_get(3)?,
                })
            })
            .collect::<Result<_, sqlx::Error>>()?)
    }

    /// Whether the app has been deployed or added to the catalog.
    pub async fn app_exists(&self, app: &str) -> anyhow::Result<bool> {
        Ok(sqlx::query("SELECT 1 FROM apps WHERE name = $1")
            .bind(app)
            .fetch_optional(&self.pool)
            .await?
            .is_some())
    }

    /// Change the app's grants and announce it, so every node that has the app loaded rebuilds its VMs.
    pub async fn change_grants(&self, app: &str, change: &GrantChange<'_>) -> anyhow::Result<()> {
        let mut tx = self.pool.begin().await?;
        change.apply(&mut tx, app).await?;
        // delivered when the transaction commits
        sqlx::query("SELECT pg_notify($1, $2)").bind(CHANNEL).bind(app).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Take one module back, recording `by`. `false`: it wasn't granted.
    pub async fn revoke_grant(&self, app: &str, module: &str, by: &str) -> anyhow::Result<bool> {
        let mut tx = self.pool.begin().await?;
        let removed = sqlx::query("DELETE FROM app_grants WHERE app = $1 AND module = $2")
            .bind(app)
            .bind(module)
            .execute(&mut *tx)
            .await?
            .rows_affected()
            > 0;
        if removed {
            GrantChange::record(&mut tx, app, module, "revoked", by).await?;
            sqlx::query("SELECT pg_notify($1, $2)").bind(CHANNEL).bind(app).execute(&mut *tx).await?;
        }
        tx.commit().await?;
        Ok(removed)
    }

    /// Once, when a node first meets a store that predates grants: every app already deployed is granted what its
    /// active bundle's code requires, so nothing that works stops working. Runs in the schema transaction (under its
    /// advisory lock) and records itself, so it never runs again.
    pub(crate) async fn migrate_to_zero_trust(tx: &mut Transaction<'_, Postgres>) -> anyhow::Result<()> {
        if sqlx::query("SELECT 1 FROM platform_settings WHERE name = $1")
            .bind(MIGRATED)
            .fetch_optional(&mut **tx)
            .await?
            .is_some()
        {
            return Ok(());
        }
        let rows = sqlx::query(
            "SELECT a.name, coalesce(r.bundle->'files', '{}'::jsonb) FROM apps a JOIN revisions r ON r.app = a.name AND r.id = a.active_revision",
        )
        .fetch_all(&mut **tx)
        .await?;
        for row in rows {
            let app: String = row.try_get(0)?;
            let files: BTreeMap<String, String> = serde_json::from_value(row.try_get(1)?)?;
            let modules: Vec<String> = apis::required_by(&files).into_iter().collect();
            GrantChange::Add { modules: &modules, by: "migration" }.apply(tx, &app).await?;
            if !modules.is_empty() {
                tracing::info!(%app, modules = %modules.join(", "), "granted the modules the deployed app requires (zero-trust migration)");
            }
        }
        sqlx::query("INSERT INTO platform_settings (name, value) VALUES ($1, 'done')")
            .bind(MIGRATED)
            .execute(&mut **tx)
            .await?;
        Ok(())
    }
}
