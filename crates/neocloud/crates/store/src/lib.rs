//! The platform store and the Postgres adapters of `NeoCloud`'s ports. Postgres is the one required dependency of a
//! node: apps, revisions and the active pointer, secrets, cron claims and node heartbeats live in [`Store`]; kv,
//! queue, cache, sql and logs are the default adapters of their ports (`neocloud-ports`), made by the store
//! (`Store::kv`, `Store::queue`, ...). Nothing outside this crate sees a connection pool or writes SQL.

mod adapters;
mod artifacts;
mod bindings;
mod cache;
mod catalog;
mod coordination;
mod grants;
mod kv;
mod listen;
mod logs;
mod queue;
mod schema;
mod sql;
mod store;

pub use artifacts::{ArtifactDeployment, ArtifactTarget};
pub use bindings::{references_to, resolve as resolve_bindings};
pub use cache::PostgresCache;
pub use catalog::{
    BuildOutcome, ListedRelease, NewRelease, NewSource, NewestStable, ReleaseToBuild, SourceRecord,
    SourceStatus,
};
pub use grants::{GrantChange, GrantEvent};
pub use kv::PostgresKv;
pub use listen::Listener;
pub use logs::Line as LogLine;
pub use queue::PostgresQueue;
pub use sql::PostgresSql;
pub use store::{CHANNEL, NodeStatus, RevisionSummary, Store};
