//! The apps loaded on this node: lazy loading from storage, the VM pool per app, hot swap on deploy, idle eviction.
//!
//! No app is loaded at startup. The first request (or queue message, or cron occurrence) for an app on this node
//! resolves its active revision, fetches the bundle (local cache first, then the platform store), builds the pool
//! and serves. Concurrent first requests share one build. A deploy announced on the store swaps the pool of every
//! node that has the app loaded; a node that doesn't have it does nothing until its first request.

use crate::{
    bundle::Bundle,
    config::Config,
    store::Store,
    vm::{Platform, Vm},
};
use parking_lot::Mutex;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicU64, AtomicUsize, Ordering},
    },
    time::{Instant, SystemTime, UNIX_EPOCH},
};

/// One app's revision, loaded on this node.
pub struct Loaded {
    pub app: String,
    pub revision: String,
    pub bundle: Arc<Bundle>,
    vms: Vec<Vm>,
    next: AtomicUsize,
    last_used: AtomicU64,
    pub load_ms: u128,
    pub source: &'static str,
}

impl Loaded {
    /// A VM from the pool: an idle one if there is one, otherwise the next in turn.
    pub fn vm(&self) -> &Vm {
        self.last_used.store(now_secs(), Ordering::Relaxed);
        let start = self.next.fetch_add(1, Ordering::Relaxed);
        let count = self.vms.len();
        (0..count)
            .map(|offset| &self.vms[(start + offset) % count])
            .find(|vm| vm.is_idle())
            .unwrap_or(&self.vms[start % count])
    }

    fn memory(&self) -> usize {
        self.vms.iter().map(Vm::used_memory).sum()
    }
}

pub struct Runtime {
    pub cfg: Config,
    pub store: Store,
    pub platform: Arc<Platform>,
    loaded: Mutex<HashMap<String, Arc<Loaded>>>,
    /// Active revision per app, as last read from the store (`None`: the app has no deployment).
    active: Mutex<HashMap<String, Option<String>>>,
    /// One build at a time per app, so concurrent first requests share it.
    building: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl Runtime {
    pub fn new(cfg: Config, store: Store, platform: Arc<Platform>) -> Self {
        Self {
            cfg,
            store,
            platform,
            loaded: Mutex::default(),
            active: Mutex::default(),
            building: Mutex::default(),
        }
    }

    async fn active_revision(&self, app: &str) -> anyhow::Result<Option<String>> {
        if let Some(known) = self.active.lock().get(app).cloned() {
            return Ok(known);
        }
        let revision = self.store.active_revision(app).await?;
        self.active.lock().insert(app.to_owned(), revision.clone());
        Ok(revision)
    }

    fn build_lock(&self, app: &str) -> Arc<tokio::sync::Mutex<()>> {
        self.building.lock().entry(app.to_owned()).or_default().clone()
    }

    /// The app's active revision, loaded on this node (loading it now if it isn't), or `None` when the app has no
    /// deployment.
    pub async fn get(&self, app: &str) -> anyhow::Result<Option<Arc<Loaded>>> {
        let Some(revision) = self.active_revision(app).await? else { return Ok(None) };
        if let Some(loaded) =
            self.loaded.lock().get(app).filter(|loaded| loaded.revision == revision).cloned()
        {
            return Ok(Some(loaded));
        }
        let lock = self.build_lock(app);
        let _building = lock.lock().await;
        // another request may have built it while this one waited
        if let Some(loaded) =
            self.loaded.lock().get(app).filter(|loaded| loaded.revision == revision).cloned()
        {
            return Ok(Some(loaded));
        }
        let loaded = Arc::new(self.build(app, &revision).await?);
        self.loaded.lock().insert(app.to_owned(), loaded.clone());
        Ok(Some(loaded))
    }

    /// A specific revision for a preview URL: the active one is served from the normal pool, any other is loaded
    /// on its own (keyed `<app>@<revision>`) and evicted when idle like any app.
    pub async fn preview(&self, app: &str, revision: &str) -> anyhow::Result<Option<Arc<Loaded>>> {
        if self.active_revision(app).await?.as_deref() == Some(revision) {
            return self.get(app).await;
        }
        if !self.store.has_revision(app, revision).await? {
            return Ok(None);
        }
        let key = format!("{app}@{revision}");
        if let Some(loaded) = self.loaded.lock().get(&key).cloned() {
            return Ok(Some(loaded));
        }
        let lock = self.build_lock(&key);
        let _building = lock.lock().await;
        if let Some(loaded) = self.loaded.lock().get(&key).cloned() {
            return Ok(Some(loaded));
        }
        let loaded = Arc::new(self.build(app, revision).await?);
        self.loaded.lock().insert(key, loaded.clone());
        Ok(Some(loaded))
    }

    /// Fetch the bundle (local cache, else the store) and build the VM pool.
    async fn build(&self, app: &str, revision: &str) -> anyhow::Result<Loaded> {
        let started = Instant::now();
        let cached = self.cfg.bundle_cache.join(format!("{app}-{revision}.json"));
        let (bundle, source) = if let Ok(bytes) = tokio::fs::read(&cached).await {
            (serde_json::from_slice::<Bundle>(&bytes)?, "cache")
        } else {
            {
                let bundle = self
                    .store
                    .bundle(app, revision)
                    .await?
                    .ok_or_else(|| anyhow::anyhow!("revision {revision} of {app} is not in the store"))?;
                // bundles never change (content-addressed), so the cached copy can never be stale
                if tokio::fs::create_dir_all(&self.cfg.bundle_cache).await.is_ok() {
                    let _ = tokio::fs::write(&cached, serde_json::to_vec(&bundle)?).await;
                }
                (bundle, "store")
            }
        };
        let secrets = self.store.secrets(app).await?;
        let mut vms = Vec::with_capacity(self.cfg.pool_size);
        for _ in 0..self.cfg.pool_size {
            vms.push(Vm::load(app, revision, &bundle, &secrets, self.platform.clone()).await?);
        }
        let load_ms = started.elapsed().as_millis();
        tracing::info!(app, revision, source, vms = vms.len(), load_ms, "loaded app");
        Ok(Loaded {
            app: app.to_owned(),
            revision: revision.to_owned(),
            bundle: Arc::new(bundle),
            vms,
            next: AtomicUsize::new(0),
            last_used: AtomicU64::new(now_secs()),
            load_ms,
            source,
        })
    }

    /// A deploy, rollback or secret change was announced: re-read the active revision and, if the app is loaded here,
    /// build the new pool in the background and swap it in. Requests in flight finish on the old pool.
    pub async fn on_announce(self: &Arc<Self>, app: &str) {
        let revision = match self.store.active_revision(app).await {
            Ok(revision) => revision,
            Err(error) => {
                tracing::warn!(app, %error, "could not read the active revision after an announcement");
                self.active.lock().remove(app);
                return;
            }
        };
        self.active.lock().insert(app.to_owned(), revision.clone());
        let is_loaded = self.loaded.lock().contains_key(app);
        match revision {
            Some(revision) if is_loaded => self.swap(app, &revision).await,
            None => {
                self.loaded.lock().remove(app);
            }
            Some(_) => {} // not loaded here: the next request loads the new revision
        }
    }

    async fn swap(&self, app: &str, revision: &str) {
        let lock = self.build_lock(app);
        let _building = lock.lock().await;
        match self.build(app, revision).await {
            Ok(loaded) => {
                self.loaded.lock().insert(app.to_owned(), Arc::new(loaded));
                tracing::info!(app, revision, "swapped to the new revision");
            }
            // the old pool keeps serving; the next request retries the build
            Err(error) => {
                tracing::error!(app, revision, %error, "the new revision failed to load; still serving the old one")
            }
        }
    }

    /// Re-read every active revision (the backstop for a missed announcement): swap what changed, drop what was
    /// undeployed.
    pub async fn refresh(self: &Arc<Self>) -> anyhow::Result<()> {
        let active = self.store.active_revisions().await?;
        {
            let mut known = self.active.lock();
            known.clear();
            known.extend(active.iter().map(|(app, revision)| (app.clone(), Some(revision.clone()))));
        }
        let stale: Vec<(String, String)> = self
            .loaded
            .lock()
            .iter()
            .filter(|(key, _)| !key.contains('@'))
            .map(|(_, loaded)| loaded)
            .filter_map(|loaded| match active.get(&loaded.app) {
                Some(revision) if *revision != loaded.revision => {
                    Some((loaded.app.clone(), revision.clone()))
                }
                _ => None,
            })
            .collect();
        for (app, revision) in stale {
            self.swap(&app, &revision).await;
        }
        Ok(())
    }

    /// Unload apps with no traffic for `idle_evict`. The next request loads them again.
    pub fn evict(&self) -> Vec<String> {
        let cutoff = now_secs().saturating_sub(self.cfg.idle_evict.as_secs());
        let mut loaded = self.loaded.lock();
        let idle: Vec<String> = loaded
            .iter()
            .filter(|(_, l)| l.last_used.load(Ordering::Relaxed) < cutoff)
            .map(|(key, _)| key.clone())
            .collect();
        for app in &idle {
            loaded.remove(app);
            tracing::info!(app, "evicted idle app");
        }
        idle
    }

    /// What this node has loaded, for the heartbeat and the cluster view.
    pub fn summary(&self) -> Value {
        let loaded = self.loaded.lock();
        let apps: serde_json::Map<String, Value> = loaded
            .iter()
            .map(|(key, l)| {
                (
                    key.clone(),
                    json!({
                        "revision": l.revision,
                        "vms": l.vms.len(),
                        "memory_bytes": l.memory(),
                        "idle_secs": now_secs().saturating_sub(l.last_used.load(Ordering::Relaxed)),
                        "load_ms": l.load_ms,
                        "loaded_from": l.source,
                    }),
                )
            })
            .collect();
        Value::Object(apps)
    }
}
