//! The node's local, content-addressed cache of bundles. A bundle never changes under its revision id, so a cached
//! copy can never be stale.

use neocloud_domain::bundle::Bundle;
use neocloud_store::Store;
use std::path::PathBuf;

/// Where a loaded bundle came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BundleOrigin {
    Cache,
    Store,
}

impl BundleOrigin {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cache => "cache",
            Self::Store => "store",
        }
    }
}

pub struct BundleCache {
    dir: PathBuf,
}

impl BundleCache {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// The bundle of a revision: the cached copy, else the store's (which is then cached, best effort).
    pub async fn get_or_fetch(
        &self,
        store: &Store,
        app: &str,
        revision: &str,
    ) -> anyhow::Result<(Bundle, BundleOrigin)> {
        let path = self.dir.join(format!("{app}-{revision}.json"));
        if let Ok(bytes) = tokio::fs::read(&path).await {
            return Ok((serde_json::from_slice::<Bundle>(&bytes)?, BundleOrigin::Cache));
        }
        let bundle = store
            .bundle(app, revision)
            .await?
            .ok_or_else(|| anyhow::anyhow!("revision {revision} of {app} is not in the store"))?;
        if tokio::fs::create_dir_all(&self.dir).await.is_ok() {
            let _ = tokio::fs::write(&path, serde_json::to_vec(&bundle)?).await;
        }
        Ok((bundle, BundleOrigin::Store))
    }
}
