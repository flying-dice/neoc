//! Per-app logs in Postgres: records are written in batches (never on a request's path), kept for a retention
//! window, queryable per app across nodes. Every batch also goes to the telemetry sinks (see
//! `neocloud-adapter-telemetry`).

use neocloud_ports::{Logs, Record};
use serde::Serialize;
use sqlx::{PgPool, Row};
use std::time::Duration;
use tokio::sync::mpsc;

#[derive(Serialize)]
pub struct Line {
    pub id: i64,
    pub revision: String,
    pub node: String,
    pub level: String,
    pub message: String,
    pub at: f64,
}

/// Start the writer and return the handle apps' records are queued on. `fanout` receives every batch too (the
/// telemetry sinks).
pub fn start(pool: PgPool, fanout: mpsc::Sender<Vec<Record>>) -> Logs {
    let (tx, mut rx) = mpsc::channel::<Record>(10_000);
    tokio::spawn(async move {
        let mut batch = Vec::new();
        loop {
            let first = rx.recv().await;
            let Some(first) = first else { break };
            batch.push(first);
            // gather what arrives in the next 250 ms, up to 500 records
            let deadline = tokio::time::sleep(Duration::from_millis(250));
            tokio::pin!(deadline);
            while batch.len() < 500 {
                tokio::select! {
                    () = &mut deadline => break,
                    next = rx.recv() => match next { Some(record) => batch.push(record), None => break },
                }
            }
            let records = std::mem::take(&mut batch);
            if let Err(error) = insert(&pool, &records).await {
                eprintln!("neocloud: could not write {} log records: {error}", records.len());
            }
            let _ = fanout.try_send(records);
        }
    });
    Logs::new(tx)
}

/// Lines of an app's log, oldest first, newest `limit` after `after`.
pub async fn query(
    pool: &PgPool,
    app: &str,
    after: i64,
    level: Option<&str>,
    limit: i64,
) -> anyhow::Result<Vec<Line>> {
    let rows = sqlx::query(
        "SELECT id, revision, node, level, message, extract(epoch from at)::float8 FROM logs \
         WHERE app = $1 AND id > $2 AND ($3::text IS NULL OR level = $3) ORDER BY id DESC LIMIT $4",
    )
    .bind(app)
    .bind(after)
    .bind(level)
    .bind(limit)
    .fetch_all(pool)
    .await?;
    let mut lines: Vec<Line> = rows
        .into_iter()
        .map(|row| {
            Ok(Line {
                id: row.try_get(0)?,
                revision: row.try_get(1)?,
                node: row.try_get(2)?,
                level: row.try_get(3)?,
                message: row.try_get(4)?,
                at: row.try_get(5)?,
            })
        })
        .collect::<Result<_, sqlx::Error>>()?;
    lines.reverse();
    Ok(lines)
}

/// Drop records older than the retention window (any node may run it).
pub async fn sweep(pool: &PgPool, retention_days: i32) -> anyhow::Result<u64> {
    Ok(sqlx::query(
        "DELETE FROM logs WHERE ctid IN (SELECT ctid FROM logs WHERE at < now() - make_interval(days => $1) LIMIT 5000 FOR UPDATE SKIP LOCKED)",
    )
    .bind(retention_days)
    .execute(pool)
    .await?
    .rows_affected())
}

async fn insert(pool: &PgPool, records: &[Record]) -> anyhow::Result<()> {
    let mut builder = sqlx::QueryBuilder::new("INSERT INTO logs (app, revision, node, level, message, at) ");
    builder.push_values(records, |mut row, record| {
        row.push_bind(&record.app)
            .push_bind(&record.revision)
            .push_bind(&record.node)
            .push_bind(&record.level)
            .push_bind(&record.message)
            .push("to_timestamp(")
            .push_bind_unseparated(record.at)
            .push_unseparated(")");
    });
    builder.build().execute(pool).await?;
    Ok(())
}
