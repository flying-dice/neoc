//! `NeoCloud`'s control API. One listener per node, serving:
//! - the control API, everything under `/api`: the management endpoints behind the API token; `/api/healthz` and the
//!   catalog's webhooks (`/api/webhooks/<app>/<token>`) outside it;
//! - MCP (`/mcp`), the same management API as agent tools, behind the same token;
//! - the console (`/console`);
//! - the apps (`/apps/<app>/…`, `<app>.<domain>`, and previews at `/apps/<app>@<revision>/…` or
//!   `<revision>.<app>.<domain>`).
//!
//! A node may also serve a namespace's apps on a listener of their own ([`namespace_router`]): only those apps, by their
//! bare names. Every node serves all of it, so the load balancer needs no affinity. It is a service on top of the runtime and the
//! source catalog; the files the binary embeds (the console, the app templates) come in as [`Assets`].
//!
//! Layout: [`ops`] holds each operation once; `apps`, `data`, `grants`, `catalog`, `adapters` and `cluster` are the REST
//! handlers over it, `mcp` the agent tools over it; `serve` and `console` answer requests that aren't API calls;
//! `auth` guards the API; `errors` maps every failure to a status in one place; `router` wires it together.

mod adapters;
mod apps;
mod auth;
mod catalog;
mod cluster;
mod console;
mod data;
mod errors;
mod grants;
mod mcp;
mod ops;
mod router;
mod serve;

pub use router::{namespace_router, router};

use axum::extract::{FromRef, State};
use neocloud_runtime::Runtime;
use neocloud_source::Catalog;
use serde_json::Value;
use std::path::PathBuf;
use std::sync::Arc;

/// What the files the binary carries (and so the API can't know about) offer: the console and the app templates.
pub trait Assets: Send + Sync + 'static {
    /// A file of the embedded console build, by path relative to its root.
    fn console_file(&self, path: &str) -> Option<Vec<u8>>;
    /// The template names `neocloud init --template` accepts.
    fn template_names(&self) -> Vec<String>;
    /// A template as a deployment body's settings (`AppFiles::body`, read as any deploy is); `None` for an unknown
    /// template, an error for one that isn't a valid app.
    fn template_bundle(&self, name: &str) -> Option<Result<serde_json::Map<String, Value>, String>>;
}

/// What the API itself is configured with (the runtime knows none of it).
#[derive(Clone, Debug)]
pub struct ApiSettings {
    /// When set, the control API and MCP require it as a bearer token.
    pub token: Option<String>,
    /// Serve the console from this directory instead of the embedded build.
    pub console_dir: Option<PathBuf>,
    /// Secrets are encrypted at rest (a cluster key is set); shown in `/api/platform`.
    pub secrets_encrypted: bool,
}

/// The router's state: each handler extracts the part it needs.
#[derive(Clone)]
struct AppState {
    settings: Arc<ApiSettings>,
    runtime: Arc<Runtime>,
    catalog: Arc<Catalog>,
    assets: Arc<dyn Assets>,
}

/// The runtime, as a handler extracts it.
type RuntimeState = State<Arc<Runtime>>;

impl FromRef<AppState> for Arc<ApiSettings> {
    fn from_ref(state: &AppState) -> Self {
        state.settings.clone()
    }
}

impl FromRef<AppState> for Arc<Runtime> {
    fn from_ref(state: &AppState) -> Self {
        state.runtime.clone()
    }
}

impl FromRef<AppState> for Arc<Catalog> {
    fn from_ref(state: &AppState) -> Self {
        state.catalog.clone()
    }
}

impl FromRef<AppState> for Arc<dyn Assets> {
    fn from_ref(state: &AppState) -> Self {
        state.assets.clone()
    }
}
