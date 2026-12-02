//! Ports: the interfaces behind the app-facing platform APIs, and their default Postgres adapters.
//!
//! The VM's `neocloud:*` modules call these traits, never Postgres directly, so a deployment can swap an adapter
//! (Valkey for `kv`, Kafka for `queue`, …) without touching app code or the modules. Every call is already scoped to
//! one app by the host: an adapter never sees another app's data.

use serde::Serialize;
use serde_json::Value;
use sqlx::{PgPool, Row};
use std::{future::Future, pin::Pin};

/// A port method's future: boxed, so the ports can be used as `dyn` trait objects.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;
pub type PortResult<T> = anyhow::Result<T>;

// ---- kv ----------------------------------------------------------------------------------------------------------

#[derive(Serialize)]
pub struct KvEntry {
    pub key: String,
    pub value: Value,
    pub expires_in_secs: Option<f64>,
}

/// `neocloud:kv`: get, put with an optional TTL, delete, list by prefix (lexicographic).
pub trait KvPort: Send + Sync {
    fn get<'a>(&'a self, app: &'a str, key: &'a str) -> BoxFuture<'a, PortResult<Option<Value>>>;
    fn put<'a>(
        &'a self,
        app: &'a str,
        key: &'a str,
        value: Value,
        ttl_secs: Option<f64>,
    ) -> BoxFuture<'a, PortResult<()>>;
    fn delete<'a>(&'a self, app: &'a str, key: &'a str) -> BoxFuture<'a, PortResult<bool>>;
    fn list<'a>(
        &'a self,
        app: &'a str,
        prefix: &'a str,
        limit: i64,
    ) -> BoxFuture<'a, PortResult<Vec<KvEntry>>>;
    /// Remove expired entries in a small batch; any node may run it (rows are claimed with `SKIP LOCKED`).
    fn sweep(&self) -> BoxFuture<'_, PortResult<u64>>;
}

pub struct PostgresKv(pub PgPool);

impl KvPort for PostgresKv {
    fn get<'a>(&'a self, app: &'a str, key: &'a str) -> BoxFuture<'a, PortResult<Option<Value>>> {
        Box::pin(async move {
            // an expired row is invisible at once, before the sweep removes it
            let row = sqlx::query("SELECT value FROM kv WHERE app = $1 AND key = $2 AND (expires_at IS NULL OR expires_at > now())")
                .bind(app)
                .bind(key)
                .fetch_optional(&self.0)
                .await?;
            Ok(row.map(|row| row.get(0)))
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
                .map(|row| KvEntry { key: row.get(0), value: row.get(1), expires_in_secs: row.get(2) })
                .collect())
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

// ---- queue -------------------------------------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize)]
pub struct Message {
    pub id: i64,
    pub app: String,
    pub queue: String,
    pub body: Value,
    /// Deliveries so far, including this one.
    pub attempts: i32,
}

#[derive(Serialize)]
pub struct DeadLetter {
    pub id: i64,
    pub queue: String,
    pub body: Value,
    pub attempts: i32,
    pub reason: String,
    pub at: f64,
}

/// `neocloud:queue`: at-least-once delivery, retries with backoff, dead letters with redrive.
pub trait QueuePort: Send + Sync {
    fn name(&self) -> &'static str;
    fn send<'a>(
        &'a self,
        app: &'a str,
        queue: &'a str,
        body: Value,
        delay_secs: f64,
    ) -> BoxFuture<'a, PortResult<i64>>;
    /// Claim up to `limit` due messages for this node, hidden from other nodes for `visibility_secs`. A node that
    /// dies holding them loses nothing: they reappear when the visibility runs out.
    fn claim(&self, limit: i64, visibility_secs: f64) -> BoxFuture<'_, PortResult<Vec<Message>>>;
    fn ack(&self, id: i64) -> BoxFuture<'_, PortResult<()>>;
    fn retry(&self, id: i64, delay_secs: f64) -> BoxFuture<'_, PortResult<()>>;
    fn dead_letter<'a>(&'a self, message: &'a Message, reason: &'a str) -> BoxFuture<'a, PortResult<()>>;
    fn dead_letters<'a>(&'a self, app: &'a str) -> BoxFuture<'a, PortResult<Vec<DeadLetter>>>;
    fn redrive<'a>(&'a self, app: &'a str) -> BoxFuture<'a, PortResult<u64>>;
    fn depth<'a>(&'a self, app: &'a str) -> BoxFuture<'a, PortResult<Vec<(String, i64)>>>;
}

pub struct PostgresQueue(pub PgPool);

impl QueuePort for PostgresQueue {
    fn name(&self) -> &'static str {
        "postgres"
    }

    fn send<'a>(
        &'a self,
        app: &'a str,
        queue: &'a str,
        body: Value,
        delay_secs: f64,
    ) -> BoxFuture<'a, PortResult<i64>> {
        Box::pin(async move {
            let row = sqlx::query(
                "INSERT INTO queue_messages (app, queue, body, visible_at) VALUES ($1, $2, $3, now() + make_interval(secs => $4)) RETURNING id",
            )
            .bind(app)
            .bind(queue)
            .bind(body)
            .bind(delay_secs)
            .fetch_one(&self.0)
            .await?;
            Ok(row.get(0))
        })
    }

    fn claim(&self, limit: i64, visibility_secs: f64) -> BoxFuture<'_, PortResult<Vec<Message>>> {
        Box::pin(async move {
            let rows = sqlx::query(
                "UPDATE queue_messages SET attempts = attempts + 1, visible_at = now() + make_interval(secs => $2) \
                 WHERE id IN (SELECT id FROM queue_messages WHERE visible_at <= now() ORDER BY id LIMIT $1 FOR UPDATE SKIP LOCKED) \
                 RETURNING id, app, queue, body, attempts",
            )
            .bind(limit)
            .bind(visibility_secs)
            .fetch_all(&self.0)
            .await?;
            Ok(rows
                .into_iter()
                .map(|row| Message {
                    id: row.get(0),
                    app: row.get(1),
                    queue: row.get(2),
                    body: row.get(3),
                    attempts: row.get(4),
                })
                .collect())
        })
    }

    fn ack(&self, id: i64) -> BoxFuture<'_, PortResult<()>> {
        Box::pin(async move {
            sqlx::query("DELETE FROM queue_messages WHERE id = $1").bind(id).execute(&self.0).await?;
            Ok(())
        })
    }

    fn retry(&self, id: i64, delay_secs: f64) -> BoxFuture<'_, PortResult<()>> {
        Box::pin(async move {
            sqlx::query(
                "UPDATE queue_messages SET visible_at = now() + make_interval(secs => $2) WHERE id = $1",
            )
            .bind(id)
            .bind(delay_secs)
            .execute(&self.0)
            .await?;
            Ok(())
        })
    }

    fn dead_letter<'a>(&'a self, message: &'a Message, reason: &'a str) -> BoxFuture<'a, PortResult<()>> {
        Box::pin(async move {
            let mut tx = self.0.begin().await?;
            sqlx::query(
                "INSERT INTO dead_letters (app, queue, body, attempts, reason) VALUES ($1, $2, $3, $4, $5)",
            )
            .bind(&message.app)
            .bind(&message.queue)
            .bind(&message.body)
            .bind(message.attempts)
            .bind(reason)
            .execute(&mut *tx)
            .await?;
            sqlx::query("DELETE FROM queue_messages WHERE id = $1")
                .bind(message.id)
                .execute(&mut *tx)
                .await?;
            tx.commit().await?;
            Ok(())
        })
    }

    fn dead_letters<'a>(&'a self, app: &'a str) -> BoxFuture<'a, PortResult<Vec<DeadLetter>>> {
        Box::pin(async move {
            let rows = sqlx::query(
                "SELECT id, queue, body, attempts, reason, extract(epoch from at)::float8 FROM dead_letters WHERE app = $1 ORDER BY id",
            )
            .bind(app)
            .fetch_all(&self.0)
            .await?;
            Ok(rows
                .into_iter()
                .map(|row| DeadLetter {
                    id: row.get(0),
                    queue: row.get(1),
                    body: row.get(2),
                    attempts: row.get(3),
                    reason: row.get(4),
                    at: row.get(5),
                })
                .collect())
        })
    }

    fn redrive<'a>(&'a self, app: &'a str) -> BoxFuture<'a, PortResult<u64>> {
        Box::pin(async move {
            let mut tx = self.0.begin().await?;
            let moved = sqlx::query("INSERT INTO queue_messages (app, queue, body) SELECT app, queue, body FROM dead_letters WHERE app = $1")
                .bind(app)
                .execute(&mut *tx)
                .await?
                .rows_affected();
            sqlx::query("DELETE FROM dead_letters WHERE app = $1").bind(app).execute(&mut *tx).await?;
            tx.commit().await?;
            Ok(moved)
        })
    }

    fn depth<'a>(&'a self, app: &'a str) -> BoxFuture<'a, PortResult<Vec<(String, i64)>>> {
        Box::pin(async move {
            let rows = sqlx::query(
                "SELECT queue, count(*) FROM queue_messages WHERE app = $1 GROUP BY queue ORDER BY queue",
            )
            .bind(app)
            .fetch_all(&self.0)
            .await?;
            Ok(rows.into_iter().map(|row| (row.get(0), row.get(1))).collect())
        })
    }
}
