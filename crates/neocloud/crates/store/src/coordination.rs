//! The coordination port on Postgres: partition leases, committed offsets, live nodes and dead letters for queue
//! adapters that carry their messages elsewhere (Kafka).

use crate::{
    Store,
    queue::{insert_dead_letter, list_dead_letters},
};
use neocloud_ports::{BoxFuture, Coordination, DeadLetter, Message, PortResult};
use serde_json::Value;
use sqlx::Row;

impl Coordination for Store {
    fn live_nodes(&self) -> BoxFuture<'_, PortResult<i64>> {
        Box::pin(async move {
            let row =
                sqlx::query("SELECT count(*) FROM nodes WHERE heartbeat_at > now() - interval '15 seconds'")
                    .fetch_one(&self.pool)
                    .await?;
            Ok(row.try_get(0)?)
        })
    }

    fn lease<'a>(
        &'a self,
        topic: &'a str,
        partition: i32,
        node: &'a str,
        ttl_secs: f64,
        takeover: bool,
    ) -> BoxFuture<'a, PortResult<bool>> {
        Box::pin(async move {
            let row = sqlx::query(
                "INSERT INTO kafka_leases (topic, partition, node, expires_at) \
                 VALUES ($1, $2, $3, now() + make_interval(secs => $4)) \
                 ON CONFLICT (topic, partition) DO UPDATE SET node = excluded.node, expires_at = excluded.expires_at \
                 WHERE kafka_leases.node = excluded.node OR (kafka_leases.expires_at < now() AND $5) \
                 RETURNING node",
            )
            .bind(topic)
            .bind(partition)
            .bind(node)
            .bind(ttl_secs)
            .bind(takeover)
            .fetch_optional(&self.pool)
            .await?;
            Ok(row.is_some())
        })
    }

    fn release<'a>(&'a self, topic: &'a str, partition: i32, node: &'a str) -> BoxFuture<'a, PortResult<()>> {
        Box::pin(async move {
            sqlx::query("DELETE FROM kafka_leases WHERE topic = $1 AND partition = $2 AND node = $3")
                .bind(topic)
                .bind(partition)
                .bind(node)
                .execute(&self.pool)
                .await?;
            Ok(())
        })
    }

    fn committed<'a>(&'a self, topic: &'a str, partition: i32) -> BoxFuture<'a, PortResult<Option<i64>>> {
        Box::pin(async move {
            Ok(sqlx::query("SELECT next_offset FROM kafka_offsets WHERE topic = $1 AND partition = $2")
                .bind(topic)
                .bind(partition)
                .fetch_optional(&self.pool)
                .await?
                .map(|row| row.try_get(0))
                .transpose()?)
        })
    }

    fn reset<'a>(&'a self, topic: &'a str, partition: i32, offset: i64) -> BoxFuture<'a, PortResult<()>> {
        Box::pin(async move {
            sqlx::query("UPDATE kafka_offsets SET next_offset = $3 WHERE topic = $1 AND partition = $2")
                .bind(topic)
                .bind(partition)
                .bind(offset)
                .execute(&self.pool)
                .await?;
            Ok(())
        })
    }

    fn commit<'a>(
        &'a self,
        topic: &'a str,
        partition: i32,
        offset: i64,
        node: &'a str,
    ) -> BoxFuture<'a, PortResult<()>> {
        Box::pin(async move {
            sqlx::query(
                "INSERT INTO kafka_offsets (topic, partition, next_offset) \
                 SELECT $1, $2, $3 WHERE EXISTS (SELECT 1 FROM kafka_leases WHERE topic = $1 AND partition = $2 AND node = $4) \
                 ON CONFLICT (topic, partition) DO UPDATE SET next_offset = GREATEST(kafka_offsets.next_offset, excluded.next_offset)",
            )
            .bind(topic)
            .bind(partition)
            .bind(offset)
            .bind(node)
            .execute(&self.pool)
            .await?;
            Ok(())
        })
    }

    fn dead_letter<'a>(&'a self, message: &'a Message, reason: &'a str) -> BoxFuture<'a, PortResult<()>> {
        Box::pin(async move { insert_dead_letter(&self.pool, message, reason).await })
    }

    fn dead_letters<'a>(&'a self, app: &'a str) -> BoxFuture<'a, PortResult<Vec<DeadLetter>>> {
        Box::pin(list_dead_letters(&self.pool, app))
    }

    fn take_dead_letters<'a>(&'a self, app: &'a str) -> BoxFuture<'a, PortResult<Vec<(String, Value)>>> {
        Box::pin(async move {
            let rows = sqlx::query("DELETE FROM dead_letters WHERE app = $1 RETURNING queue, body")
                .bind(app)
                .fetch_all(&self.pool)
                .await?;
            Ok(rows
                .into_iter()
                .map(|row| Ok((row.try_get(0)?, row.try_get(1)?)))
                .collect::<Result<_, sqlx::Error>>()?)
        })
    }
}
