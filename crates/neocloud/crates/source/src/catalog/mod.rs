//! Catalog apps: apps installed from release archives, each with its own source: the host's kind and API, the
//! location, a token, and the asset pattern. The source belongs to the app (a project), not to the platform, so
//! nothing is configured on the node beforehand and one app's token never serves another. Nothing here names a
//! host: the kind is looked up in `Providers` and reached only through `SourcePort`. Nothing here speaks HTTP
//! either: callers get values and [`CatalogError`]s, and map them to their own transport.
//!
//! - [`add`]: checks the token and the location with the host, puts the app in the catalog (a draft until a release
//!   is live) and syncs. Changing it the same way keeps the stored token unless a new one is given.
//! - [`sync`]: reads the newest releases into the store, each with the asset the app's pattern picks. With
//!   auto-deploy on, the newest stable release goes live when it has never been built, and newer prereleases become
//!   previews. With it off, nothing goes live by itself. Triggers: the app's webhook, every node's poll, and "sync
//!   now".
//! - [`build`]: downloads a release's archive, unpacks the app's directory and deploys it (or stores a preview).
//! - [`view`]: the app as the dashboard shows it.
//! - [`poll`]: the webhook's trigger and every node's poll loop.

mod add;
mod build;
mod poll;
mod sync;
mod view;

pub use add::AddBody;
pub use poll::poll;

use crate::{Account, Providers, SourcePort};
use anyhow::anyhow;
use neocloud_runtime::Runtime;
use neocloud_store::SourceRecord;
use std::{fmt, sync::Arc};

/// The catalog service: the runtime it deploys through, and the release hosts (adapters) apps are installed from. The
/// binary builds it, choosing the providers.
pub struct Catalog {
    runtime: Arc<Runtime>,
    providers: Providers,
    poll: Option<std::time::Duration>,
}

impl Catalog {
    /// `poll`: how often each catalog app's releases are re-read (`None`: only on a webhook or "sync now").
    pub fn new(runtime: Arc<Runtime>, providers: Providers, poll: Option<std::time::Duration>) -> Self {
        Self { runtime, providers, poll }
    }

    pub fn runtime(&self) -> &Runtime {
        &self.runtime
    }

    pub fn providers(&self) -> &Providers {
        &self.providers
    }

    /// How often catalog apps are polled (`None`: they aren't).
    pub fn polling(&self) -> Option<std::time::Duration> {
        self.poll
    }

    /// An app in the catalog, its token opened; `None` when it isn't one.
    pub(crate) async fn load(&self, app: &str) -> anyhow::Result<Option<Source>> {
        self.runtime.store().source(app).await
    }

    /// An app in the catalog, or [`CatalogError::NotFound`].
    pub(crate) async fn require(&self, app: &str) -> Result<Source, CatalogError> {
        self.load(app).await?.ok_or_else(|| CatalogError::NotFound(format!("{app} isn't in the catalog")))
    }

    /// The adapter for a source's host kind.
    pub(crate) fn port(&self, source: &Source) -> anyhow::Result<&Arc<dyn SourcePort>> {
        self.providers.get(&source.kind).ok_or_else(|| anyhow!("this node has no {} source", source.kind))
    }

    /// Stop following the releases. The app, its revisions and its data stay; its token is deleted.
    pub async fn remove(&self, app: &str) -> anyhow::Result<bool> {
        self.runtime.store().remove_source(app).await
    }
}

/// Why a catalog operation didn't happen.
#[derive(Debug)]
pub enum CatalogError {
    /// The app (or webhook) isn't in the catalog.
    NotFound(String),
    /// What was asked can't be done as given (a bad value, a host that said no, a release that wouldn't build).
    Invalid(String),
    /// The platform failed; nothing the caller sent was at fault.
    Failed(anyhow::Error),
}

impl CatalogError {
    pub(crate) fn invalid(message: impl Into<String>) -> Self {
        Self::Invalid(message.into())
    }
}

impl From<anyhow::Error> for CatalogError {
    fn from(error: anyhow::Error) -> Self {
        Self::Failed(error)
    }
}

impl fmt::Display for CatalogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound(message) | Self::Invalid(message) => f.write_str(message),
            Self::Failed(error) => write!(f, "{error:#}"),
        }
    }
}

/// An app in the catalog, its token and webhook token opened.
pub type Source = SourceRecord;

fn account(source: &Source) -> Account<'_> {
    Account { api: &source.api, token: source.token.as_deref() }
}
