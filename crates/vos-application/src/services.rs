//! Use cases. They depend only on ports and the domain.
//!
//! Lifecycle of an app: install, enable, disable (data kept, agent access blocked), delete data,
//! reload (dev: rebuild the VM, keep the DB), update (a newer version on the same DB), uninstall. Installs are recorded in the system database and
//! restored at start; an app that cannot load is marked failed and isolated, the others carry on.

use crate::{
    files::FileStore,
    ports::{
        AppBus, AppData, AppPackage, AppRuntime, AppTools, CallContext, Clock, DataStore, EventSink, Fetcher,
        InstalledApp, InstalledAppStore, PageHandlers, ServerEvent, SqlMigration, ToolRegistry,
    },
    AppError, PortError,
};
use parking_lot::Mutex;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    cmp::Ordering as VersionOrder,
    collections::HashMap,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
};
use tracing::Instrument as _;
use vos_domain::{
    api::{AppPreview, Catalog, InstalledInfo},
    protocol::codes,
    resolve_url, source_label, version_order, Actor, AgentIdentity, AppId, AppRef, Csp, DomainError,
    Manifest, PackageBudget, Permissions, QualifiedToolName, Registry, ToolSpec, WindowDecl,
};

/// Every collaborator of [`AppService`].
pub struct Ports {
    pub fetcher: Arc<dyn Fetcher>,
    pub data: Arc<dyn DataStore>,
    /// The app's managed files, removed together with its database.
    pub files: Arc<dyn FileStore>,
    pub runtime: Arc<dyn AppRuntime>,
    pub tools: Arc<dyn ToolRegistry>,
    pub events: Arc<dyn EventSink>,
    pub installed: Arc<dyn InstalledAppStore>,
    pub clock: Arc<dyn Clock>,
    /// The catalog Discover browses: registry files (`{"apps": [...]}`) or app refs, by URL.
    pub registries: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppStatus {
    Running,
    /// Installed, data kept, VM unloaded, tools hidden from agents.
    Disabled,
    /// Could not load (the message says why); the record stays so it can be fixed, reloaded or uninstalled.
    Failed(String),
}

impl AppStatus {
    fn to_wire(&self) -> vos_domain::api::AppState {
        use vos_domain::api::AppState;
        match self {
            Self::Running => AppState::Running,
            Self::Disabled => AppState::Disabled,
            Self::Failed(_) => AppState::Failed,
        }
    }

    fn describe(&self) -> String {
        match self {
            Self::Running => "running".into(),
            Self::Disabled => "disabled".into(),
            Self::Failed(why) => format!("failed ({why})"),
        }
    }
}

/// How an app presents itself in the Dock and the library, from its package manifest.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Display {
    pub icon: Option<String>,
    pub tint: Option<String>,
    pub description: Option<String>,
    /// The default window and its minimum size, when the manifest states one.
    pub window: Option<WindowDecl>,
    /// The browser features its frame asks for (`allow` of the iframe): `camera`, `clipboard-write`, ...
    pub permissions: Vec<&'static str>,
}

impl Display {
    fn of(manifest: &Manifest) -> Self {
        Self {
            icon: manifest.icon.clone(),
            tint: manifest.tint.clone(),
            description: manifest.description.clone(),
            window: manifest.window.clone(),
            permissions: manifest.ui.permissions.features(),
        }
    }
}

/// An app's page, as fetched and verified at install: its built static files, kept in memory by their
/// path under the app's `ui.root` (`assets/a.js`). The host serves them at `/apps/<id>/static/...`; whether they
/// are kept in memory or in a directory is this type's business, not the route's.
#[derive(Clone, Debug)]
pub struct StaticSite {
    files: HashMap<String, StaticFile>,
    entry: String,
    /// What the page may load from other origins, as the app declared it.
    pub csp: Csp,
    /// The browser features the app's frame asks for.
    pub permissions: Permissions,
}

/// One verified static file.
#[derive(Clone, Debug)]
pub struct StaticFile {
    pub bytes: Arc<[u8]>,
    /// SHA-256 (hex, lowercase) of `bytes`: the file's validator.
    pub sha256: String,
}

impl StaticSite {
    /// The file at `path` (relative to the root), when the app has it. An exact match: there is no fallback page.
    #[must_use]
    pub fn get(&self, path: &str) -> Option<&StaticFile> {
        self.files.get(path)
    }

    /// The path of the page the frame loads.
    #[must_use]
    pub fn entry(&self) -> &str {
        &self.entry
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppInfo {
    pub id: AppId,
    pub name: String,
    pub version: String,
    pub source_url: String,
    pub status: AppStatus,
    pub display: Display,
}

/// The calls of one app's handlers that may run at once, whoever makes them and over however many connections: more are refused
/// at once (`-32000`, "busy") instead of queuing behind handlers that may never return. The shell's own queue per app is a courtesy
/// that stays under it; this is what holds against a client that ignores the courtesy.
pub const MAX_CALLS_PER_APP: usize = 8;

/// The places of one load of an app. A reload or an uninstall drops it and the next load starts with all of them: what the old load
/// still runs ends with it (the runtime ends a call whose app is unloaded) and gives back to a counter nobody asks any more.
#[derive(Default)]
struct CallSlots(Arc<AtomicUsize>);

/// One place held by a call that is running; given back when the call ends or is dropped (a cancelled request's task is aborted).
struct CallSlot(Arc<AtomicUsize>);

impl CallSlots {
    fn take(&self) -> Option<CallSlot> {
        self.0
            .try_update(Ordering::AcqRel, Ordering::Acquire, |n| (n < MAX_CALLS_PER_APP).then_some(n + 1))
            .ok()
            .map(|_| CallSlot(self.0.clone()))
    }
}

impl Drop for CallSlot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

/// A loaded app: its database, its tools and its page.
struct Active {
    calls: CallSlots,
    data: Arc<dyn AppData>,
    name: String,
    display: Display,
    /// The app's agent tools: every public method it serves on the bus, described by its contract.
    tools: Vec<ToolSpec>,
    /// The method each tool is: tool name to method. An agent's call is a request on the bus.
    methods: HashMap<String, String>,
    /// The app's contract (`openrpc.json`): every request, answer and notification of the app on the bus is held to it.
    contract: Option<Arc<crate::contract::AppContract>>,
    site: Arc<StaticSite>,
}

/// `addSite` is the agent tool `add_site` (a tool name is `[a-z][a-z0-9_]*`).
fn tool_name(method: &str) -> String {
    let mut name = String::with_capacity(method.len() + 4);
    for c in method.chars() {
        if c.is_ascii_uppercase() {
            name.push('_');
            name.push(c.to_ascii_lowercase());
        } else {
            name.push(c);
        }
    }
    name
}

/// The tools (and the method each is) of the public handlers on the bus.
fn tools_of(bus: Vec<(ToolSpec, String)>) -> (Vec<ToolSpec>, HashMap<String, String>) {
    let mut tools = Vec::new();
    let mut methods = HashMap::new();
    for (spec, method) in bus {
        methods.insert(spec.name.clone(), method);
        tools.push(spec);
    }
    (tools, methods)
}

struct AppEntry {
    record: InstalledApp,
    name: String,
    display: Display,
    status: AppStatus,
    active: Option<Active>,
}

pub struct AppService {
    p: Ports,
    apps: Mutex<HashMap<AppId, AppEntry>>,
    /// The handlers the open pages registered on the bus: bound after the `/rpc` adapter is built (it is built on this).
    pages: std::sync::OnceLock<std::sync::Weak<dyn PageHandlers>>,
}

/// An app ref as fetched: where from, the parsed document and the SHA-256 (hex) of the bytes it came from, which
/// is what a preview shows and an install must match.
struct FetchedRef {
    url: String,
    app_ref: AppRef,
    sha256: String,
}

impl FetchedRef {
    /// The ref itself when it still has the digest a preview showed (the person approved that one, not this).
    fn pinned(self, sha256: &str) -> Result<Self, AppError> {
        if !self.sha256.eq_ignore_ascii_case(sha256) {
            return Err(DomainError::RefChanged {
                expected: sha256.to_ascii_lowercase(),
                actual: self.sha256,
            }
            .into());
        }
        Ok(self)
    }
}

/// What an install record keeps of a load: where the app ref came from, its version and its digest.
// TODO: clean-code - 0.4 - NAMING: no approval is left in it, only what a load records; rename (`LoadedRevision`).
struct Approval {
    source_url: String,
    version: String,
    ref_sha256: String,
}

impl Approval {
    fn of(fetched: &FetchedRef) -> Self {
        let m = &fetched.app_ref.manifest;
        Self {
            source_url: fetched.url.clone(),
            version: m.version.clone(),
            ref_sha256: fetched.sha256.clone(),
        }
    }

    /// Record this approval; whether the record changed.
    fn apply(self, record: &mut InstalledApp) -> bool {
        let changed = record.source_url != self.source_url
            || record.version != self.version
            || record.ref_sha256 != self.ref_sha256;
        record.source_url = self.source_url;
        record.version = self.version;
        record.ref_sha256 = self.ref_sha256;
        changed
    }
}

/// What a reload or an update of an installed app starts from: its record, its database while it runs, and whether
/// it runs.
struct Reloadable {
    record: InstalledApp,
    data: Option<Arc<dyn AppData>>,
    running: bool,
}

/// A reloaded app ref must still be the app that was installed: the id is what names the app's database.
fn check_against_record(record: &InstalledApp, manifest: &Manifest) -> Result<(), DomainError> {
    if manifest.id != record.id {
        return Err(DomainError::AppIdChanged {
            installed: record.id.to_string(),
            served: manifest.id.to_string(),
        });
    }
    Ok(())
}

/// An update must be the installed app, at its version or a newer one. The same version is a rebuilt bundle, and a
/// version that is not a semantic version cannot be ordered, so neither is refused.
fn check_update(record: &InstalledApp, manifest: &Manifest) -> Result<(), DomainError> {
    check_against_record(record, manifest)?;
    if version_order(&manifest.version, &record.version) == Some(VersionOrder::Less) {
        return Err(DomainError::OlderVersion {
            app: record.id.to_string(),
            installed: record.version.clone(),
            offered: manifest.version.clone(),
        });
    }
    Ok(())
}

impl AppService {
    #[must_use]
    pub fn new(ports: Ports) -> Self {
        Self { p: ports, apps: Mutex::default(), pages: std::sync::OnceLock::new() }
    }

    /// The public methods `app` serves on the bus, the backend's then the open pages', as agent tools: one per method,
    /// named for it in snake case and described by the app's contract (a method it does not declare is a tool with
    /// no description, any object for params, and not read-only).
    fn bus_tools(
        &self,
        app: &AppId,
        contract: Option<&crate::contract::AppContract>,
    ) -> Vec<(ToolSpec, String)> {
        let pages = self.pages.get().and_then(std::sync::Weak::upgrade);
        let page_methods = pages.map_or_else(Vec::new, |p| p.handlers(app));
        let mut seen = std::collections::HashSet::new();
        let mut out = Vec::new();
        for method in self.p.runtime.handlers(app).into_iter().chain(page_methods) {
            if method.starts_with('_') || !seen.insert(method.clone()) {
                continue;
            }
            let name = tool_name(&method);
            if QualifiedToolName::new(app.clone(), &name).is_err() {
                continue;
            }
            let declared = contract.and_then(|c| c.request(&method));
            let spec = ToolSpec {
                name,
                title: declared.and_then(|d| d.summary.clone()),
                description: declared
                    .and_then(|d| d.description.clone().or_else(|| d.summary.clone()))
                    .unwrap_or_default(),
                input_schema: declared
                    .map_or_else(|| serde_json::json!({ "type": "object" }), |d| d.input_schema.clone()),
                read_only: declared.is_some_and(|d| d.read_only),
            };
            out.push((spec, method));
        }
        out
    }

    /// The handlers of `app` on the bus changed: its agent tools follow, and the agents are told when they did.
    pub async fn handlers_changed(&self, app: &AppId) {
        let contract = self.with_active(app, |a| a.contract.clone()).ok().flatten();
        let bus = self.bus_tools(app, contract.as_deref());
        let tools = {
            let mut apps = self.apps.lock();
            let Some(active) = apps.get_mut(app).and_then(|entry| entry.active.as_mut()) else { return };
            let (tools, methods) = tools_of(bus);
            if tools == active.tools {
                return;
            }
            active.tools.clone_from(&tools);
            active.methods = methods;
            tools
        };
        if let Err(e) = self.p.tools.publish(app, tools).await {
            tracing::warn!(%app, error = %e, "publishing the app's tools failed");
        }
    }

    /// The app's database handle.
    pub fn data_of(&self, app: &AppId) -> Result<Arc<dyn AppData>, AppError> {
        self.with_active(app, |a| a.data.clone())
    }

    // ---- install / uninstall ------------------------------------------------------------------------

    /// Install from an app-ref URL (file://, http://, https://: the Fetcher adapter decides how).
    pub async fn install_from_url(&self, app_ref_url: &str) -> Result<AppId, AppError> {
        let fetched = self.fetch_app_ref(app_ref_url).await?;
        self.install(fetched).await
    }

    /// Install what [`AppService::preview`] showed: the app ref at `app_ref_url` must still have the
    /// `sha256` the preview reported, else nothing is installed (the person approved that one, not this).
    pub async fn install_previewed(&self, app_ref_url: &str, sha256: &str) -> Result<AppId, AppError> {
        let fetched = self.fetch_app_ref(app_ref_url).await?.pinned(sha256)?;
        self.install(fetched).await
    }

    /// Install a fetched app ref, recording what was approved, and remember it across restarts.
    async fn install(&self, fetched: FetchedRef) -> Result<AppId, AppError> {
        let app_ref = &fetched.app_ref;
        let m = &app_ref.manifest;
        m.validate()?;
        if let Some(existing) = self.apps.lock().get(&m.id) {
            if !matches!(existing.status, AppStatus::Failed(_)) {
                return Err(AppError::AlreadyInstalled(m.id.to_string()));
            }
        }
        // fetch + verify everything and load it before any state is recorded: a bad app leaves nothing behind
        let active = self.activate(app_ref, None).await?;
        let record = InstalledApp {
            id: m.id.clone(),
            source_url: fetched.url.clone(),
            version: m.version.clone(),
            enabled: true,
            installed_at_ms: self.p.clock.now_unix_ms(),
            ref_sha256: fetched.sha256.clone(),
        };
        if let Err(e) = self.p.installed.save(&record).await {
            self.deactivate(&m.id, active).await;
            return Err(e.into());
        }
        let (name, display) = (active.name.clone(), active.display.clone());
        self.apps.lock().insert(
            m.id.clone(),
            AppEntry { record, name, display, status: AppStatus::Running, active: Some(active) },
        );
        self.p.events.emit(ServerEvent::AppInstalled(m.id.clone())).await;
        Ok(m.id.clone())
    }

    pub async fn uninstall(&self, app: &AppId, purge_data: bool) -> Result<(), AppError> {
        let entry = self.apps.lock().remove(app).ok_or_else(|| AppError::NotInstalled(app.to_string()))?;
        if let Some(active) = entry.active {
            self.deactivate(app, active).await;
        }
        self.p.installed.remove(app).await?;
        if purge_data {
            self.purge_data(app).await?;
        }
        self.p.events.emit(ServerEvent::AppUninstalled(app.clone())).await;
        Ok(())
    }

    // ---- start-up -----------------------------------------------------------------------------------

    /// Load every app the system database remembers. A disabled app stays unloaded; one that cannot load
    /// is marked failed (and announced) while the rest start normally.
    pub async fn restore_installed(&self) -> Result<Vec<AppInfo>, AppError> {
        for mut record in self.p.installed.list().await? {
            let id = record.id.clone();
            if self.apps.lock().contains_key(&id) {
                continue;
            }
            let (status, active, name, display) = if record.enabled {
                match self.load_from_record(&record, None).await {
                    Ok((active, approval)) => {
                        if approval.apply(&mut record) {
                            if let Err(e) = self.p.installed.save(&record).await {
                                tracing::warn!(app = %id, error = %e, "could not record the reloaded app ref");
                            }
                        }
                        let (name, display) = (active.name.clone(), active.display.clone());
                        (AppStatus::Running, Some(active), name, display)
                    }
                    Err(e) => {
                        tracing::warn!(app = %id, error = %e, "installed app failed to load");
                        let (name, display) = self.package_display(&record).await;
                        (AppStatus::Failed(e.to_string()), None, name, display)
                    }
                }
            } else {
                let (name, display) = self.package_display(&record).await;
                (AppStatus::Disabled, None, name, display)
            };
            if let AppStatus::Failed(message) = &status {
                self.p
                    .events
                    .emit(ServerEvent::AppFailed { app: id.clone(), message: message.clone() })
                    .await;
            }
            self.apps.lock().insert(id, AppEntry { record, name, display, status, active });
        }
        Ok(self.apps())
    }

    /// Make sure every one of these app-ref URLs is installed: install the missing ones, retry the failed ones, and
    /// update an app installed from another URL to this one (the config is the deployer's approval). A URL of an
    /// older version than the installed one is skipped. A failure is logged and skipped so one broken URL cannot
    /// keep the host from starting.
    pub async fn ensure_installed(&self, urls: &[String]) {
        for url in urls {
            let known = self
                .apps
                .lock()
                .iter()
                .find(|(_, e)| e.record.source_url == *url)
                .map(|(id, e)| (id.clone(), e.status.clone()));
            let outcome = match known {
                Some((id, AppStatus::Failed(_))) => self.reload(&id).await.map(|()| id),
                Some(_) => continue,
                None => self.install_or_update(url).await,
            };
            match outcome {
                Ok(app) => tracing::info!(%app, %url, "app ready"),
                Err(AppError::Domain(e @ DomainError::OlderVersion { .. })) => {
                    tracing::info!(%url, reason = %e, "not installed: a newer version is installed already");
                }
                Err(e) => tracing::warn!(%url, error = %e, "could not install app from registry"),
            }
        }
    }

    /// An app-ref URL no install came from: the app it serves is installed, or updated when it is installed from
    /// another URL.
    async fn install_or_update(&self, url: &str) -> Result<AppId, AppError> {
        let fetched = self.fetch_app_ref(url).await?;
        let id = fetched.app_ref.manifest.id.clone();
        if self.is_installed(&id) {
            self.update_to(&id, fetched).await.map(|()| id)
        } else {
            self.install(fetched).await
        }
    }

    // ---- enable / disable / delete data / reload ------------------------------------------------------

    /// Hide the app from agents and unload its VM. Its data is kept.
    pub async fn disable(&self, app: &AppId) -> Result<(), AppError> {
        let active = {
            let mut apps = self.apps.lock();
            let entry = apps.get_mut(app).ok_or_else(|| AppError::NotInstalled(app.to_string()))?;
            if entry.status == AppStatus::Disabled {
                return Ok(());
            }
            entry.status = AppStatus::Disabled;
            entry.record.enabled = false;
            entry.active.take()
        };
        if let Some(active) = active {
            self.deactivate(app, active).await;
        }
        self.p.installed.set_enabled(app, false).await?;
        self.p.events.emit(ServerEvent::AppDisabled(app.clone())).await;
        Ok(())
    }

    /// Load a disabled (or failed) app again from where it was installed.
    pub async fn enable(&self, app: &AppId) -> Result<(), AppError> {
        let record = {
            let apps = self.apps.lock();
            let entry = apps.get(app).ok_or_else(|| AppError::NotInstalled(app.to_string()))?;
            if entry.status == AppStatus::Running {
                return Ok(());
            }
            entry.record.clone()
        };
        match self.load_from_record(&record, None).await {
            Ok((active, approval)) => {
                self.p.installed.set_enabled(app, true).await?;
                self.remember(app, approval).await;
                if let Some(entry) = self.apps.lock().get_mut(app) {
                    entry.name.clone_from(&active.name);
                    entry.display = active.display.clone();
                    entry.active = Some(active);
                    entry.status = AppStatus::Running;
                    entry.record.enabled = true;
                }
                self.p.events.emit(ServerEvent::AppEnabled(app.clone())).await;
                Ok(())
            }
            Err(e) => {
                self.fail(app, &e).await;
                Err(e)
            }
        }
    }

    /// The app's database and its managed files. Removing the files is best effort, as removing the database is
    /// (the SQLite adapter ignores what it cannot delete): a failure is logged and the uninstall or "delete data"
    /// still finishes its state changes and events, rather than stopping half way with the app gone or without a VM.
    async fn purge_data(&self, app: &AppId) -> Result<(), AppError> {
        self.p.data.purge(app).await?;
        if let Err(e) = self.p.files.purge(app).await {
            tracing::warn!(%app, error = %e, "removing the app's files failed: what could not be removed stays on disk");
        }
        Ok(())
    }

    /// Erase the app's data. A running app is reloaded on an empty database (its migrations run again).
    pub async fn delete_data(&self, app: &AppId) -> Result<(), AppError> {
        let (was_running, record, active) = {
            let mut apps = self.apps.lock();
            let entry = apps.get_mut(app).ok_or_else(|| AppError::NotInstalled(app.to_string()))?;
            (entry.status == AppStatus::Running, entry.record.clone(), entry.active.take())
        };
        if let Some(active) = active {
            self.deactivate(app, active).await;
        }
        self.purge_data(app).await?;
        if !was_running {
            return Ok(());
        }
        match self.load_from_record(&record, None).await {
            Ok((active, approval)) => {
                self.remember(app, approval).await;
                if let Some(entry) = self.apps.lock().get_mut(app) {
                    entry.active = Some(active);
                }
                Ok(())
            }
            Err(e) => {
                self.fail(app, &e).await;
                Err(e)
            }
        }
    }

    /// Dev hot reload: rebuild the app from its source, keeping its database. If the new code does not
    /// load, the running version keeps serving and the error is returned.
    pub async fn reload(&self, app: &AppId) -> Result<(), AppError> {
        let from = self.reloadable(app)?;
        let loaded = self.load_from_record(&from.record, from.data).await;
        self.take_over(app, loaded, from.running).await
    }

    /// Update an installed app to the app ref at `app_ref_url`: the same app (its id) at its version or a newer one,
    /// loaded on the app's own database so the new version's migrations run. Only once it loaded does it take over
    /// from the running version, as a reload does, and the install record follows it to the new URL. If it does not
    /// fetch, verify or load, the running version keeps serving, nothing is recorded, and the error is returned (a
    /// migration of the new version that ran before its load failed stays: the database cannot step back).
    pub async fn update(&self, app: &AppId, app_ref_url: &str) -> Result<(), AppError> {
        let fetched = self.fetch_app_ref(app_ref_url).await?;
        self.update_to(app, fetched).await
    }

    /// Update to what [`AppService::preview`] showed: the app ref at `app_ref_url` must still have the `sha256` the
    /// preview reported, else nothing changes (a new version may ask for more, and the person approved that one).
    pub async fn update_previewed(
        &self,
        app: &AppId,
        app_ref_url: &str,
        sha256: &str,
    ) -> Result<(), AppError> {
        let fetched = self.fetch_app_ref(app_ref_url).await?.pinned(sha256)?;
        self.update_to(app, fetched).await
    }

    async fn update_to(&self, app: &AppId, fetched: FetchedRef) -> Result<(), AppError> {
        let from = self.reloadable(app)?;
        check_update(&from.record, &fetched.app_ref.manifest)?;
        let loaded = self.load(&fetched, from.data).await;
        self.take_over(app, loaded, from.running).await?;
        // its frames load the new page, and the shell reads its listing again
        self.p.events.emit(ServerEvent::AppUpdated(app.clone())).await;
        Ok(())
    }

    /// What a reload or an update starts from. A disabled app is enabled first.
    fn reloadable(&self, app: &AppId) -> Result<Reloadable, AppError> {
        let apps = self.apps.lock();
        let entry = apps.get(app).ok_or_else(|| AppError::NotInstalled(app.to_string()))?;
        if entry.status == AppStatus::Disabled {
            return Err(AppError::NotRunning { app: app.to_string(), state: entry.status.describe() });
        }
        Ok(Reloadable {
            record: entry.record.clone(),
            data: entry.active.as_ref().map(|a| a.data.clone()),
            running: entry.status == AppStatus::Running,
        })
    }

    /// A new load of a running (or failed) app takes over from the one it replaces: the record keeps what loaded and
    /// the app serves it, its tools already published. A load that failed leaves a running app serving as it was, and
    /// marks one that was not running failed.
    async fn take_over(
        &self,
        app: &AppId,
        loaded: Result<(Active, Approval), AppError>,
        running: bool,
    ) -> Result<(), AppError> {
        match loaded {
            Ok((active, approval)) => {
                self.remember(app, approval).await;
                let mut apps = self.apps.lock();
                if let Some(entry) = apps.get_mut(app) {
                    entry.name.clone_from(&active.name);
                    entry.display = active.display.clone();
                    entry.active = Some(active);
                    entry.status = AppStatus::Running;
                }
                Ok(())
            }
            Err(e) => {
                if !running {
                    self.fail(app, &e).await;
                }
                Err(e)
            }
        }
    }

    // ---- running apps -------------------------------------------------------------------------------

    /// MCP `tools/call`: authorize the calling agent, then ask the app's handler of that tool on the bus as that agent.
    pub async fn call_tool(
        &self,
        caller: &AgentIdentity,
        name: &QualifiedToolName,
        args: Value,
    ) -> Result<Value, AppError> {
        caller.authorize_tool_call(name)?;
        self.require_running(name.app())?;
        self.call_bus_tool(Actor::from(caller), name, args).await
    }

    /// An agent's call of a tool is a request on the bus, as a page's or an app's is; read-only when the contract says
    /// the method changes nothing (`x-readOnly`).
    async fn call_bus_tool(
        &self,
        caller: Actor,
        name: &QualifiedToolName,
        args: Value,
    ) -> Result<Value, AppError> {
        let read_only = self.tool_is_read_only(name).unwrap_or(false);
        let Some(method) = self.with_active(name.app(), |a| a.methods.get(name.tool()).cloned())? else {
            return Err(PortError::NotFound(format!("tool `{name}`")).into());
        };
        self.request_with(caller, name.app(), &method, args, read_only, None).await
    }

    /// An app page's `rpc(method, args)`: run the app's handler of that name in the app's VM. The call is
    /// made by `caller`, the person signed in on the device whose page sent it (the shell sends it from the
    /// app's frame, naming the app that frame belongs to), so it may write; an app that is not running
    /// answers with an error. `trace` is the page's trace the call joins: its trace id and the id of the
    /// page's span (its `traceparent`).
    pub async fn call_handler(
        &self,
        caller: Actor,
        app: &AppId,
        method: &str,
        args: Value,
        trace: Option<(String, String)>,
    ) -> Result<Value, AppError> {
        self.request_with(caller, app, method, args, false, trace).await
    }

    /// Give the bus the handlers the open pages register. Once: a second call is ignored.
    pub fn bind_pages(&self, pages: std::sync::Weak<dyn PageHandlers>) {
        let _ = self.pages.set(pages);
    }

    /// The bus's request: `caller` asks `app` for `method`. It reaches every handler registered for it, the app's
    /// backend's and its open pages', and the first answer wins: the others are dropped, which cancels them. With
    /// none registered anywhere it is JSON-RPC's method not found.
    pub async fn request(
        &self,
        caller: Actor,
        app: &AppId,
        method: &str,
        args: Value,
    ) -> Result<Value, AppError> {
        self.request_with(caller, app, method, args, false, None).await
    }

    /// The bus's request, read-only when `read_only` (an agent's call of a handler that described itself so): the
    /// backend's handler then runs with every write refused. A page's handler is the page's own code.
    ///
    /// Every request is one span, `app.call <method>`, whoever makes it: the person from a page, an agent through
    /// a tool (over MCP, or one an app runs it for), or another app. It records who (`actor.kind`, `actor.id`,
    /// `actor.name`), so what an app does is attributed in Telemetry without the app saying so; it joins `trace`
    /// (a trace id and a parent span id) when the caller started one, else the span it is made in. A call the host
    /// refuses (the app is not installed or not running) is logged here too, at [`refusal_level`]: an app's own
    /// failures are logged by its runtime, where they happen.
    async fn request_with(
        &self,
        caller: Actor,
        app: &AppId,
        method: &str,
        args: Value,
        read_only: bool,
        trace: Option<(String, String)>,
    ) -> Result<Value, AppError> {
        let (trace_id, parent) = trace.unwrap_or_default();
        let kind = caller.kind;
        let span = tracing::info_span!(
            "app.call",
            "otel.name" = format!("app.call {method}").as_str(),
            app = %app,
            method = %method,
            "actor.kind" = caller.kind.as_str(),
            "actor.id" = %caller.id,
            "actor.name" = %caller.name,
            trace_id = trace_id.as_str(),
            parent_span_id = parent.as_str(),
            outcome = tracing::field::Empty,
            error = tracing::field::Empty,
        );
        let out = self.serve_request(caller, app, method, args, read_only).instrument(span.clone()).await;
        match &out {
            Ok(_) => span.record("outcome", "ok"),
            Err(e) => {
                let error = match e {
                    AppError::Port(PortError::Rejected(message) | PortError::Rpc { message, .. }) => {
                        message.clone()
                    }
                    other => other.to_string(),
                };
                if !matches!(e, AppError::Port(_)) {
                    span.in_scope(|| {
                        if refusal_level(kind, e) == tracing::Level::DEBUG {
                            tracing::debug!(%app, %error, "{method} was refused");
                        } else {
                            tracing::warn!(%app, %error, "{method} was refused");
                        }
                    });
                }
                span.record("outcome", "error").record("error", error.as_str())
            }
        };
        out
    }

    /// The request of [`AppService::request_with`], inside its span.
    async fn serve_request(
        &self,
        caller: Actor,
        app: &AppId,
        method: &str,
        args: Value,
        read_only: bool,
    ) -> Result<Value, AppError> {
        self.require_running(app)?;
        if method.starts_with('_') && caller.kind == vos_domain::ActorKind::App && caller.id != app.as_str() {
            // the Python model: another app's private method is reachable, and discouraged; the log says who did it
            tracing::warn!(from = %caller.id, to = %app, %method, "an app called another app's private method");
        }
        let _slot = self.with_active(app, |a| a.calls.take())?.ok_or_else(|| {
            PortError::Rpc {
                code: codes::BUSY,
                message: format!(
                    "`{app}` already has {MAX_CALLS_PER_APP} calls running: let one finish, or end one, before sending another"
                ),
                data: None,
            }
        })?;
        // the contract: a request it does not declare reaches no handler, and params it refuses reach none either
        let contract = self.with_active(app, |a| a.contract.clone())?;
        if let Some(contract) = &contract {
            if contract.request(method).is_none() {
                return Err(PortError::Rpc {
                    code: -32601,
                    message: format!("Method not found: {method}"),
                    data: None,
                }
                .into());
            }
            if let Err(problem) = contract.check_params(method, &args) {
                return Err(PortError::Rpc {
                    code: -32602,
                    message: format!("Invalid params: {problem}"),
                    data: None,
                }
                .into());
            }
        }
        let ctx = CallContext { actor: caller, now_ms: self.p.clock.now_unix_ms() };
        let backend = self.p.runtime.has_handler(app, method);
        let pages = self.pages.get().and_then(std::sync::Weak::upgrade).filter(|p| p.handles(app, method));
        let answer = match (backend, pages) {
            (false, None) => Err(PortError::Rpc {
                code: -32601,
                message: format!("Method not found: {}", method.chars().take(128).collect::<String>()),
                data: None,
            }),
            (true, None) => self.backend_call(app, method, args, ctx, read_only).await,
            (false, Some(pages)) => pages.request(app, method, args).await,
            // both serve it: the first answer wins, and dropping the other cancels it
            (true, Some(pages)) => {
                let backend = Box::pin(self.backend_call(app, method, args.clone(), ctx, read_only));
                let page = Box::pin(pages.request(app, method, args));
                match futures_util::future::select(backend, page).await {
                    futures_util::future::Either::Left((out, _))
                    | futures_util::future::Either::Right((out, _)) => out,
                }
            }
        };
        let answer = answer?;
        if let Some(contract) = &contract {
            if let Err(problem) = contract.check_result(method, &answer) {
                return Err(PortError::Rpc {
                    code: -32603,
                    message: format!(
                        "Internal error: the answer to {method} does not match the contract ({problem})"
                    ),
                    data: None,
                }
                .into());
            }
        }
        Ok(answer)
    }

    async fn backend_call(
        &self,
        app: &AppId,
        method: &str,
        args: Value,
        ctx: CallContext,
        read_only: bool,
    ) -> Result<Value, PortError> {
        if read_only {
            self.p.runtime.call_handler_read_only(app, method, args, ctx).await
        } else {
            self.p.runtime.call_handler(app, method, args, ctx).await
        }
    }

    /// The bus's notification: `from`'s, from its page or its backend, to whoever listens (its pages and other apps'
    /// subscribed pages, and every listening backend). Nothing waits for a listener's answer: there is none.
    pub async fn publish(&self, from: &AppId, name: &str, params: Value) -> Result<(), AppError> {
        self.require_running(from)?;
        if let Some(contract) = self.with_active(from, |a| a.contract.clone())? {
            contract.check_notification(name, &params).map_err(|problem| PortError::Rpc {
                code: -32602,
                message: format!("Invalid notification: {problem}"),
                data: None,
            })?;
        }
        Ok(self.p.runtime.deliver_notification(from, name, params).await?)
    }

    /// The static files of a running app's page, for its frame.
    pub fn static_site(&self, app: &AppId) -> Result<Arc<StaticSite>, AppError> {
        self.with_active(app, |a| a.site.clone())
    }

    /// Whether the app is installed, in any state (a disabled or failed app still has its files).
    #[must_use]
    pub fn is_installed(&self, app: &AppId) -> bool {
        self.apps.lock().contains_key(app)
    }

    /// Whether the app's tool is read-only (its contract's `x-readOnly`); `None` when the app
    /// is not running or has no such tool.
    #[must_use]
    pub fn tool_is_read_only(&self, tool: &QualifiedToolName) -> Option<bool> {
        self.with_active(tool.app(), |a| a.tools.iter().find(|t| t.name == tool.tool()).map(|t| t.read_only))
            .ok()
            .flatten()
    }

    /// The tools the app currently publishes.
    pub fn tools(&self, app: &AppId) -> Result<Vec<ToolSpec>, AppError> {
        self.with_active(app, |a| a.tools.clone())
    }

    // ---- inspection ---------------------------------------------------------------------------------

    /// Every installed app, whatever its status, sorted by id.
    pub fn apps(&self) -> Vec<AppInfo> {
        let mut v: Vec<AppInfo> = self
            .apps
            .lock()
            .values()
            .map(|e| AppInfo {
                id: e.record.id.clone(),
                name: e.name.clone(),
                version: e.record.version.clone(),
                source_url: e.record.source_url.clone(),
                status: e.status.clone(),
                display: e.display.clone(),
            })
            .collect();
        v.sort_by(|a, b| a.id.cmp(&b.id));
        v
    }

    /// Ids of the installed apps, sorted.
    pub fn installed_apps(&self) -> Vec<AppId> {
        self.apps().into_iter().map(|a| a.id).collect()
    }

    pub fn status(&self, app: &AppId) -> Option<AppStatus> {
        self.apps.lock().get(app).map(|e| e.status.clone())
    }

    // ---- shutdown -----------------------------------------------------------------------------------

    /// Host shutdown: retract every app's tools and unload its VM (data is kept). Nothing is purged or forgotten and clients are not told the apps were uninstalled: they
    /// are coming back with the host.
    pub async fn shutdown(&self) {
        let entries: Vec<(AppId, Option<Active>)> =
            self.apps.lock().drain().map(|(id, e)| (id, e.active)).collect();
        for (app, active) in entries {
            if let Some(active) = active {
                self.deactivate(&app, active).await;
            }
        }
    }

    // ---- internals ----------------------------------------------------------------------------------

    fn require_running(&self, app: &AppId) -> Result<(), AppError> {
        match self.apps.lock().get(app) {
            None => Err(AppError::NotInstalled(app.to_string())),
            Some(e) if e.status == AppStatus::Running => Ok(()),
            Some(e) => Err(AppError::NotRunning { app: app.to_string(), state: e.status.describe() }),
        }
    }

    fn with_active<T>(&self, app: &AppId, f: impl FnOnce(&Active) -> T) -> Result<T, AppError> {
        let apps = self.apps.lock();
        let entry = apps.get(app).ok_or_else(|| AppError::NotInstalled(app.to_string()))?;
        match &entry.active {
            Some(active) => Ok(f(active)),
            None => Err(AppError::NotRunning { app: app.to_string(), state: entry.status.describe() }),
        }
    }

    async fn fail(&self, app: &AppId, error: &AppError) {
        if let Some(entry) = self.apps.lock().get_mut(app) {
            entry.status = AppStatus::Failed(error.to_string());
            entry.active = None;
        }
        self.p.events.emit(ServerEvent::AppFailed { app: app.clone(), message: error.to_string() }).await;
    }

    /// Fetch `url` and refuse a document over the domain's file size cap.
    async fn fetch_capped(&self, url: &str) -> Result<Vec<u8>, AppError> {
        let bytes = self.p.fetcher.fetch(url).await?;
        PackageBudget::default().charge(url, bytes.len())?;
        Ok(bytes)
    }

    async fn fetch_app_ref(&self, url: &str) -> Result<FetchedRef, AppError> {
        let bytes = self.fetch_capped(url).await?;
        let app_ref: AppRef = serde_json::from_slice(&bytes)
            .map_err(|e| AppError::Port(PortError::Rejected(format!("bad app ref at {url}: {e}"))))?;
        Ok(FetchedRef {
            url: url.to_owned(),
            app_ref: app_ref.resolved(url)?,
            sha256: format!("{:x}", Sha256::digest(&bytes)),
        })
    }

    /// Keep where the app ref that just loaded came from, its version and its digest in the app's install record.
    async fn remember(&self, app: &AppId, approval: Approval) {
        let updated = {
            let mut apps = self.apps.lock();
            apps.get_mut(app).and_then(|e| approval.apply(&mut e.record).then(|| e.record.clone()))
        };
        if let Some(record) = updated {
            if let Err(e) = self.p.installed.save(&record).await {
                tracing::warn!(%app, error = %e, "could not record the reloaded app ref");
            }
        }
    }

    /// The name and presentation of an app that is not running, from its package manifest (best effort: an
    /// unreachable source leaves the defaults).
    async fn package_display(&self, record: &InstalledApp) -> (String, Display) {
        match self.fetch_app_ref(&record.source_url).await {
            Ok(f) => (f.app_ref.manifest.name.clone(), Display::of(&f.app_ref.manifest)),
            Err(_) => (record.id.to_string(), Display::default()),
        }
    }

    // ---- preview and catalog --------------------------------------------------------------------------

    /// What an app ref is, without installing it or running anything: its manifest, where it comes from and
    /// whether this host already has the app. Nothing but the app ref itself is fetched.
    pub async fn preview(&self, app_ref_url: &str) -> Result<AppPreview, AppError> {
        let fetched = self.fetch_app_ref(app_ref_url).await?;
        fetched.app_ref.manifest.validate()?;
        Ok(self.preview_of(&fetched))
    }

    fn preview_of(&self, fetched: &FetchedRef) -> AppPreview {
        let m = &fetched.app_ref.manifest;
        let installed = self
            .apps
            .lock()
            .get(&m.id)
            .map(|e| InstalledInfo { version: e.record.version.clone(), state: e.status.to_wire() });
        let update = installed
            .as_ref()
            .is_some_and(|i| version_order(&m.version, &i.version) == Some(VersionOrder::Greater));
        let mut origins = m.ui.csp.resource_domains.clone();
        origins.sort();
        origins.dedup();
        AppPreview {
            url: fetched.url.clone(),
            sha256: fetched.sha256.clone(),
            id: m.id.to_string(),
            name: m.name.clone(),
            version: m.version.clone(),
            icon: m.icon.clone(),
            tint: m.tint.clone(),
            description: m.description.clone(),
            source: source_label(&fetched.url),
            installed,
            update,
            permissions: m.ui.permissions.features().into_iter().map(str::to_owned).collect(),
            origins,
        }
    }

    /// Everything the configured registries offer. A registry (or one of its apps) that cannot be read is
    /// reported in `errors` and skipped: the rest still list.
    pub async fn catalog(&self) -> Catalog {
        let mut catalog = Catalog { apps: vec![], errors: vec![] };
        let mut urls = Vec::new();
        for registry in &self.p.registries {
            match self.registry_entries(registry).await {
                Ok(found) => urls.extend(found),
                Err(e) => catalog.errors.push(format!("{registry}: {e}")),
            }
        }
        for url in urls {
            match self.fetch_app_ref(&url).await {
                Ok(fetched) if fetched.app_ref.manifest.validate().is_ok() => {
                    let offered = self.preview_of(&fetched);
                    match catalog.apps.iter_mut().find(|a| a.id == offered.id) {
                        None => catalog.apps.push(offered),
                        // an app listed at several versions is offered at the highest
                        Some(listed)
                            if version_order(&offered.version, &listed.version)
                                == Some(VersionOrder::Greater) =>
                        {
                            *listed = offered;
                        }
                        Some(_) => {}
                    }
                }
                Ok(fetched) => {
                    catalog
                        .errors
                        .push(format!("{url}: {} needs a newer host", fetched.app_ref.manifest.name));
                }
                Err(e) => catalog.errors.push(format!("{url}: {e}")),
            }
        }
        catalog
    }

    /// The app-ref URLs a registry URL stands for: the apps of a registry file, or the URL itself when it is
    /// an app ref.
    async fn registry_entries(&self, url: &str) -> Result<Vec<String>, AppError> {
        let bytes = self.fetch_capped(url).await?;
        if let Ok(registry) = serde_json::from_slice::<Registry>(&bytes) {
            return Ok(registry.apps.iter().map(|a| resolve_url(url, a)).collect());
        }
        if serde_json::from_slice::<AppRef>(&bytes).is_ok() {
            return Ok(vec![url.to_owned()]);
        }
        Err(PortError::Rejected("not a registry file or an app ref".into()).into())
    }

    /// Load an installed app again from where it was installed. What the source serves now must still be
    /// that app; the returned approval is what the record keeps of this load.
    async fn load_from_record(
        &self,
        record: &InstalledApp,
        reuse: Option<Arc<dyn AppData>>,
    ) -> Result<(Active, Approval), AppError> {
        let fetched = self.fetch_app_ref(&record.source_url).await?;
        check_against_record(record, &fetched.app_ref.manifest)?;
        self.load(&fetched, reuse).await
    }

    /// Load a fetched app ref (on `reuse`, the database of the load it replaces, when there is one); the approval is
    /// what the record keeps of this load.
    async fn load(
        &self,
        fetched: &FetchedRef,
        reuse: Option<Arc<dyn AppData>>,
    ) -> Result<(Active, Approval), AppError> {
        let active = self.activate(&fetched.app_ref, reuse).await?;
        Ok((active, Approval::of(fetched)))
    }

    /// Fetch and verify the package (the backend, the page's files, the migrations), open the database, run the
    /// backend and publish its tools. Nothing is left behind on failure.
    async fn activate(&self, app_ref: &AppRef, reuse: Option<Arc<dyn AppData>>) -> Result<Active, AppError> {
        let m = &app_ref.manifest;
        m.validate()?;
        let mut budget = PackageBudget::default();
        let mut package = AppPackage { entry: m.main.clone(), ..AppPackage::default() };
        // an app's backend is built into ONE Luau file: the entry is the only source the runtime is handed
        package.files.insert(m.main.clone(), self.fetch_verified(app_ref, &m.main, &mut budget).await?);
        // an app's page is its built static files, verified like the rest and kept for the frame to load
        let ui = &m.ui;
        let mut files = HashMap::new();
        for file in &app_ref.files {
            let Some(inside) = ui.under_root(&file.path) else { continue };
            let bytes = self.fetch_verified(app_ref, &file.path, &mut budget).await?;
            let sha256 = format!("{:x}", Sha256::digest(&bytes));
            files.insert(inside.to_owned(), StaticFile { bytes: bytes.into(), sha256 });
        }
        if !files.contains_key(&ui.entry) {
            return Err(DomainError::InvalidManifest(format!(
                "ui.entry `{}` is not among the app ref's files under `{}`",
                ui.entry, ui.root
            ))
            .into());
        }
        let site = Arc::new(StaticSite {
            files,
            entry: ui.entry.clone(),
            csp: ui.csp.clone(),
            permissions: ui.permissions.clone(),
        });
        // the contract the bus holds the app to
        let contract = match &m.contract {
            Some(path) => {
                let source = self.fetch_verified(app_ref, path, &mut budget).await?;
                let parsed = crate::contract::AppContract::parse(&source)
                    .map_err(|e| DomainError::InvalidManifest(format!("{path}: {e}")))?;
                Some(Arc::new(parsed))
            }
            None => None,
        };
        let mut migrations = Vec::new();
        for spec in &m.migrations {
            let sql = String::from_utf8(self.fetch_verified(app_ref, &spec.file, &mut budget).await?)
                .map_err(|_| PortError::Rejected(format!("{} is not UTF-8", spec.file)))?;
            migrations.push(SqlMigration { version: spec.version, name: spec.name.clone(), sql });
        }

        // the database the running load has, or the app's own opened; either way the package's migrations are applied
        // (they are recorded, so what ran already does not run again): a new version's run before it loads
        let data = match reuse {
            Some(d) => {
                d.migrate(migrations).await?;
                d
            }
            None => self.p.data.open(&m.id, migrations).await?,
        };
        // a failed load leaves the data in place (it is the user's) and the previous VM, if any, untouched
        self.p.runtime.load(&m.id, package, data.clone()).await?;
        // its tools: the public handlers on the bus (its backend's, and any open page's)
        let (tools, methods) = tools_of(self.bus_tools(&m.id, contract.as_deref()));
        if let Err(e) = self.p.tools.publish(&m.id, tools.clone()).await {
            self.p.runtime.unload(&m.id).await.ok();
            return Err(e.into());
        }
        Ok(Active {
            calls: CallSlots::default(),
            data,
            name: m.name.clone(),
            display: Display::of(m),
            tools,
            methods,
            contract,
            site,
        })
    }

    /// Retract tools, stop serving and unload the VM. Failures are logged, not raised: teardown must finish.
    async fn deactivate(&self, app: &AppId, active: Active) {
        if let Err(e) = self.p.tools.retract(app).await {
            tracing::warn!(%app, error = %e, "retracting tools failed");
        }
        drop(active);
        if let Err(e) = self.p.runtime.unload(app).await {
            tracing::warn!(%app, error = %e, "unloading app failed");
        }
    }

    async fn fetch_verified(
        &self,
        app_ref: &AppRef,
        path: &str,
        budget: &mut PackageBudget,
    ) -> Result<Vec<u8>, AppError> {
        let url = &app_ref.file(path)?.url;
        let bytes = self.p.fetcher.fetch(url).await?;
        budget.charge(path, bytes.len())?;
        app_ref.verify(path, &bytes)?;
        Ok(bytes)
    }
}

#[async_trait::async_trait]
impl AppBus for AppService {
    async fn request(
        &self,
        caller: Actor,
        app: &AppId,
        method: &str,
        params: Value,
    ) -> Result<Value, PortError> {
        AppService::request(self, caller, app, method, params).await.map_err(port_error)
    }

    async fn publish(&self, from: &AppId, name: &str, params: Value) -> Result<(), PortError> {
        AppService::publish(self, from, name, params).await.map_err(port_error)
    }

    async fn handlers_changed(&self, app: &AppId) {
        AppService::handlers_changed(self, app).await;
    }
}

/// How loudly a request the host refused is logged. Another app asking an app that is not installed or not running
/// is a debug line: apps probe for optional apps (Agents asks Keychain and Skills) and handle the refusal, and the
/// call's span still says what happened. Anything else, and the same refusal to a person's page or an agent, is a
/// warning: expected, and outside the caller's control.
pub(crate) fn refusal_level(caller: vos_domain::ActorKind, error: &AppError) -> tracing::Level {
    match (caller, error) {
        (vos_domain::ActorKind::App, AppError::NotInstalled(_) | AppError::NotRunning { .. }) => {
            tracing::Level::DEBUG
        }
        _ => tracing::Level::WARN,
    }
}

/// An application error as a port's: a port error stays itself, anything else is a refusal with its message.
fn port_error(e: AppError) -> PortError {
    match e {
        AppError::Port(e) => e,
        AppError::NotInstalled(_) => PortError::NotFound(e.to_string()),
        other => PortError::Rejected(other.to_string()),
    }
}

#[async_trait::async_trait]
impl AppTools for AppService {
    fn all(&self) -> Vec<(QualifiedToolName, ToolSpec)> {
        let apps = self.apps.lock();
        let mut tools: Vec<(QualifiedToolName, ToolSpec)> = apps
            .iter()
            .filter(|(_, entry)| entry.status == AppStatus::Running)
            .filter_map(|(app, entry)| entry.active.as_ref().map(|active| (app, active)))
            .flat_map(|(app, active)| {
                active.tools.iter().filter_map(|tool| {
                    Some((QualifiedToolName::new(app.clone(), &tool.name).ok()?, tool.clone()))
                })
            })
            .collect();
        tools.sort_by_key(|(name, _)| name.to_string());
        tools
    }

    async fn call(&self, caller: Actor, name: &QualifiedToolName, args: Value) -> Result<Value, PortError> {
        let run = async {
            self.require_running(name.app())?;
            self.call_bus_tool(caller, name, args).await
        };
        run.await.map_err(|e| match e {
            AppError::Port(e) => e,
            other => PortError::Rejected(other.to_string()),
        })
    }
}
