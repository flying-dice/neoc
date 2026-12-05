//! The coordination port: what a queue adapter that lives outside the platform store (Kafka) still needs the store
//! for. Nodes share partitions through leases, remember how far each partition was read, count the live nodes, and
//! keep dead letters where the console and the API read them whatever broker carries the messages.

use crate::{BoxFuture, DeadLetter, Message, PortResult};
use serde_json::Value;

pub trait Coordination: Send + Sync {
    /// Nodes whose heartbeat is recent.
    fn live_nodes(&self) -> BoxFuture<'_, PortResult<i64>>;
    /// Take or renew `node`'s lease on a partition for `ttl_secs`. A lease another node holds is taken over only
    /// when it has expired and `takeover` is set. Returns whether `node` now holds it.
    fn lease<'a>(
        &'a self,
        topic: &'a str,
        partition: i32,
        node: &'a str,
        ttl_secs: f64,
        takeover: bool,
    ) -> BoxFuture<'a, PortResult<bool>>;
    /// Let go of a lease `node` holds.
    fn release<'a>(&'a self, topic: &'a str, partition: i32, node: &'a str) -> BoxFuture<'a, PortResult<()>>;
    /// The committed offset of a partition, if one was ever committed.
    fn committed<'a>(&'a self, topic: &'a str, partition: i32) -> BoxFuture<'a, PortResult<Option<i64>>>;
    /// Overwrite a committed offset (the log it pointed into is gone).
    fn reset<'a>(&'a self, topic: &'a str, partition: i32, offset: i64) -> BoxFuture<'a, PortResult<()>>;
    /// Move a committed offset forward, only while `node` still holds the partition's lease.
    fn commit<'a>(
        &'a self,
        topic: &'a str,
        partition: i32,
        offset: i64,
        node: &'a str,
    ) -> BoxFuture<'a, PortResult<()>>;
    /// Keep a message that ran out of retries.
    fn dead_letter<'a>(&'a self, message: &'a Message, reason: &'a str) -> BoxFuture<'a, PortResult<()>>;
    fn dead_letters<'a>(&'a self, app: &'a str) -> BoxFuture<'a, PortResult<Vec<DeadLetter>>>;
    /// Remove an app's dead letters and return them (`queue`, `body`) to be sent again.
    fn take_dead_letters<'a>(&'a self, app: &'a str) -> BoxFuture<'a, PortResult<Vec<(String, Value)>>>;
}
