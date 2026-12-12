//! Deploying and rolling back: the operations the control API, MCP and the source catalog share. They answer in
//! domain terms ([`DeployError`]); the callers map those to their own transport.

use crate::{Runtime, short};
use neocloud_domain::{
    apis, app,
    bundle::{Bundle, check_app},
};
use neocloud_store::GrantChange;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fmt;

/// Who may be recorded as granting a module through the control API (`install`, accepting a release, is the platform's).
pub const GRANTORS: &[&str] = &["console", "cli", "dev", "mcp"];

/// Who is recorded as granting: `console` unless the caller names another of [`GRANTORS`].
pub fn grantor(by: Option<&str>) -> Result<&str, String> {
    let by = by.unwrap_or("console");
    if GRANTORS.contains(&by) {
        Ok(by)
    } else {
        Err("use console, cli, dev or mcp for who is granting".to_owned())
    }
}

#[derive(Deserialize)]
pub struct DeployBody {
    #[serde(default)]
    pub label: Option<String>,
    /// Modules to grant the app with this deploy, besides what it has (each must be one `NeoCloud` offers; a platform
    /// module may be written `@neocloud/<name>`).
    #[serde(default, deserialize_with = "neocloud_domain::apis::deserialize_canonical")]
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
    pub fn from_settings(
        mut settings: serde_json::Map<String, Value>,
        label: &str,
    ) -> serde_json::Result<Self> {
        settings.insert("label".to_owned(), json!(label));
        serde_json::from_value(Value::Object(settings))
    }

    /// The modules this deploy grants: `grant`, and the declared ones with `grant_declared`.
    fn granting(&self) -> Result<(Vec<String>, &str), DeployError> {
        apis::check_offered(&self.grant).map_err(|e| DeployError::Invalid(format!("grant: {e}")))?;
        let by = grantor(self.granted_by.as_deref())
            .map_err(|message| DeployError::Invalid(format!("granted_by: {message}")))?;
        let mut modules = self.grant.clone();
        if self.grant_declared {
            modules.extend(self.bundle.apis.iter().cloned());
        }
        Ok((modules, by))
    }
}

/// The reason a grant of `modules` can't be made on this node: a native module, which no node loads until an app
/// carries its own in its `.app.ntar` (NEOC-768). `None` when they all can.
pub fn missing_native(runtime: &Runtime, modules: &[String]) -> Option<String> {
    let missing = runtime.platform().native.missing(modules);
    (!missing.is_empty()).then(|| {
        let names = missing.iter().map(|m| format!("`{m}`")).collect::<Vec<_>>().join(", ");
        format!("native module {names} can't be granted: {}", neocloud_sandbox::native::NOT_YET)
    })
}

/// Why a deploy didn't happen.
#[derive(Debug)]
pub enum DeployError {
    /// An operation required an existing app.
    NotFound(String),
    /// The app moved away from the revision the caller prepared against.
    Conflict(String),
    /// The request is wrong (a bad name or an invalid bundle): say what to change.
    Invalid(String),
    /// The platform failed (the store); nothing the caller sent was at fault.
    Internal(anyhow::Error),
}

impl fmt::Display for DeployError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(message) | Self::NotFound(message) | Self::Conflict(message) => {
                f.write_str(message)
            }
            Self::Internal(error) => write!(f, "{error:#}"),
        }
    }
}

/// What a deploy made live: the revision, its label and preview URL, the modules the app is granted and those its bundle
/// declares beyond them. Serialized as the control API's and MCP's answer.
#[derive(Debug, Serialize)]
pub struct Deployed {
    pub app: String,
    pub revision: String,
    pub label: String,
    pub preview: String,
    pub granted: std::collections::BTreeSet<String>,
    pub pending: Vec<String>,
    /// The sha256 of the sealed `.app.ntar` this revision runs from, when it came in one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub artifact_digest: Option<String>,
}

/// A direct deploy (the control API, MCP, the command line): validate and store a bundle, make it active and announce
/// it. The bundle's `apis` are a request: the deploy goes live with the app's grants, plus what `grant` and
/// `grant_declared` add. What it declares and isn't granted comes back as `pending`. Shared with MCP.
pub async fn deploy_bundle(runtime: &Runtime, app: &str, body: DeployBody) -> Result<Deployed, DeployError> {
    let (modules, by) = body.granting()?;
    if let Some(reason) = missing_native(runtime, &modules) {
        return Err(DeployError::Invalid(format!("grant: {reason}")));
    }
    let by = by.to_owned();
    deploy_with(runtime, app, body, &GrantChange::Add { modules: &modules, by: &by }).await
}

/// Validate and store a bundle, make it active and announce it, changing the app's grants in the same step as
/// `grants` says. The answer lists the modules the app is granted and those its bundle declares beyond them.
pub async fn deploy_with(
    runtime: &Runtime,
    app: &str,
    body: DeployBody,
    grants: &GrantChange<'_>,
) -> Result<Deployed, DeployError> {
    check_app(app).map_err(|message| DeployError::Invalid(message.to_owned()))?;
    // `ntar` is the node's record of an archive it admitted: only `deploy_ntar` writes it, never a caller's JSON or manifest
    if body.bundle.ntar.is_some() {
        return Err(DeployError::Invalid(
            "ntar is the node's own record of a sealed app, not a setting: deploy the .app.ntar".to_owned(),
        ));
    }
    body.bundle.validate().map_err(DeployError::Invalid)?;
    app::check_sql_roles(app, &body.bundle).map_err(DeployError::Invalid)?;
    let label = body.label.unwrap_or_else(|| "deploy".to_owned());
    let revision =
        runtime.store().deploy(app, &label, &body.bundle, grants).await.map_err(DeployError::Internal)?;
    runtime.event(app, &revision, "info", format!("deployed {} ({label})", short(&revision)));
    let granted = runtime.store().granted_modules(app).await.map_err(DeployError::Internal)?;
    let pending = apis::exceeding(&body.bundle.apis, &granted);
    if !pending.is_empty() {
        runtime.event(
            app,
            &revision,
            "warn",
            format!("{} declared but not granted: {}", short(&revision), pending.join(", ")),
        );
    }
    // host routing names an app bare: a namespaced app's preview host is served on its namespace's listener
    let preview = format!("http://{revision}.{}.{}/", app::bare(app), runtime.settings().app_domain);
    Ok(Deployed { app: app.to_owned(), revision, label, preview, granted, pending, artifact_digest: None })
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
pub async fn rollback_revision(
    runtime: &Runtime,
    app: &str,
    revision: &str,
    accept: bool,
    by: &str,
) -> anyhow::Result<Rollback> {
    let store = runtime.store();
    let Some(bundle) = store.bundle(app, revision).await? else { return Ok(Rollback::Unknown) };
    let mut needed = apis::required_by(&bundle.files);
    needed.extend(bundle.apis.iter().cloned());
    let needed: Vec<String> = needed.into_iter().collect();
    let extra = apis::exceeding(&needed, &store.granted_modules(app).await?);
    if !extra.is_empty() && !accept {
        store.hold_rollback(app, revision, &extra).await?;
        runtime.event(
            app,
            revision,
            "warn",
            format!(
                "rollback to {} needs modules the app isn't granted ({}): it waits for approval",
                short(revision),
                extra.join(", ")
            ),
        );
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
