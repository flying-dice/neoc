//! The queue port's Kafka adapter (Apache Kafka, Redpanda and other Kafka-compatible brokers).
//!
//! `neocloud:queue` keeps its contract (at-least-once, `delay`, retries with backoff, `max_retries`, dead letters
//! with redrive). The mapping onto Kafka:
//!
//! - **topics:** messages go to `neocloud.messages`, keyed by app and queue. Delayed sends and retries go to a delay
//!   tier, `neocloud.delay.<seconds>` (the smallest tier at least as long as the delay), held until due. A tier
//!   only ever holds one delay, so its records are in due order and head-of-line waiting is exact.
//! - **consumption:** nodes lease partitions through the coordination port (the platform store), balanced across live
//!   nodes. The committed offset of each partition is kept there too. A node that dies stops renewing; its
//!   partitions move to another node, which resumes from the committed offset. Nothing settled is lost, and anything
//!   unsettled is delivered again.
//! - **acknowledgement:** the committed offset advances past every settled record that has no unsettled record before
//!   it.
//! - **dead letters:** kept through the coordination port, as on Postgres, so the console and API are the same.
//!
//! Delays are "not before": a delay is rounded up to its tier.

use neocloud_ports::{BoxFuture, Coordination, DeadLetter, Message, PortResult, QueuePort, now_ms};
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
    node: String,
    partitions: i32,
    /// Leases, committed offsets, live nodes and dead letters, which live in the platform store.
    coordination: Arc<dyn Coordination>,
    clients: Mutex<HashMap<(String, i32), Arc<PartitionClient>>>,
    owned: Mutex<BTreeMap<(String, i32), PartitionState>>,
    inflight: Mutex<HashMap<i64, InFlight>>,
    next_id: AtomicI64,
    last_rebalance: Mutex<Option<std::time::Instant>>,
}

/// A delay in milliseconds; none for one that is negative or not a number.
fn delay_ms(delay_secs: f64) -> i64 {
    Duration::try_from_secs_f64(delay_secs).map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

/// Whether a claim of `limit` messages already holds `len`.
fn full(len: usize, limit: i64) -> bool {
    usize::try_from(limit).map_or(true, |limit| len >= limit)
}

fn tier_for(delay_secs: f64) -> u64 {
    // the tiers top out at a day, so a longer delay (or one that is not a number) takes the last
    TIERS
        .iter()
        .copied()
        .find(|tier| f64::from(u32::try_from(*tier).unwrap_or(u32::MAX)) >= delay_secs)
        .unwrap_or(86_400)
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
    /// `coordination` keeps the partition leases and committed offsets, and the dead letters.
    pub async fn connect(
        brokers: &[String],
        partitions: i32,
        node: &str,
        coordination: Arc<dyn Coordination>,
    ) -> anyhow::Result<Self> {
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
        let existing: BTreeSet<String> =
            client.list_topics().await?.into_iter().map(|topic| topic.name).collect();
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
            coordination,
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
        let client = Arc::new(
            self.client.partition_client(topic.to_owned(), partition, UnknownTopicHandling::Retry).await?,
        );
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
        let offsets =
            self.partition(topic, partition).await?.produce(vec![record], Compression::NoCompression).await?;
        Ok(offsets.first().copied().unwrap_or_default())
    }

    async fn publish(
        &self,
        app: &str,
        queue: &str,
        body: Value,
        attempts: i32,
        delay_secs: f64,
    ) -> PortResult<i64> {
        let envelope = Envelope {
            app: app.to_owned(),
            queue: queue.to_owned(),
            body,
            attempts,
            not_before: now_ms().saturating_add(delay_ms(delay_secs)),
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
        let alive = self.coordination.live_nodes().await?.max(1);
        let topics = all_topics(self.partitions);
        let total: i64 = topics.iter().map(|(_, n)| i64::from(*n)).sum();
        let target = usize::try_from((total + alive - 1) / alive).unwrap_or(usize::MAX);
        let mut mine: Vec<(String, i32)> = Vec::new();
        for (topic, count) in &topics {
            for partition in 0..*count {
                let over_share = mine.len() >= target;
                // above our share an expired lease is not taken, and one we hold is let go so a node with fewer can take it
                if !self.coordination.lease(topic, partition, &self.node, LEASE_SECS, !over_share).await? {
                    continue;
                }
                if over_share {
                    self.coordination.release(topic, partition, &self.node).await?;
                } else {
                    mine.push((topic.clone(), partition));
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
        let stored = self.coordination.committed(topic, partition).await?;
        let client = self.partition(topic, partition).await?;
        let earliest = client.get_offset(OffsetAt::Earliest).await?;
        let latest = client.get_offset(OffsetAt::Latest).await?;
        match stored {
            Some(offset) if (earliest..=latest).contains(&offset) => Ok(offset),
            Some(offset) => {
                tracing::warn!(
                    topic,
                    partition,
                    offset,
                    earliest,
                    latest,
                    "committed offset is outside the log: resuming at its start"
                );
                self.coordination.reset(topic, partition, earliest).await?;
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
        self.coordination.commit(topic, partition, next, &self.node).await?;
        Ok(())
    }

    /// Fetch from one owned partition and move its due records into `out` (up to `limit` in all), marking each in
    /// flight; the partition's read cursor advances past everything looked at.
    async fn poll_partition(
        &self,
        topic: &str,
        partition: i32,
        limit: i64,
        out: &mut Vec<Message>,
    ) -> PortResult<()> {
        let key = (topic.to_owned(), partition);
        let cursor = self.owned.lock().get(&key).map_or(-1, |state| state.next);
        let start = if cursor < 0 { self.committed(topic, partition).await? } else { cursor };
        let client = self.partition(topic, partition).await?;
        let (records, _high) = client.fetch_records(start, 1..1_000_000, 50).await?;
        let mut next = start;
        for record in records {
            if full(out.len(), limit) {
                break;
            }
            // a record that is not an envelope is skipped
            let Some(envelope) = record
                .record
                .value
                .as_deref()
                .and_then(|value| serde_json::from_slice::<Envelope>(value).ok())
            else {
                next = record.offset + 1;
                continue;
            };
            // a delay tier is in due order: stop at the first record that is not due yet
            if envelope.not_before > now_ms() {
                break;
            }
            let id = self.next_id.fetch_add(1, Ordering::Relaxed);
            self.inflight
                .lock()
                .insert(id, InFlight { topic: topic.to_owned(), partition, offset: record.offset });
            if let Some(state) = self.owned.lock().get_mut(&key) {
                state.unsettled.insert(record.offset);
            }
            out.push(Message {
                id,
                app: envelope.app,
                queue: envelope.queue,
                body: envelope.body,
                attempts: envelope.attempts + 1,
            });
            next = record.offset + 1;
        }
        if let Some(state) = self.owned.lock().get_mut(&key) {
            state.next = next;
        }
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

    fn send<'a>(
        &'a self,
        app: &'a str,
        queue: &'a str,
        body: Value,
        delay_secs: f64,
    ) -> BoxFuture<'a, PortResult<i64>> {
        Box::pin(async move { self.publish(app, queue, body, 0, delay_secs).await })
    }

    fn claim(&self, limit: i64, _visibility_secs: f64) -> BoxFuture<'_, PortResult<Vec<Message>>> {
        Box::pin(async move {
            self.rebalance().await?;
            let partitions: Vec<(String, i32)> = self.owned.lock().keys().cloned().collect();
            let mut out = Vec::new();
            for (topic, partition) in partitions {
                if full(out.len(), limit) {
                    break;
                }
                self.poll_partition(&topic, partition, limit, &mut out).await?;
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
                self.publish(
                    &envelope.app,
                    &envelope.queue,
                    envelope.body,
                    envelope.attempts + 1,
                    delay_secs.max(1.0),
                )
                .await?;
            }
            self.settle(id).await
        })
    }

    fn dead_letter<'a>(&'a self, message: &'a Message, reason: &'a str) -> BoxFuture<'a, PortResult<()>> {
        Box::pin(async move {
            self.coordination.dead_letter(message, reason).await?;
            self.settle(message.id).await
        })
    }

    fn dead_letters<'a>(&'a self, app: &'a str) -> BoxFuture<'a, PortResult<Vec<DeadLetter>>> {
        self.coordination.dead_letters(app)
    }

    fn redrive<'a>(&'a self, app: &'a str) -> BoxFuture<'a, PortResult<u64>> {
        Box::pin(async move {
            let mut moved = 0;
            for (queue, body) in self.coordination.take_dead_letters(app).await? {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_delay_takes_the_smallest_tier_that_holds_it() {
        assert_eq!(tier_for(0.2), 1);
        assert_eq!(tier_for(5.0), 5);
        assert_eq!(tier_for(5.1), 15);
        assert_eq!(tier_for(1e9), 86_400);
    }

    #[test]
    fn a_bad_delay_is_no_delay() {
        assert_eq!(delay_ms(f64::NAN), 0);
        assert_eq!(delay_ms(-3.0), 0);
        assert_eq!(delay_ms(1.5), 1500);
    }
}
