//! The queue port's Postgres adapter: `SKIP LOCKED` claims, visibility timeouts, dead letters.

use neocloud_ports::{BoxFuture, DeadLetter, Message, PortResult, QueuePort};
use serde_json::Value;
use sqlx::{PgPool, Row};

pub struct PostgresQueue(PgPool);

impl PostgresQueue {
    pub(crate) fn new(pool: PgPool) -> Self {
        Self(pool)
    }
}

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
            Ok(row.try_get(0)?)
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
                .map(|row| {
                    Ok(Message {
                        id: row.try_get(0)?,
                        app: row.try_get(1)?,
                        queue: row.try_get(2)?,
                        body: row.try_get(3)?,
                        attempts: row.try_get(4)?,
                    })
                })
                .collect::<Result<_, sqlx::Error>>()?)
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
            insert_dead_letter(&mut *tx, message, reason).await?;
            sqlx::query("DELETE FROM queue_messages WHERE id = $1")
                .bind(message.id)
                .execute(&mut *tx)
                .await?;
            tx.commit().await?;
            Ok(())
        })
    }

    fn dead_letters<'a>(&'a self, app: &'a str) -> BoxFuture<'a, PortResult<Vec<DeadLetter>>> {
        Box::pin(list_dead_letters(&self.0, app))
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
            Ok(rows
                .into_iter()
                .map(|row| Ok((row.try_get(0)?, row.try_get(1)?)))
                .collect::<Result<_, sqlx::Error>>()?)
        })
    }
}

pub(crate) async fn insert_dead_letter(
    executor: impl sqlx::Executor<'_, Database = sqlx::Postgres>,
    message: &Message,
    reason: &str,
) -> PortResult<()> {
    sqlx::query("INSERT INTO dead_letters (app, queue, body, attempts, reason) VALUES ($1, $2, $3, $4, $5)")
        .bind(&message.app)
        .bind(&message.queue)
        .bind(&message.body)
        .bind(message.attempts)
        .bind(reason)
        .execute(executor)
        .await?;
    Ok(())
}

pub(crate) async fn list_dead_letters(pool: &PgPool, app: &str) -> PortResult<Vec<DeadLetter>> {
    let rows = sqlx::query(
        "SELECT id, queue, body, attempts, reason, extract(epoch from at)::float8 FROM dead_letters WHERE app = $1 ORDER BY id",
    )
    .bind(app)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| {
            Ok(DeadLetter {
                id: row.try_get(0)?,
                queue: row.try_get(1)?,
                body: row.try_get(2)?,
                attempts: row.try_get(3)?,
                reason: row.try_get(4)?,
                at: row.try_get(5)?,
            })
        })
        .collect::<Result<_, sqlx::Error>>()?)
}
