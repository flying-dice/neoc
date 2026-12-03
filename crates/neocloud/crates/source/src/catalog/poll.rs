//! What starts a sync without a person: the app's webhook, and every node's poll.

use super::{Catalog, CatalogError};
use neocloud_domain::token::token_eq;
use std::{sync::Arc, time::Duration};

/// How close together a webhook's fetches may run: a burst of deliveries (a release created, then published, then
/// its assets uploaded) makes one fetch now and one after the burst, not one each.
const HOOK_GAP_SECS: f64 = 5.0;
/// How often a node looks for apps that are due.
const POLL_TICK: Duration = Duration::from_secs(5);
/// The most apps one node claims per tick.
const POLL_CLAIM: i64 = 10;

impl Catalog {
    /// An app's webhook was called with `token`. It only starts a fetch: the delivery's body and headers are never
    /// read, so any host (or a CI job's `curl -X POST` after publishing) can call it, and nothing it says is
    /// trusted. The token keeps strangers from making the node fetch. Returns at once; the fetch runs in the
    /// background. An unknown app and a wrong token are the same [`CatalogError::NotFound`].
    pub async fn trigger(self: &Arc<Self>, app: &str, token: &str) -> Result<(), CatalogError> {
        let no_webhook = || CatalogError::NotFound("no such webhook".to_owned());
        let source = self.load(app).await?.ok_or_else(no_webhook)?;
        if !token_eq(token, &source.hook_token) {
            return Err(no_webhook());
        }
        let catalog = self.clone();
        tokio::spawn(async move { catalog.fetch_soon(&source.app).await });
        Ok(())
    }

    async fn fetch_soon(&self, app: &str) {
        for attempt in 0..2 {
            if attempt > 0 {
                tokio::time::sleep(Duration::from_secs_f64(HOOK_GAP_SECS)).await;
            }
            match self.runtime().store().claim_fetch(app, HOOK_GAP_SECS).await {
                Ok(true) => {
                    let _ = self.sync(app, true).await;
                    return;
                }
                Ok(false) => {} // a fetch just ran (or is running): try once more after the gap
                Err(e) => {
                    tracing::warn!(%app, error = %e, "could not start a fetch for a webhook");
                    return;
                }
            }
        }
    }
}

/// Every node runs this; each due app is synced by one node (`SKIP LOCKED`), at most once per interval.
pub async fn poll(catalog: Arc<Catalog>) {
    let Some(interval) = catalog.polling() else { return };
    let mut every = tokio::time::interval(POLL_TICK);
    loop {
        every.tick().await;
        match catalog.runtime().store().claim_due_sources(interval.as_secs_f64(), POLL_CLAIM).await {
            Ok(apps) => {
                for app in apps {
                    let _ = catalog.sync(&app, false).await;
                }
            }
            Err(e) => tracing::warn!(error = %e, "could not read the catalog"),
        }
    }
}
