//! Deploying and rolling back: the operations the control API, MCP and the source catalog share. They answer in
//! domain terms ([`DeployError`]); the callers map those to their own transport.

use crate::{Runtime, short};
use neocloud_domain::{
    apis,
    bundle::{Bundle, check_app},
};
use neocloud_store::GrantChange;
use serde::Deserialize;
use serde_json::{Value, json};
use std::fmt;

/// Who may be recorded as granting a module through the control API (`install` and `migration` are the platform's).
pub const GRANTORS: &[&str] = &["console", "cli", "dev", "mcp"];

#[derive(Deserialize)]
pub struct DeployBody {
    #[serde(default)]
    pub label: Option<String>,
    /// Modules to grant the app with this deploy, besides what it has (each must be one `NeoCloud` offers).
    #[serde(default)]
    pub grant: Vec<String>,
    /// Grant every module the bundle declares in `apis`.
    #[serde(default)]
    pub grant_declared: bool,
    /// Who is granting, as the app's grants record it: `console` (the default), `cli`, `dev` or `mcp`.
    #[serde(default)]
    pub granted_by: Option<String>,
    #[serde(flatten)]
    pub bundle: Bundle,
}

impl DeployBody {
    /// The deployment of an app's settings (`AppFiles::body`: `neocloud.json`'s keys and its `files`) under `label`: what a
    /// directory, an archive, a bundle file and a release all become.
    pub fn from_settings(mut settings: serde_json::Map<String, Value>, label: &str) -> serde_json::Result<Self> {
        settings.insert("label".to_owned(), json!(label));
        serde_json::from_value(Value::Object(settings))
    }

    /// The modules this deploy grants: `grant`, and the declared ones with `grant_declared`.
    fn granting(&self) -> Result<(Vec<String>, &str), DeployError> {
        apis::check_offered(&self.grant).map_err(|e| DeployError::Invalid(format!("grant: {e}")))?;
        let by = self.granted_by.as_deref().unwrap_or("console");
        if !GRANTORS.contains(&by) {
            return Err(DeployError::Invalid("granted_by: use console, cli, dev or mcp".to_owned()));
        }
        let mut modules = self.grant.clone();
        if self.grant_declared {
            modules.extend(self.bundle.apis.iter().cloned());
        }
        Ok((modules, by))
    }
}

/// The reason a grant of `modules` can't be made on this node: a native module (the operator's, installed where the
/// node's `LUA_CPATH` names) that isn't installed here. `None` when they all can.
pub fn missing_native(runtime: &Runtime, modules: &[String]) -> Option<String> {
    let missing = runtime.platform().native.missing(modules);
    (!missing.is_empty()).then(|| {
        let names = missing.iter().map(|m| format!("`{m}`")).collect::<Vec<_>>().join(", ");
        format!("native module {names} isn't installed on this node: the operator installs native modules where the node's LUA_CPATH names")
    })
}

/// Why a deploy didn't happen.
#[derive(Debug)]
pub enum DeployError {
    /// The request is wrong (a bad name, an invalid bundle, bindings that can't resolve): say what to change.
    Invalid(String),
    /// The platform failed (the store); nothing the caller sent was at fault.
    Internal(anyhow::Error),
}

impl fmt::Display for DeployError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(message) => f.write_str(message),
            Self::Internal(error) => write!(f, "{error:#}"),
        }
    }
}

/// Refuse a bundle whose bindings can't resolve (the owner isn't deployed, has no such resource, or doesn't share it).
pub async fn check_bindings(runtime: &Runtime, app: &str, bundle: &Bundle) -> Result<(), DeployError> {
    let table = neocloud_store::resolve_bindings(runtime.store(), app, bundle).await.map_err(DeployError::Internal)?;
    neocloud_domain::bindings::refusal(&table, bundle).map_or(Ok(()), |reason| Err(DeployError::Invalid(reason)))
}

/// A direct deploy (the control API, MCP, the command line): validate and store a bundle, make it active and announce
/// it. The bundle's `apis` are a request: the deploy goes live with the app's grants, plus what `grant` and
/// `grant_declared` add. What it declares and isn't granted comes back as `pending`. Shared with MCP.
pub async fn deploy_bundle(runtime: &Runtime, app: &str, body: DeployBody) -> Result<Value, DeployError> {
    let (modules, by) = body.granting()?;
    if let Some(reason) = missing_native(runtime, &modules) {
        return Err(DeployError::Invalid(format!("grant: {reason}")));
    }
    let by = by.to_owned();
    deploy_with(runtime, app, body, &GrantChange::Add { modules: &modules, by: &by }).await
}

/// Validate and store a bundle, make it active and announce it, changing the app's grants in the same step as
/// `grants` says. The answer lists the modules the app is granted and those its bundle declares beyond them.
pub async fn deploy_with(runtime: &Runtime, app: &str, body: DeployBody, grants: &GrantChange<'_>) -> Result<Value, DeployError> {
    check_app(app).map_err(|message| DeployError::Invalid(message.to_owned()))?;
    body.bundle.validate().map_err(DeployError::Invalid)?;
    check_bindings(runtime, app, &body.bundle).await?;
    let label = body.label.unwrap_or_else(|| "deploy".to_owned());
    let revision = runtime.store().deploy(app, &label, &body.bundle, grants).await.map_err(DeployError::Internal)?;
    runtime.event(app, &revision, "info", format!("deployed {} ({label})", short(&revision)));
    let granted = runtime.store().granted_modules(app).await.map_err(DeployError::Internal)?;
    let pending = apis::exceeding(&body.bundle.apis, &granted);
    if !pending.is_empty() {
        runtime.event(app, &revision, "warn", format!("{} declared but not granted: {}", short(&revision), pending.join(", ")));
    }
    let preview = format!("http://{revision}.{app}.{}/", runtime.settings().app_domain);
    Ok(json!({ "app": app, "revision": revision, "label": label, "preview": preview, "granted": granted, "pending": pending }))
}

/// What asking for a rollback came to.
pub enum Rollback {
    /// The revision is live again.
    Done,
    /// The revision needs modules the app is no longer granted: it waits for a person to accept it, and the live
    /// revision keeps serving.
    Held(Vec<String>),
    /// The app has no such revision.
    Unknown,
}

/// Make an earlier revision active again, and say so in the app's log. A revision that needs modules the app has lost
/// (declared in its `apis` or required by its code) is held unless `accept` is true, which grants them (as `by`) and
/// rolls back. Shared with MCP.
pub async fn rollback_revision(runtime: &Runtime, app: &str, revision: &str, accept: bool, by: &str) -> anyhow::Result<Rollback> {
    let store = runtime.store();
    let Some(bundle) = store.bundle(app, revision).await? else { return Ok(Rollback::Unknown) };
    let mut needed = apis::required_by(&bundle.files);
    needed.extend(bundle.apis.iter().cloned());
    let needed: Vec<String> = needed.into_iter().collect();
    let extra = apis::exceeding(&needed, &store.granted_modules(app).await?);
    if !extra.is_empty() && !accept {
        store.hold_rollback(app, revision, &extra).await?;
        runtime.event(app, revision, "warn", format!("rollback to {} needs modules the app isn't granted ({}): it waits for approval", short(revision), extra.join(", ")));
        return Ok(Rollback::Held(extra));
    }
    let change = if extra.is_empty() { GrantChange::Keep } else { GrantChange::Add { modules: &extra, by } };
    if !store.rollback(app, revision, &change).await? {
        return Ok(Rollback::Unknown);
    }
    let granted = if extra.is_empty() { String::new() } else { format!(", granting {}", extra.join(", ")) };
    runtime.event(app, revision, "info", format!("{by} rolled back to {}{granted}", short(revision)));
    Ok(Rollback::Done)
}
