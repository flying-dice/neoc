//! The node's local cache of bundles, keyed by revision id. A bundle is named by the hash of its content, so a cached copy
//! is used only if it parses and hashes to the revision asked for; anything else (damaged, stale, or another revision's) is
//! ignored and the store's copy is fetched and kept in its place. The files live in the node's private cache
//! ([`neocloud_sandbox::cache`]): a folder only this node's user can write, and files it owns.

use neocloud_domain::bundle::Bundle;
use neocloud_sandbox::cache::PrivateCache;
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

/// The cached bundle in `bytes`, when it is the one `revision` names.
pub(crate) fn intact(bytes: &[u8], revision: &str) -> Option<Bundle> {
    let bundle: Bundle = serde_json::from_slice(bytes).ok()?;
    (bundle.revision().ok()? == revision).then_some(bundle)
}

impl BundleCache {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// The bundle of a revision: the cached copy if it is intact (see [`intact`]), else the store's, which is then cached,
    /// best effort. Whether the revision is a sealed app is not read from either bundle: the store's own record of its
    /// archive decides (`ntar::carried`).
    pub async fn get_or_fetch(
        &self,
        store: &Store,
        app: &str,
        revision: &str,
    ) -> anyhow::Result<(Bundle, BundleOrigin)> {
        let name = format!("{app}-{revision}.json");
        let cached = {
            let (dir, name, revision) = (self.dir.clone(), name.clone(), revision.to_owned());
            tokio::task::spawn_blocking(move || {
                let cache = PrivateCache::open(&dir).ok()?;
                intact(&cache.read(&[], &name)?, &revision)
            })
            .await?
        };
        if let Some(bundle) = cached {
            return Ok((bundle, BundleOrigin::Cache));
        }
        let bundle = store
            .bundle(app, revision)
            .await?
            .ok_or_else(|| anyhow::anyhow!("revision {revision} of {app} is not in the store"))?;
        let (dir, bytes) = (self.dir.clone(), serde_json::to_vec(&bundle)?);
        // a cache that cannot be kept safely is not used; the store's copy is
        let _ = tokio::task::spawn_blocking(move || PrivateCache::open(&dir)?.publish(&[], &name, &bytes))
            .await?;
        Ok((bundle, BundleOrigin::Store))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bundle(main: &str) -> Bundle {
        serde_json::from_value(serde_json::json!({ "files": { "main.luau": main } })).unwrap()
    }

    #[test]
    fn a_cached_bundle_is_used_only_for_the_revision_it_hashes_to() {
        let (one, two) = (bundle("return 1"), bundle("return 2"));
        let (id_one, id_two) = (one.revision().unwrap(), two.revision().unwrap());
        assert_ne!(id_one, id_two);
        let bytes = serde_json::to_vec(&one).unwrap();
        assert_eq!(intact(&bytes, &id_one).unwrap().files["main.luau"], "return 1");
        assert!(intact(&bytes, &id_two).is_none(), "another revision's bundle");
        assert!(intact(b"not json", &id_one).is_none());
        assert!(intact(&bytes[..bytes.len() / 2], &id_one).is_none());
        // a bundle edited after it was cached no longer hashes to its name
        let edited = String::from_utf8(bytes).unwrap().replace("return 1", "return 3");
        assert!(intact(edited.as_bytes(), &id_one).is_none());
    }
}
