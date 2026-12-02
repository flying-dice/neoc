//! The queue port's Kafka adapter (Apache Kafka, Redpanda and other Kafka-compatible brokers).
//!
//! `neocloud:queue` keeps its contract (at-least-once, `delay`, retries with backoff, `max_retries`, dead letters
//! with redrive). The mapping onto Kafka:
//!
//! - **topics:** messages go to `neocloud.messages`, keyed by app and queue. Delayed sends and retries go to a delay
//!   tier, `neocloud.delay.<seconds>` (the smallest tier at least as long as the delay), held until due. A tier
//!   only ever holds one delay, so its records are in due order and head-of-line waiting is exact.
//! - **consumption:** nodes lease partitions in the platform store (`kafka_leases`), balanced across live nodes. The
//!   committed offset of each partition is kept there too (`kafka_offsets`). A node that dies stops renewing; its
//!   partitions move to another node, which resumes from the committed offset. Nothing settled is lost, and anything
//!   unsettled is delivered again.
//! - **acknowledgement:** the committed offset advances past every settled record that has no unsettled record before
//!   it.
//! - **dead letters:** kept in the platform store's dead-letter list, as on Postgres, so the console and API are the
//!   same.
//!
//! Delays are "not before": a delay is rounded up to its tier.

use crate::ports::{BoxFuture, DeadLetter, Message, PortResult, PostgresQueue, QueuePort};
use parking_lot::Mutex;
use rskafka::{
    chrono::DateTime,
    client::{
        Client, ClientBuilder,
        partition::{Compression, OffsetAt, PartitionClient, UnknownTopicHandling},
    },
    record::Record,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{PgPool, Row};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    sync::{
        Arc,
        atomic::{AtomicI64, Ordering},
    },
    time::Duration,
};

const MESSAGES: &str = "neocloud.messages";
/// Delay tiers in seconds.
const TIERS: &[u64] = &[1, 5, 15, 60, 300, 900, 3600, 21_600, 86_400];
const LEASE_SECS: f64 = 10.0;

#[derive(Serialize, Deserialize)]
struct Envelope {
    app: String,
    queue: String,
    body: Value,
    /// Deliveries before this record.
    attempts: i32,
    /// Unix ms; delivered no earlier.
    not_before: i64,
}

struct InFlight {
    topic: String,
    partition: i32,
    offset: i64,
}

#[derive(Default)]
struct PartitionState {
    /// The next offset to fetch.
    next: i64,
    /// Fetched and not yet settled.
    unsettled: BTreeSet<i64>,
}

pub struct KafkaQueue {
    client: Client,
    pool: PgPool,
    node: String,
    partitions: i32,
    /// For dead letters, redrive and depth, which live in the platform store.
    store: PostgresQueue,
    clients: Mutex<HashMap<(String, i32), Arc<PartitionClient>>>,
    owned: Mutex<BTreeMap<(String, i32), PartitionState>>,
    inflight: Mutex<HashMap<i64, InFlight>>,
    next_id: AtomicI64,
    last_rebalance: Mutex<Option<std::time::Instant>>,
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

fn tier_for(delay_secs: f64) -> u64 {
    let wanted = delay_secs.ceil().max(1.0) as u64;
    TIERS.iter().copied().find(|tier| *tier >= wanted).unwrap_or(86_400)
}

fn delay_topic(tier: u64) -> String {
    format!("neocloud.delay.{tier}")
}

fn all_topics(partitions: i32) -> Vec<(String, i32)> {
    let mut topics = vec![(MESSAGES.to_owned(), partitions)];
    topics.extend(TIERS.iter().map(|tier| (delay_topic(*tier), 1)));
    topics
}

fn partition_of(key: &str, partitions: i32) -> i32 {
    // FNV-1a: stable across nodes and releases
    let mut hash: u32 = 0x811c_9dc5;
    for byte in key.bytes() {
        hash = (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193);
    }
    i32::try_from(hash % u32::try_from(partitions.max(1)).unwrap_or(1)).unwrap_or(0)
}

impl KafkaQueue {
    pub async fn connect(brokers: &[String], partitions: i32, node: &str, pool: PgPool) -> anyhow::Result<Self> {
        let mut attempt = 0;
        let client = loop {
            match ClientBuilder::new(brokers.to_vec()).client_id(format!("neocloud-{node}")).build().await {
                Ok(client) => break client,
                Err(error) if attempt < 60 => {
                    attempt += 1;
                    tracing::info!(%error, "waiting for Kafka");
                    tokio::time::sleep(Duration::from_secs(1)).await;
                }
                Err(error) => return Err(error.into()),
            }
        };
        let controller = client.controller_client()?;
        let existing: BTreeSet<String> = client.list_topics().await?.into_iter().map(|topic| topic.name).collect();
        for (topic, count) in all_topics(partitions) {
            if !existing.contains(&topic) {
                match controller.create_topic(topic.clone(), count, 1, 5_000).await {
                    Ok(()) => tracing::info!(%topic, count, "created Kafka topic"),
                    // another node created it first
                    Err(error) => tracing::debug!(%topic, %error, "topic creation skipped"),
                }
            }
        }
        let queue = Self {
            client,
            store: PostgresQueue(pool.clone()),
            pool,
            node: node.to_owned(),
            partitions,
            clients: Mutex::default(),
            owned: Mutex::default(),
            inflight: Mutex::default(),
            next_id: AtomicI64::new(1),
            last_rebalance: Mutex::new(None),
        };
        Ok(queue)
    }

    async fn partition(&self, topic: &str, partition: i32) -> PortResult<Arc<PartitionClient>> {
        if let Some(client) = self.clients.lock().get(&(topic.to_owned(), partition)).cloned() {
            return Ok(client);
        }
        let client = Arc::new(self.client.partition_client(topic.to_owned(), partition, UnknownTopicHandling::Retry).await?);
        self.clients.lock().insert((topic.to_owned(), partition), client.clone());
        Ok(client)
    }

    async fn produce(&self, topic: &str, partition: i32, envelope: &Envelope) -> PortResult<i64> {
        let record = Record {
            key: Some(format!("{}/{}", envelope.app, envelope.queue).into_bytes()),
            value: Some(serde_json::to_vec(envelope)?),
            headers: BTreeMap::new(),
            timestamp: DateTime::from_timestamp_millis(now_ms()).unwrap_or_default(),
        };
        let offsets = self.partition(topic, partition).await?.produce(vec![record], Compression::NoCompression).await?;
        Ok(offsets.first().copied().unwrap_or_default())
    }

    async fn publish(&self, app: &str, queue: &str, body: Value, attempts: i32, delay_secs: f64) -> PortResult<i64> {
        let envelope = Envelope {
            app: app.to_owned(),
            queue: queue.to_owned(),
            body,
            attempts,
            not_before: now_ms() + (delay_secs * 1000.0) as i64,
        };
        if delay_secs <= 0.0 {
            let partition = partition_of(&format!("{app}/{queue}"), self.partitions);
            self.produce(MESSAGES, partition, &envelope).await
        } else {
            self.produce(&delay_topic(tier_for(delay_secs)), 0, &envelope).await
        }
    }

    /// Take, renew and release partition leases so live nodes share them evenly. Called before each claim.
    async fn rebalance(&self) -> PortResult<()> {
        {
            let mut last = self.last_rebalance.lock();
            if last.is_some_and(|at| at.elapsed() < Duration::from_secs(3)) {
                return Ok(());
            }
            *last = Some(std::time::Instant::now());
        }
        let alive: i64 = sqlx::query("SELECT count(*) FROM nodes WHERE heartbeat_at > now() - interval '15 seconds'")
            .fetch_one(&self.pool)
            .await?
            .get(0);
        let topics = all_topics(self.partitions);
        let total: i64 = topics.iter().map(|(_, n)| i64::from(*n)).sum();
        let target = (total + alive.max(1) - 1) / alive.max(1);
        let mut mine: Vec<(String, i32)> = Vec::new();
        for (topic, count) in &topics {
            for partition in 0..*count {
                let held = mine.len() as i64 >= target;
                let row = sqlx::query(
                    "INSERT INTO kafka_leases (topic, partition, node, expires_at) \
                     VALUES ($1, $2, $3, now() + make_interval(secs => $4)) \
                     ON CONFLICT (topic, partition) DO UPDATE SET node = excluded.node, expires_at = excluded.expires_at \
                     WHERE kafka_leases.node = excluded.node OR (kafka_leases.expires_at < now() AND NOT $5) \
                     RETURNING node",
                )
                .bind(topic)
                .bind(partition)
                .bind(&self.node)
                .bind(LEASE_SECS)
                .bind(held)
                .fetch_optional(&self.pool)
                .await?;
                if row.is_some() {
                    if held {
                        // above our share: let it go so a node with fewer can take it
                        sqlx::query("DELETE FROM kafka_leases WHERE topic = $1 AND partition = $2 AND node = $3")
                            .bind(topic)
                            .bind(partition)
                            .bind(&self.node)
                            .execute(&self.pool)
                            .await?;
                    } else {
                        mine.push((topic.clone(), partition));
                    }
                }
            }
        }
        // forget partitions we no longer hold: their unsettled records will be redelivered by the new owner
        let mut owned = self.owned.lock();
        owned.retain(|key, _| mine.contains(key));
        for key in mine {
            owned.entry(key).or_insert_with(|| PartitionState { next: -1, unsettled: BTreeSet::new() });
        }
        Ok(())
    }

    /// Where to resume a partition: its committed offset, checked against the log the broker holds now. An offset
    /// outside the log means the log was reset (a new broker, a recreated topic) or trimmed by retention; either way
    /// the consumer starts again at the earliest record and the stored offset is overwritten, since commits only
    /// ever move it forward.
    async fn committed(&self, topic: &str, partition: i32) -> PortResult<i64> {
        let stored: Option<i64> = sqlx::query("SELECT next_offset FROM kafka_offsets WHERE topic = $1 AND partition = $2")
            .bind(topic)
            .bind(partition)
            .fetch_optional(&self.pool)
            .await?
            .map(|row| row.get(0));
        let client = self.partition(topic, partition).await?;
        let earliest = client.get_offset(OffsetAt::Earliest).await?;
        let latest = client.get_offset(OffsetAt::Latest).await?;
        match stored {
            Some(offset) if (earliest..=latest).contains(&offset) => Ok(offset),
            Some(offset) => {
                tracing::warn!(topic, partition, offset, earliest, latest, "committed offset is outside the log: resuming at its start");
                sqlx::query("UPDATE kafka_offsets SET next_offset = $3 WHERE topic = $1 AND partition = $2")
                    .bind(topic)
                    .bind(partition)
                    .bind(earliest)
                    .execute(&self.pool)
                    .await?;
                Ok(earliest)
            }
            None => Ok(earliest),
        }
    }

    /// Advance the partition's committed offset past settled records, if we still hold its lease.
    async fn commit(&self, topic: &str, partition: i32) -> PortResult<()> {
        let next = {
            let owned = self.owned.lock();
            let Some(state) = owned.get(&(topic.to_owned(), partition)) else { return Ok(()) };
            state.unsettled.first().copied().unwrap_or(state.next)
        };
        if next < 0 {
            return Ok(());
        }
        sqlx::query(
            "INSERT INTO kafka_offsets (topic, partition, next_offset) \
             SELECT $1, $2, $3 WHERE EXISTS (SELECT 1 FROM kafka_leases WHERE topic = $1 AND partition = $2 AND node = $4) \
             ON CONFLICT (topic, partition) DO UPDATE SET next_offset = GREATEST(kafka_offsets.next_offset, excluded.next_offset)",
        )
        .bind(topic)
        .bind(partition)
        .bind(next)
        .bind(&self.node)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn settle(&self, id: i64) -> PortResult<()> {
        let Some(flight) = self.inflight.lock().remove(&id) else { return Ok(()) };
        {
            let mut owned = self.owned.lock();
            if let Some(state) = owned.get_mut(&(flight.topic.clone(), flight.partition)) {
                state.unsettled.remove(&flight.offset);
            }
        }
        self.commit(&flight.topic, flight.partition).await
    }
}

impl QueuePort for KafkaQueue {
    fn name(&self) -> &'static str {
        "kafka"
    }

    fn send<'a>(&'a self, app: &'a str, queue: &'a str, body: Value, delay_secs: f64) -> BoxFuture<'a, PortResult<i64>> {
        Box::pin(async move { self.publish(app, queue, body, 0, delay_secs).await })
    }

    fn claim(&self, limit: i64, _visibility_secs: f64) -> BoxFuture<'_, PortResult<Vec<Message>>> {
        Box::pin(async move {
            self.rebalance().await?;
            let partitions: Vec<(String, i32)> = self.owned.lock().keys().cloned().collect();
            let mut out = Vec::new();
            for (topic, partition) in partitions {
                if out.len() as i64 >= limit {
                    break;
                }
                let start = {
                    let owned = self.owned.lock();
                    owned.get(&(topic.clone(), partition)).map_or(-1, |s| s.next)
                };
                let start = if start < 0 { self.committed(&topic, partition).await? } else { start };
                let client = self.partition(&topic, partition).await?;
                let (records, _high) = client.fetch_records(start, 1..1_000_000, 50).await?;
                let mut next = start;
                for record in records {
                    if out.len() as i64 >= limit {
                        break;
                    }
                    let Some(value) = record.record.value.as_deref() else {
                        next = record.offset + 1;
                        continue;
                    };
                    let Ok(envelope) = serde_json::from_slice::<Envelope>(value) else {
                        next = record.offset + 1;
                        continue;
                    };
                    // a delay tier is in due order: stop at the first record that is not due yet
                    if envelope.not_before > now_ms() {
                        break;
                    }
                    let id = self.next_id.fetch_add(1, Ordering::Relaxed);
                    self.inflight.lock().insert(id, InFlight { topic: topic.clone(), partition, offset: record.offset });
                    if let Some(state) = self.owned.lock().get_mut(&(topic.clone(), partition)) {
                        state.unsettled.insert(record.offset);
                    }
                    out.push(Message { id, app: envelope.app, queue: envelope.queue, body: envelope.body, attempts: envelope.attempts + 1 });
                    next = record.offset + 1;
                }
                if let Some(state) = self.owned.lock().get_mut(&(topic.clone(), partition)) {
                    state.next = next;
                }
            }
            Ok(out)
        })
    }

    fn ack(&self, id: i64) -> BoxFuture<'_, PortResult<()>> {
        Box::pin(async move { self.settle(id).await })
    }

    fn retry(&self, id: i64, delay_secs: f64) -> BoxFuture<'_, PortResult<()>> {
        Box::pin(async move {
            // the redelivery is a new record in a delay tier; the original is settled once it's written
            let flight = self.inflight.lock().get(&id).map(|f| (f.topic.clone(), f.partition, f.offset));
            let Some((topic, partition, offset)) = flight else { return Ok(()) };
            let client = self.partition(&topic, partition).await?;
            let (records, _) = client.fetch_records(offset, 1..1_000_000, 50).await?;
            if let Some(record) = records.into_iter().find(|r| r.offset == offset)
                && let Some(value) = record.record.value.as_deref()
                && let Ok(envelope) = serde_json::from_slice::<Envelope>(value)
            {
                self.publish(&envelope.app, &envelope.queue, envelope.body, envelope.attempts + 1, delay_secs.max(1.0)).await?;
            }
            self.settle(id).await
        })
    }

    fn dead_letter<'a>(&'a self, message: &'a Message, reason: &'a str) -> BoxFuture<'a, PortResult<()>> {
        Box::pin(async move {
            sqlx::query("INSERT INTO dead_letters (app, queue, body, attempts, reason) VALUES ($1, $2, $3, $4, $5)")
                .bind(&message.app)
                .bind(&message.queue)
                .bind(&message.body)
                .bind(message.attempts)
                .bind(reason)
                .execute(&self.pool)
                .await?;
            self.settle(message.id).await
        })
    }

    fn dead_letters<'a>(&'a self, app: &'a str) -> BoxFuture<'a, PortResult<Vec<DeadLetter>>> {
        self.store.dead_letters(app)
    }

    fn redrive<'a>(&'a self, app: &'a str) -> BoxFuture<'a, PortResult<u64>> {
        Box::pin(async move {
            let rows = sqlx::query("DELETE FROM dead_letters WHERE app = $1 RETURNING queue, body").bind(app).fetch_all(&self.pool).await?;
            let mut moved = 0;
            for row in rows {
                let (queue, body): (String, Value) = (row.get(0), row.get(1));
                self.publish(app, &queue, body, 0, 0.0).await?;
                moved += 1;
            }
            Ok(moved)
        })
    }

    fn depth<'a>(&'a self, _app: &'a str) -> BoxFuture<'a, PortResult<Vec<(String, i64)>>> {
        // messages of every app share the topic: per-app depth isn't known without reading it
        Box::pin(async { Ok(Vec::new()) })
    }
}
