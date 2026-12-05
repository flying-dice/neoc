//! Adding an app to the catalog, or changing its source.

use super::{Catalog, CatalogError, Source};
use crate::{Account, Providers, SourcePort};
use neocloud_domain::{bundle::check_app, token::random_hex};
use neocloud_store::NewSource;
use serde::Deserialize;
use serde_json::Value;
use std::sync::Arc;

#[derive(Deserialize)]
pub struct AddBody {
    /// `github` or `gitlab`. Left out when changing an app: it keeps its kind.
    #[serde(default)]
    pub kind: Option<String>,
    /// A self-hosted host's URL (GitHub Enterprise, self-managed GitLab). Empty: the public host. Left out when
    /// changing an app: it keeps its host.
    #[serde(default)]
    pub url: Option<String>,
    /// The repository or project, as the host names it or as its URL.
    pub location: String,
    /// The token. Left out: keep the stored one; empty: remove it.
    #[serde(default)]
    pub token: Option<String>,
    /// The asset pattern (`*` matches anything); empty: the release's only `.tar.gz`, `.zip` or `.luau`.
    #[serde(default)]
    pub asset: Option<String>,
    /// Deploy the newest release as soon as it is synced [default: true].
    #[serde(default)]
    pub auto_deploy: Option<bool>,
    /// With auto-deploy, store newer prereleases as previews [default: true].
    #[serde(default)]
    pub previews: Option<bool>,
}

/// What a request resolves to, before the host is asked anything.
struct Resolved {
    port: Arc<dyn SourcePort>,
    kind: String,
    api: String,
    token: Option<String>,
    location: String,
    asset: String,
    auto_deploy: bool,
    previews: bool,
}

/// The request's meaning given the app's existing source: the host kind, its API, which token carries over (never to
/// another host), the canonical location and the asset pattern. Pure: nothing is stored or asked of the host.
fn resolve(
    body: AddBody,
    existing: Option<&Source>,
    providers: &Providers,
) -> Result<Resolved, CatalogError> {
    let kind = match (body.kind.as_deref().map(str::trim).filter(|k| !k.is_empty()), existing) {
        (Some(kind), _) => kind.to_owned(),
        (None, Some(existing)) => existing.kind.clone(),
        (None, None) => return Err(CatalogError::invalid("choose where the releases are: github or gitlab")),
    };
    let port = providers.get(&kind).ok_or_else(|| {
        let kinds: Vec<&str> = providers.all().map(|p| p.kind()).collect();
        CatalogError::invalid(format!("no source kind {kind}: use one of {}", kinds.join(", ")))
    })?;
    let same_kind = existing.filter(|e| e.kind == kind);
    let api = match (&body.url, same_kind) {
        (Some(url), _) => port.api_url(url),
        (None, Some(existing)) => Ok(existing.api.clone()),
        (None, None) => port.api_url(""),
    }
    .map_err(CatalogError::invalid)?;
    let token = match body.token {
        Some(token) if token.trim().is_empty() => None,
        Some(token) => Some(token.trim().to_owned()),
        None => same_kind.filter(|e| e.api == api).and_then(|e| e.token.clone()),
    };
    let location =
        port.parse_location(&body.location, Account { api: &api, token: token.as_deref() }).ok_or_else(
            || CatalogError::invalid(format!("`{}` isn't a {} location", body.location.trim(), port.title())),
        )?;
    let asset = body.asset.unwrap_or_default().trim().to_owned();
    if !asset.chars().all(|c| c.is_ascii_alphanumeric() || "._-*+".contains(c)) || asset.len() > 200 {
        return Err(CatalogError::invalid(
            "an asset pattern is a file name where * matches anything, like notes-*.tar.gz",
        ));
    }
    Ok(Resolved {
        port: port.clone(),
        kind,
        api,
        token,
        location,
        asset,
        auto_deploy: body.auto_deploy.unwrap_or(true),
        previews: body.previews.unwrap_or(true),
    })
}

impl Catalog {
    /// Add an app to the catalog, or change its source; then sync it. The token is checked with the host and the
    /// location read before anything is stored. Returns the app's view.
    pub async fn add(&self, app: &str, body: AddBody) -> Result<Value, CatalogError> {
        check_app(app).map_err(CatalogError::invalid)?;
        let existing = self.load(app).await?;
        let resolved = resolve(body, existing.as_ref(), self.providers())?;
        let account = Account { api: &resolved.api, token: resolved.token.as_deref() };
        let who = resolved.port.check(account).await.map_err(|e| CatalogError::invalid(format!("{e:#}")))?;
        resolved
            .port
            .releases(account, &resolved.location, None)
            .await
            .map_err(|e| CatalogError::invalid(format!("{e:#}")))?;
        let secret = match &existing {
            Some(source) => source.hook_token.clone(),
            None => random_hex(32)?,
        };
        let moved = existing.as_ref().is_some_and(|s| {
            s.kind != resolved.kind || s.api != resolved.api || s.location != resolved.location
        });
        let source = NewSource {
            app,
            kind: &resolved.kind,
            api: &resolved.api,
            location: &resolved.location,
            token: resolved.token.as_deref(),
            who: &who,
            asset: &resolved.asset,
            auto_deploy: resolved.auto_deploy,
            previews: resolved.previews,
            hook_token: &secret,
            moved,
        };
        self.runtime().store().save_source(&source).await?;
        // a failed sync is recorded on the app and shown in its view; the app is added either way
        let _ = self.sync(app, true).await;
        Ok(self.view(app).await?.ok_or_else(|| anyhow::anyhow!("the app was not stored"))?)
    }
}
