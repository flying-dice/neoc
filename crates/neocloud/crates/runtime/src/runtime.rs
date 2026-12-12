//! The apps loaded on this node: lazy loading from storage, the VM pool per app, hot swap on deploy, idle eviction.
//!
//! No app is loaded at startup. The first request (or queue message, or cron occurrence) for an app on this node
//! resolves its active revision, fetches the bundle (local cache first, then the platform store), builds the pool
//! and serves. Concurrent first requests share one build. A deploy announced on the store swaps the pool of every
//! node that has the app loaded; a node that doesn't have it does nothing until its first request.

use crate::{
    Settings,
    bundle_cache::{BundleCache, BundleOrigin},
    resources::ResourceRuntime,
};
use neocloud_domain::{bundle::Bundle, resource::matches_provider};
use neocloud_ports::now_ms;
use neocloud_sandbox::{Platform, Resources, Vm};
use neocloud_store::Store;
use parking_lot::Mutex;
use serde_json::{Value, json};
use std::{
    collections::{BTreeSet, HashMap},
    sync::{
        Arc,
        atomic::{AtomicU64, AtomicUsize, Ordering},
    },
    time::Instant,
};

/// One app's revision, loaded on this node.
pub struct Loaded {
    pub app: String,
    pub revision: String,
    pub bundle: Arc<Bundle>,
    /// The admitted `.app.ntar` this revision runs from, when it came in one: it serves the app's non-text `public/` files.
    pub carried: Option<Arc<neocloud_sandbox::ntar::Carried>>,
    /// The modules granted to the app when this pool was built.
    grants: BTreeSet<String>,
    vms: Vec<Vm>,
    next: AtomicUsize,
    last_used: AtomicU64,
    pub load_ms: u128,
    pub loaded_from: BundleOrigin,
}

impl Loaded {
    /// A VM from the pool: an idle one if there is one, otherwise the next in turn.
    pub fn vm(&self) -> &Vm {
        self.select_vm(Vm::is_idle)
    }

    pub fn http_vm(&self) -> &Vm {
        self.select_vm(Vm::has_http_capacity)
    }

    fn select_vm(&self, available: fn(&Vm) -> bool) -> &Vm {
        self.last_used.store(now_secs(), Ordering::Relaxed);
        let start = self.next.fetch_add(1, Ordering::Relaxed);
        let count = self.vms.len();
        (0..count)
            .map(|offset| &self.vms[(start + offset) % count])
            .find(|vm| available(vm))
            .unwrap_or(&self.vms[start % count])
    }

    fn memory(&self) -> usize {
        self.vms.iter().map(Vm::used_memory).sum()
    }
}

pub struct Runtime {
    cfg: Settings,
    store: Store,
    platform: Arc<Platform>,
    bundles: BundleCache,
    resources: Arc<ResourceRuntime>,
    loaded: Mutex<HashMap<String, Arc<Loaded>>>,
    /// Active revision per app, as last read from the store (`None`: the app has no deployment).
    active: Mutex<HashMap<String, Option<String>>>,
    /// The revision per app whose build failed while another revision was loaded and still serving. Cleared by the
    /// next announcement, which retries the build.
    failed: Mutex<HashMap<String, String>>,
    /// One build at a time per app, so concurrent first requests share it.
    building: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
}

/// A revision id as people read it: its first 8 digits.
pub fn short(revision: &str) -> &str {
    revision.get(..8).unwrap_or(revision)
}

fn now_secs() -> u64 {
    u64::try_from(now_ms() / 1000).unwrap_or(0)
}

impl Runtime {
    pub fn new(cfg: Settings, store: Store, platform: Arc<Platform>) -> Self {
        Self {
            bundles: BundleCache::new(cfg.bundle_cache.clone()),
            resources: Arc::new(ResourceRuntime {
                store: store.clone(),
                platform: platform.clone(),
                cache: cfg.bundle_cache.clone(),
            }),
            cfg,
            store,
            platform,
            loaded: Mutex::default(),
            active: Mutex::default(),
            failed: Mutex::default(),
            building: Mutex::default(),
        }
    }

    /// This node's settings.
    pub fn settings(&self) -> &Settings {
        &self.cfg
    }

    /// The platform store (revisions, secrets, nodes, logs).
    pub fn store(&self) -> &Store {
        &self.store
    }

    /// The platform's ports (KV, cache, SQL, queues, logs) as apps see them.
    pub fn platform(&self) -> &Platform {
        &self.platform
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
        let previous = self.loaded.lock().get(app).cloned();
        if let Some(previous) = previous.filter(|_| self.failed.lock().get(app) == Some(&revision)) {
            return Ok(Some(previous)); // this revision already failed to load here: keep serving the one that works
        }
        match self.build(app, &revision).await {
            Ok(built) => {
                let loaded = Arc::new(built);
                self.loaded.lock().insert(app.to_owned(), loaded.clone());
                self.failed.lock().remove(app);
                Ok(Some(loaded))
            }
            Err(error) => match self.loaded.lock().get(app).cloned() {
                Some(previous) => {
                    self.keep_serving(app, &revision, &previous);
                    Ok(Some(previous))
                }
                None => Err(error),
            },
        }
    }

    /// A revision failed to load while `previous` is loaded: remember it, and say in the app's log which one serves on.
    fn keep_serving(&self, app: &str, failed: &str, previous: &Loaded) {
        self.failed.lock().insert(app.to_owned(), failed.to_owned());
        self.event(
            app,
            failed,
            "warn",
            format!("{} failed to load: still serving {}", short(failed), short(&previous.revision)),
        );
    }

    /// A specific revision for a preview URL: the active one is served from the normal pool, any other is loaded
    /// on its own (keyed `<app>@<revision>`) and evicted when idle like any app.
    pub async fn preview(&self, app: &str, revision: &str) -> anyhow::Result<Option<Arc<Loaded>>> {
        if self.active_revision(app).await?.as_deref() == Some(revision) {
            // the live path falls back to the last revision that loaded; a preview names one revision, so it serves
            // that one or says why it can't (it is built below)
            let live = self.get(app).await?;
            if live.as_ref().is_some_and(|loaded| loaded.revision == revision) {
                return Ok(live);
            }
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

    /// Write a platform event into the app's log (the console's Logs page and every telemetry sink), from this node.
    /// Called once, by the node that did the thing: a deploy, a release build, a load, a dead letter.
    pub fn event(&self, app: &str, revision: &str, level: &str, message: impl Into<String>) {
        self.platform.logs.write(app, revision, &self.cfg.node, level, message);
    }

    /// Fetch the bundle (local cache, else the store) and build the VM pool. A failure is logged to the app.
    async fn build(&self, app: &str, revision: &str) -> anyhow::Result<Loaded> {
        let built = self.build_pool(app, revision).await;
        match &built {
            Ok(loaded) => self.event(
                app,
                revision,
                "info",
                format!(
                    "loaded {} on this node: {} VMs in {} ms, from the {}",
                    short(revision),
                    loaded.vms.len(),
                    loaded.load_ms,
                    loaded.loaded_from.as_str()
                ),
            ),
            Err(error) => {
                self.event(app, revision, "error", format!("{} failed to load: {error:#}", short(revision)));
            }
        }
        built
    }

    async fn build_pool(&self, app: &str, revision: &str) -> anyhow::Result<Loaded> {
        let started = Instant::now();
        let (bundle, loaded_from) = self.bundles.get_or_fetch(&self.store, app, revision).await?;
        let secrets = self.store.secrets(app).await?;
        let grants = self.store.granted_modules(app).await?;
        // an app that came in an `.app.ntar` loads from the stored archive, admitted again on this node
        let (carried, bundle) =
            match crate::ntar::carried(&self.store, &self.cfg.bundle_cache, app, revision, &bundle).await? {
                Some((carried, verified)) => (Some(carried), verified),
                None => (None, bundle),
            };
        let bindings = neocloud_store::resolve_bindings(&self.store, app, &bundle).await?;
        for (name, reason) in bindings.iter().filter_map(|(name, r)| r.as_ref().err().map(|e| (name, e))) {
            self.event(app, revision, "warn", format!("binding {name} can't be used: {reason}"));
        }
        let bundle = Arc::new(bundle);
        let mut vms = Vec::with_capacity(self.cfg.pool_size);
        for _ in 0..self.cfg.pool_size {
            let resources =
                Resources { bundle: bundle.clone(), host: self.resources.clone(), carried: carried.clone() };
            vms.push(
                Vm::load(
                    app,
                    revision,
                    resources,
                    &secrets,
                    bindings.clone(),
                    &grants,
                    self.platform.clone(),
                )
                .await?,
            );
        }
        let load_ms = started.elapsed().as_millis();
        tracing::info!(
            app,
            revision,
            loaded_from = loaded_from.as_str(),
            vms = vms.len(),
            load_ms,
            "loaded app"
        );
        Ok(Loaded {
            app: app.to_owned(),
            revision: revision.to_owned(),
            bundle,
            carried: carried.clone(),
            grants,
            vms,
            next: AtomicUsize::new(0),
            last_used: AtomicU64::new(now_secs()),
            load_ms,
            loaded_from,
        })
    }

    /// A deploy, rollback, secret or grant change was announced: re-read the active revision and, if the app is loaded here,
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
        if revision.is_some() {
            self.retry_resource_consumers(&[app]).await;
        }
        // apps loaded here that bind this one resolve their bindings again: a share added or revoked applies at once
        let binders = self.binders_of(app);
        for (binder, binder_revision) in binders {
            let runtime = self.clone();
            tokio::spawn(async move { runtime.swap(&binder, &binder_revision).await });
        }
        let is_loaded = self.loaded.lock().contains_key(app);
        match revision {
            Some(revision) if is_loaded => self.swap(app, &revision).await,
            None => {
                // the app was deleted: its pools (and previews, keyed `<app>@<revision>`) and database connections go
                let preview = format!("{app}@");
                self.loaded.lock().retain(|key, _| key != app && !key.starts_with(&preview));
                self.failed.lock().remove(app);
                self.platform.sql.forget(app);
            }
            Some(_) => {} // not loaded here: the next request loads the new revision
        }
    }

    /// Permit a failed revision to load again when a provider it can import changes.
    /// VMs that loaded successfully already resolve resources against the store on each use.
    async fn retry_resource_consumers(&self, providers: &[&str]) {
        if providers.is_empty() {
            return;
        }
        let failed = self.failed.lock().clone();
        for (app, revision) in failed {
            let bundle = self.bundles.get_or_fetch(&self.store, &app, &revision).await;
            let Ok((bundle, _)) = bundle else { continue };
            let matches = bundle.resource_allowlist.iter().any(|pattern| {
                providers.iter().any(|provider| *provider != app && matches_provider(pattern, &app, provider))
            });
            if matches {
                let mut failed = self.failed.lock();
                if failed.get(&app) == Some(&revision) {
                    failed.remove(&app);
                }
            }
        }
    }

    /// The (app, revision) of every app loaded here that binds `owner`'s resources.
    fn binders_of(&self, owner: &str) -> Vec<(String, String)> {
        self.loaded
            .lock()
            .iter()
            .filter(|(key, loaded)| {
                !key.contains('@')
                    && loaded.app != owner
                    && loaded
                        .bundle
                        .bindings
                        .values()
                        .any(|b| b.owner_and_name(&loaded.app).is_ok_and(|(_, bound, _)| bound == owner))
            })
            .map(|(_, loaded)| (loaded.app.clone(), loaded.revision.clone()))
            .collect()
    }

    async fn swap(&self, app: &str, revision: &str) {
        let lock = self.build_lock(app);
        let _building = lock.lock().await;
        self.failed.lock().remove(app);
        match self.build(app, revision).await {
            Ok(loaded) => {
                self.loaded.lock().insert(app.to_owned(), Arc::new(loaded));
                tracing::info!(app, revision, "swapped to the new revision");
            }
            Err(error) => {
                // a revoked grant must take effect even when what is left can't load: the old pool, which still holds
                // the module, goes, and the next request retries the build and fails with the reason
                let revoked = match self.store.granted_modules(app).await {
                    Ok(now) => self.loaded.lock().get(app).is_some_and(|old| !old.grants.is_subset(&now)),
                    Err(_) => false,
                };
                if revoked {
                    self.loaded.lock().remove(app);
                    tracing::error!(app, revision, %error, "the app can't load without the modules taken back; stopped serving it");
                } else {
                    // the old pool keeps serving, and the app's log says so
                    tracing::error!(app, revision, %error, "the new revision failed to load; still serving the old one");
                    let previous = self.loaded.lock().get(app).cloned();
                    if let Some(previous) = previous {
                        self.keep_serving(app, revision, &previous);
                    }
                }
            }
        }
    }

    /// Re-read every active revision and grant (the backstop for a missed announcement): swap what changed, drop what
    /// was undeployed.
    pub async fn refresh(self: &Arc<Self>) -> anyhow::Result<()> {
        let active = self.store.active_revisions().await?;
        let grants = self.store.all_granted().await?;
        let providers = {
            let mut known = self.active.lock();
            let changed: Vec<&str> = active
                .iter()
                .filter(|(app, revision)| known.get(*app).and_then(Option::as_ref) != Some(*revision))
                .map(|(app, _)| app.as_str())
                .collect();
            known.clear();
            known.extend(active.iter().map(|(app, revision)| (app.clone(), Some(revision.clone()))));
            changed
        };
        self.retry_resource_consumers(&providers).await;
        let none = BTreeSet::new();
        let stale: Vec<(String, String)> = self
            .loaded
            .lock()
            .iter()
            .filter(|(key, _)| !key.contains('@'))
            .map(|(_, loaded)| loaded)
            .filter_map(|loaded| {
                let revision = active.get(&loaded.app)?;
                let granted = grants.get(&loaded.app).unwrap_or(&none);
                let changed = *revision != loaded.revision || *granted != loaded.grants;
                // a revision that failed to load here isn't retried until something changes (an announcement)
                let failed =
                    self.failed.lock().get(&loaded.app) == Some(revision) && *granted == loaded.grants;
                (changed && !failed).then(|| (loaded.app.clone(), revision.clone()))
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
                        "loaded_from": l.loaded_from.as_str(),
                    }),
                )
            })
            .collect();
        Value::Object(apps)
    }
}
