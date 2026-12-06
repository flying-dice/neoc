//! The adapter registry on Postgres: uploaded Luau adapters, announced to every node when they change.

use crate::Store;
use neocloud_domain::token::sha256_hex;
use neocloud_ports::{
    AdapterInfo, AdapterRegistry, AdapterScript, BoxFuture, Changes, NewAdapter, PortResult,
};
use serde_json::{Value, json};
use sqlx::Row;

/// The channel adapter changes are announced on.
const CHANNEL: &str = "neocloud_adapters";

impl Store {
    async fn announce_adapter(&self, name: &str) {
        // best effort: the registry is already updated, and nodes also reload when they start
        if let Err(error) =
            sqlx::query("SELECT pg_notify($1, $2)").bind(CHANNEL).bind(name).execute(&self.pool).await
        {
            tracing::warn!(adapter = name, %error, "could not announce an adapter change");
        }
    }
}

fn info(row: &sqlx::postgres::PgRow) -> Result<AdapterInfo, sqlx::Error> {
    Ok(AdapterInfo {
        name: row.try_get(0)?,
        port: row.try_get(1)?,
        sha256: row.try_get(2)?,
        config: row.try_get(3)?,
        grants: serde_json::from_value(row.try_get(4)?).unwrap_or_default(),
        active: row.try_get(5)?,
        installed_at: row.try_get(6)?,
        bytes: i64::from(row.try_get::<i32, _>(7)?),
    })
}

const COLUMNS: &str =
    "name, port, sha256, config, grants, active, extract(epoch from installed_at)::float8, length(source)";

impl AdapterRegistry for Store {
    fn install(&self, adapter: NewAdapter) -> BoxFuture<'_, PortResult<AdapterInfo>> {
        Box::pin(async move {
            let row = sqlx::query(sqlx::AssertSqlSafe(format!(
                "INSERT INTO adapters (name, port, sha256, source, config, grants, active) VALUES ($1, $2, $3, $4, $5, $6, $7) \
                 ON CONFLICT (name) DO UPDATE SET port = excluded.port, sha256 = excluded.sha256, source = excluded.source, \
                 config = excluded.config, grants = excluded.grants, active = excluded.active, installed_at = now() \
                 RETURNING {COLUMNS}"
            )))
            .bind(&adapter.name)
            .bind(&adapter.port)
            .bind(sha256_hex(adapter.source.as_bytes()))
            .bind(&adapter.source)
            .bind(&adapter.config)
            .bind(json!(adapter.grants))
            .bind(adapter.active)
            .fetch_one(&self.pool)
            .await?;
            self.announce_adapter(&adapter.name).await;
            Ok(info(&row)?)
        })
    }

    fn list(&self) -> BoxFuture<'_, PortResult<Vec<AdapterInfo>>> {
        Box::pin(async move {
            let rows =
                sqlx::query(sqlx::AssertSqlSafe(format!("SELECT {COLUMNS} FROM adapters ORDER BY name")))
                    .fetch_all(&self.pool)
                    .await?;
            Ok(rows.iter().map(info).collect::<Result<_, _>>()?)
        })
    }

    fn set_active<'a>(&'a self, name: &'a str, active: bool) -> BoxFuture<'a, PortResult<bool>> {
        Box::pin(async move {
            let found = sqlx::query("UPDATE adapters SET active = $2 WHERE name = $1")
                .bind(name)
                .bind(active)
                .execute(&self.pool)
                .await?
                .rows_affected()
                == 1;
            if found {
                self.announce_adapter(name).await;
            }
            Ok(found)
        })
    }

    fn remove<'a>(&'a self, name: &'a str) -> BoxFuture<'a, PortResult<bool>> {
        Box::pin(async move {
            let found = sqlx::query("DELETE FROM adapters WHERE name = $1")
                .bind(name)
                .execute(&self.pool)
                .await?
                .rows_affected()
                == 1;
            if found {
                self.announce_adapter(name).await;
            }
            Ok(found)
        })
    }

    fn active<'a>(&'a self, port: &'a str) -> BoxFuture<'a, PortResult<Vec<AdapterScript>>> {
        Box::pin(async move {
            let rows = sqlx::query(
                "SELECT name, source, config, grants FROM adapters WHERE port = $1 AND active ORDER BY name",
            )
            .bind(port)
            .fetch_all(&self.pool)
            .await?;
            Ok(rows
                .into_iter()
                .map(|row| {
                    Ok(AdapterScript {
                        name: row.try_get(0)?,
                        source: row.try_get(1)?,
                        config: row.try_get(2)?,
                        grants: serde_json::from_value(row.try_get(3)?).unwrap_or_default(),
                    })
                })
                .collect::<Result<_, sqlx::Error>>()?)
        })
    }

    fn changes(&self) -> BoxFuture<'_, PortResult<Box<dyn Changes>>> {
        Box::pin(async move {
            let listener = self.listen(&[CHANNEL]).await?;
            Ok(Box::new(listener) as Box<dyn Changes>)
        })
    }

    fn publish<'a>(&'a self, node: &'a str, running: Value) -> BoxFuture<'a, PortResult<()>> {
        Box::pin(async move {
            sqlx::query("UPDATE nodes SET adapters = $2 WHERE name = $1")
                .bind(node)
                .bind(running)
                .execute(&self.pool)
                .await?;
            Ok(())
        })
    }

    fn running<'a>(&'a self, node: &'a str) -> BoxFuture<'a, PortResult<Option<Value>>> {
        Box::pin(async move {
            Ok(sqlx::query("SELECT adapters FROM nodes WHERE name = $1")
                .bind(node)
                .fetch_optional(&self.pool)
                .await?
                .map(|row| row.try_get(0))
                .transpose()?)
        })
    }
}
