//! Uploaded Luau adapters (scripts the telemetry fan-out runs; not the crates that implement ports): what the control API installs, the telemetry sinks run, and the store keeps.

use crate::{BoxFuture, PortResult};
use serde::Serialize;
use serde_json::Value;

/// Checks an uploaded Luau adapter loads before it is installed, so the control API need not know which runtime
/// runs adapters.
pub trait AdapterValidator: Send + Sync {
    fn validate<'a>(
        &'a self,
        name: &'a str,
        source: &'a str,
        config: Value,
        grants: Vec<String>,
    ) -> BoxFuture<'a, Result<(), String>>;
}

// TODO: clean-code - 0.7 - NAMING: "adapter" names both the crates that implement ports and these uploaded Luau scripts (`/api/adapters`, the console, `Platform.adapters`); left as it is on purpose: renaming to sink scripts changes the public API (`/api/adapters`) and the console, so it is its own change
/// An adapter to install (or replace, by name).
pub struct NewAdapter {
    pub name: String,
    pub port: String,
    /// The Luau source.
    pub source: String,
    pub config: Value,
    /// Hosts (`name` or `name:port`) the adapter may reach.
    pub grants: Vec<String>,
    pub active: bool,
}

/// An installed adapter as the console and the API list it (without its source).
#[derive(Serialize)]
pub struct AdapterInfo {
    pub name: String,
    pub port: String,
    pub sha256: String,
    pub config: Value,
    pub grants: Vec<String>,
    pub active: bool,
    pub installed_at: f64,
    /// The source's size.
    pub bytes: i64,
}

/// An active adapter, with the source a node runs.
pub struct AdapterScript {
    pub name: String,
    pub source: String,
    pub config: Value,
    pub grants: Vec<String>,
}

/// Changes announced by the registry (the adapter's name), as an endless stream.
pub trait Changes: Send {
    /// The next announcement; `None` when the stream has ended.
    fn next(&mut self) -> BoxFuture<'_, Option<String>>;
}

/// Where uploaded adapters are kept. Every change is announced to every node's [`Changes`].
pub trait AdapterRegistry: Send + Sync {
    fn install(&self, adapter: NewAdapter) -> BoxFuture<'_, PortResult<AdapterInfo>>;
    fn list(&self) -> BoxFuture<'_, PortResult<Vec<AdapterInfo>>>;
    /// Whether the adapter exists.
    fn set_active<'a>(&'a self, name: &'a str, active: bool) -> BoxFuture<'a, PortResult<bool>>;
    /// Whether the adapter existed.
    fn remove<'a>(&'a self, name: &'a str) -> BoxFuture<'a, PortResult<bool>>;
    /// The active adapters of a port, by name.
    fn active<'a>(&'a self, port: &'a str) -> BoxFuture<'a, PortResult<Vec<AdapterScript>>>;
    fn changes(&self) -> BoxFuture<'_, PortResult<Box<dyn Changes>>>;
    /// What a node runs for each port (`{ "telemetry": [..] }`), shown by the platform view.
    fn publish<'a>(&'a self, node: &'a str, running: Value) -> BoxFuture<'a, PortResult<()>>;
    fn running<'a>(&'a self, node: &'a str) -> BoxFuture<'a, PortResult<Option<Value>>>;
}
