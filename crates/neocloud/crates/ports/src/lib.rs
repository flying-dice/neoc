//! Ports: the interfaces between `NeoCloud`'s services and whatever backs them. The VM's `neocloud:*` modules and the
//! services call these traits, never Postgres, Valkey or Kafka directly, so a deployment can swap an adapter
//! (Valkey for `cache`, Kafka for `queue`, a release host for `source`) without touching app code or the services.
//! Every call is already scoped to one app by the host: an adapter never sees another app's data.
//!
//! This crate depends on nothing of `NeoCloud`'s but the types it carries; adapters live in their own crates.

mod adapters;
mod clock;
mod coordination;
mod logs;
mod source;
mod startup;

pub use adapters::{AdapterInfo, AdapterRegistry, AdapterScript, AdapterValidator, Changes, NewAdapter};
pub use clock::{now_ms, now_secs_f64};
pub use coordination::Coordination;
pub use logs::{Logs, Record};
pub use source::{Account, Asset, Listing, Release, SourcePort};
pub use startup::retry_startup;

use serde::Serialize;
use serde_json::Value;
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

// ---- cache -------------------------------------------------------------------------------------------------------

/// The cache port: a Valkey-shaped command subset (`neocloud:cache`). A command is in the subset only when every
/// adapter gives it the same semantics (`spec/neocloud/fixtures/conformance` checks that). A cache may lose data.
/// Expiry (`ex`, `px`, `expire`, `ttl`) applies to string keys in this version.
#[derive(Clone, Debug)]
pub enum Command {
    Get(String),
    Set {
        key: String,
        value: String,
        px: Option<i64>,
        nx: bool,
        xx: bool,
        get: bool,
    },
    Del(Vec<String>),
    Exists(Vec<String>),
    IncrBy(String, i64),
    PExpire(String, i64),
    PTtl(String),
    HSet(String, Vec<(String, String)>),
    HGet(String, String),
    HDel(String, Vec<String>),
    HGetAll(String),
    HIncrBy(String, String, i64),
    ZAdd(String, Vec<(f64, String)>),
    ZScore(String, String),
    ZRem(String, Vec<String>),
    ZCard(String),
    /// By rank, inclusive, negative counts from the end; `rev` for descending.
    ZRange {
        key: String,
        start: i64,
        stop: i64,
        rev: bool,
        with_scores: bool,
    },
    ZRangeByScore {
        key: String,
        min: f64,
        max: f64,
        limit: Option<i64>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Reply {
    Nil,
    Int(i64),
    Float(f64),
    Str(String),
    Array(Vec<Reply>),
    Map(Vec<(String, String)>),
}

pub trait CachePort: Send + Sync {
    fn name(&self) -> &'static str;
    fn exec<'a>(&'a self, app: &'a str, command: Command) -> BoxFuture<'a, PortResult<Reply>>;
    fn sweep(&self) -> BoxFuture<'_, PortResult<u64>> {
        Box::pin(async { Ok(0) })
    }
    /// Drop everything the app (and its named namespaces) holds: the app was deleted.
    fn purge<'a>(&'a self, _app: &'a str) -> BoxFuture<'a, PortResult<()>> {
        Box::pin(async { Ok(()) })
    }
}

// ---- sql ---------------------------------------------------------------------------------------------------------

pub trait SqlPort: Send + Sync {
    /// Let go of the connections held for the app's databases (the app was deleted, here or on another node).
    fn forget(&self, _app: &str) {}
    /// Rows as JSON objects: a `SELECT`, or a statement with `RETURNING`.
    fn query<'a>(
        &'a self,
        app: &'a str,
        sql: &'a str,
        params: Vec<Value>,
    ) -> BoxFuture<'a, PortResult<Value>>;
    /// A query in a read-only transaction: a binding the owner shared with `"access": "read"`. A write fails.
    fn query_read_only<'a>(
        &'a self,
        app: &'a str,
        sql: &'a str,
        params: Vec<Value>,
    ) -> BoxFuture<'a, PortResult<Value>>;
    /// Any statement; returns `{ rows_affected }`.
    fn exec<'a>(&'a self, app: &'a str, sql: &'a str, params: Vec<Value>)
    -> BoxFuture<'a, PortResult<Value>>;
    /// Statements in one transaction: all apply or none do. Each result is `{ rows }` or `{ rows_affected }`.
    fn batch<'a>(
        &'a self,
        app: &'a str,
        statements: Vec<(String, Vec<Value>, bool)>,
    ) -> BoxFuture<'a, PortResult<Value>>;
}
