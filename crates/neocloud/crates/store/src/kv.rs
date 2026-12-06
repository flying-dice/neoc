//! The kv port's Postgres adapter.

use neocloud_ports::{BoxFuture, KvEntry, KvPort, PortResult};
use serde_json::Value;
use sqlx::{PgPool, Row};

pub struct PostgresKv(PgPool);

impl PostgresKv {
    pub(crate) fn new(pool: PgPool) -> Self {
        Self(pool)
    }
}

impl KvPort for PostgresKv {
    fn get<'a>(&'a self, app: &'a str, key: &'a str) -> BoxFuture<'a, PortResult<Option<Value>>> {
        Box::pin(async move {
            // an expired row is invisible at once, before the sweep removes it
            let row = sqlx::query("SELECT value FROM kv WHERE app = $1 AND key = $2 AND (expires_at IS NULL OR expires_at > now())")
                .bind(app)
                .bind(key)
                .fetch_optional(&self.0)
                .await?;
            Ok(row.map(|row| row.try_get(0)).transpose()?)
        })
    }

    fn put<'a>(
        &'a self,
        app: &'a str,
        key: &'a str,
        value: Value,
        ttl_secs: Option<f64>,
    ) -> BoxFuture<'a, PortResult<()>> {
        Box::pin(async move {
            sqlx::query(
                "INSERT INTO kv (app, key, value, expires_at) VALUES ($1, $2, $3, now() + make_interval(secs => $4)) \
                 ON CONFLICT (app, key) DO UPDATE SET value = excluded.value, expires_at = excluded.expires_at",
            )
            .bind(app)
            .bind(key)
            .bind(value)
            .bind(ttl_secs)
            .execute(&self.0)
            .await?;
            Ok(())
        })
    }

    fn delete<'a>(&'a self, app: &'a str, key: &'a str) -> BoxFuture<'a, PortResult<bool>> {
        Box::pin(async move {
            Ok(sqlx::query("DELETE FROM kv WHERE app = $1 AND key = $2")
                .bind(app)
                .bind(key)
                .execute(&self.0)
                .await?
                .rows_affected()
                > 0)
        })
    }

    fn list<'a>(
        &'a self,
        app: &'a str,
        prefix: &'a str,
        limit: i64,
    ) -> BoxFuture<'a, PortResult<Vec<KvEntry>>> {
        Box::pin(async move {
            let rows = sqlx::query(
                "SELECT key, value, extract(epoch from expires_at - now())::float8 FROM kv \
                 WHERE app = $1 AND starts_with(key, $2) AND (expires_at IS NULL OR expires_at > now()) \
                 ORDER BY key LIMIT $3",
            )
            .bind(app)
            .bind(prefix)
            .bind(limit)
            .fetch_all(&self.0)
            .await?;
            Ok(rows
                .into_iter()
                .map(|row| {
                    Ok(KvEntry {
                        key: row.try_get(0)?,
                        value: row.try_get(1)?,
                        expires_in_secs: row.try_get(2)?,
                    })
                })
                .collect::<Result<_, sqlx::Error>>()?)
        })
    }

    fn sweep(&self) -> BoxFuture<'_, PortResult<u64>> {
        Box::pin(async move {
            Ok(sqlx::query(
                "DELETE FROM kv WHERE ctid IN (SELECT ctid FROM kv WHERE expires_at <= now() LIMIT 1000 FOR UPDATE SKIP LOCKED)",
            )
            .execute(&self.0)
            .await?
            .rows_affected())
        })
    }
}
