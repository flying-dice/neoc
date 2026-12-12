//! Reading an app's releases from its host into the store, and deploying what auto-deploy calls for.

use super::{Catalog, CatalogError, Source, account};
use crate::{Listing, pick};
use neocloud_store::ListedRelease;
use serde_json::{Value, json};

impl Catalog {
    /// Read the app's releases now, then deploy what auto-deploy calls for. Records a failure on the app. `full`
    /// skips the conditional request ("sync now", a webhook); the poll sends the last `ETag`.
    pub async fn sync(&self, app: &str, full: bool) -> Result<Value, CatalogError> {
        let source = self.require(app).await?;
        self.refresh(&source, full, source.auto_deploy).await
    }

    async fn refresh(&self, source: &Source, full: bool, auto_deploy: bool) -> Result<Value, CatalogError> {
        let app = &source.app;
        let result = self.sync_source(source, full, auto_deploy).await;
        self.record_outcome(source, result.as_ref().err().map(|e| format!("{e:#}")).as_deref()).await;
        match result {
            Ok(read) => Ok(json!({ "app": app, "releases_read": read })),
            Err(e) => {
                tracing::warn!(%app, location = %source.location, error = %format!("{e:#}"), "could not sync releases");
                Err(CatalogError::invalid(format!("{e:#}")))
            }
        }
    }

    /// Explicitly install the latest stable release, even when automatic deployments are disabled.
    pub async fn install(&self, app: &str) -> Result<Value, CatalogError> {
        let source = self.require(app).await?;
        self.refresh(&source, true, false).await?;
        let release = self
            .runtime()
            .store()
            .newest_stable_release(app)
            .await?
            .ok_or_else(|| CatalogError::NotFound(format!("{app} has no stable release to install")))?;
        let built = self
            .build(&source, &release.tag, true, None)
            .await
            .map_err(|error| CatalogError::invalid(format!("{error:#}")))?;
        Ok(built.answer(self.runtime().settings(), app, &release.tag))
    }

    /// Store how the sync went. The previous error comes back from the same statement, so a failure is logged when it
    /// starts or changes, and a recovery once, not on every poll.
    async fn record_outcome(&self, source: &Source, failure: Option<&str>) {
        let app = &source.app;
        match self.runtime().store().record_sync(app, failure).await {
            Ok(Some(before)) => match (failure, before) {
                (Some(now), before) if before.as_deref() != Some(now) => {
                    self.runtime().event(
                        app,
                        "-",
                        "warn",
                        format!("could not fetch releases from {}: {now}", source.location),
                    );
                }
                (None, Some(_)) => self.runtime().event(
                    app,
                    "-",
                    "info",
                    format!("fetching releases from {} works again", source.location),
                ),
                _ => {}
            },
            Ok(None) => {}
            Err(e) => tracing::warn!(%app, error = %e, "could not record a sync"),
        }
    }

    /// Returns how many releases were read (0 when nothing changed).
    async fn sync_source(&self, source: &Source, full: bool, auto_deploy: bool) -> anyhow::Result<usize> {
        let port = self.port(source)?;
        let etag = if full { None } else { source.etag.as_deref() };
        let read = match port.releases(account(source), &source.location, etag).await? {
            Listing::Unchanged => 0,
            Listing::Releases { releases, etag } => {
                let count = releases.len();
                let picked: Vec<_> =
                    releases.iter().map(|release| (release, pick(&release.assets, &source.asset))).collect();
                let listed: Vec<ListedRelease<'_>> = picked
                    .iter()
                    .map(|(release, picked)| match picked {
                        Ok(asset) => ListedRelease { release, asset: Some(asset), problem: None },
                        Err(problem) => {
                            ListedRelease { release, asset: None, problem: Some(problem.as_str()) }
                        }
                    })
                    .collect();
                let found =
                    self.runtime().store().record_releases(&source.app, &listed, etag.as_deref()).await?;
                // oldest first, so the log reads in the order they were published
                for new in found.into_iter().rev() {
                    let tag = new.tag;
                    let location = &source.location;
                    match (new.asset, new.problem) {
                        (Some(asset), _) => self.runtime().event(
                            &source.app,
                            "-",
                            "info",
                            format!("found release {tag} on {location} ({asset})"),
                        ),
                        (None, problem) => self.runtime().event(
                            &source.app,
                            "-",
                            "warn",
                            format!(
                                "found release {tag} on {location}, with no archive for this app: {}",
                                problem.unwrap_or_default()
                            ),
                        ),
                    }
                }
                count
            }
        };
        if auto_deploy {
            self.auto_deploy(source).await?;
        }
        Ok(read)
    }

    /// The newest stable release goes live when it has never been built; newer prereleases become previews.
    async fn auto_deploy(&self, source: &Source) -> anyhow::Result<()> {
        let store = self.runtime().store();
        let newest = store.newest_stable_release(&source.app).await?;
        let since = newest.as_ref().and_then(|newest| newest.published_at);
        if let Some(newest) = &newest
            && newest.status == "available"
        {
            // a build failure is recorded on the release; the sync itself goes on
            let _ = self.build(source, &newest.tag, true, None).await;
        }
        if source.previews {
            for tag in store.available_prereleases(&source.app, since).await? {
                let _ = self.build(source, &tag, false, None).await;
            }
        }
        Ok(())
    }
}
