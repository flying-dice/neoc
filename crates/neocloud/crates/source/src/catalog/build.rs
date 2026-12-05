//! Building a release: claim it, download and unpack its archive, deploy it (or store a preview), record how it went.

use super::{Catalog, CatalogError, Source, account};
use anyhow::anyhow;
use neocloud_domain::{apis, bundle::AppFiles};
use neocloud_runtime::{DeployBody, deploy_with, short};
use neocloud_store::{BuildOutcome, GrantChange};
use serde_json::{Value, json};

/// The release being built, as the claim found it.
struct Claimed<'a> {
    tag: &'a str,
    name: &'a str,
    url: &'a str,
    /// The revision it was built into before, if it was.
    built: Option<&'a str>,
    /// The manifest's name and description, if the release was held before (see `held`).
    manifest: Option<&'a Value>,
    live: bool,
    /// The person has accepted the modules the release declares: grant exactly them as it goes live.
    accept: bool,
    /// Who made the acceptance, as the grants' history records it.
    by: &'a str,
}

impl Catalog {
    /// Deploy a release (`live`) or store it as a preview: the dashboard's "Deploy" and "Preview" on a release. A
    /// release that declares modules the app isn't granted is held (`needs_approval` in the answer), not deployed.
    pub async fn deploy(&self, app: &str, tag: &str, live: bool) -> Result<Value, CatalogError> {
        let source = self.require(app).await?;
        self.build(&source, tag, live, None).await.map_err(|e| CatalogError::invalid(format!("{e:#}")))
    }

    /// Accept a release: grant the app exactly the modules it declares, and make it live.
    pub async fn accept(&self, app: &str, tag: &str, by: &str) -> Result<Value, CatalogError> {
        let source = self.require(app).await?;
        self.build(&source, tag, true, Some(by)).await.map_err(|e| CatalogError::invalid(format!("{e:#}")))
    }

    /// `accepted_by`: the person or agent accepting the modules the release declares, if one is.
    pub(super) async fn build(
        &self,
        source: &Source,
        tag: &str,
        live: bool,
        accepted_by: Option<&str>,
    ) -> anyhow::Result<Value> {
        let app = &source.app;
        let store = self.runtime().store();
        let release = store
            .release_to_build(app, tag)
            .await?
            .ok_or_else(|| anyhow!("{app} has no release {tag}: sync first"))?;
        let Some(url) = release.asset_url.as_deref() else {
            return Err(anyhow!(
                "release {tag} has no archive for this app: {}",
                release.error.as_deref().unwrap_or_default()
            ));
        };
        if !store.claim_release(app, tag).await? {
            return Err(anyhow!("release {tag} is already being built"));
        }
        let claimed = Claimed {
            tag,
            name: &release.name,
            url,
            built: release.revision.as_deref(),
            manifest: release.manifest.as_ref(),
            live,
            accept: accepted_by.is_some(),
            by: accepted_by.unwrap_or("install"),
        };
        let result = self.build_claimed(source, &claimed).await;
        let held = result.as_ref().is_ok_and(|done| done["needs_approval"] == true);
        let (status, revision, version, failure) = match &result {
            Ok(_) if held => ("needs-approval", None, None, None),
            Ok(_) if live => ("deployed", None, None, None),
            Ok(_) => ("preview", None, None, None),
            Err(e) => ("failed", None, None, Some(format!("{e:#}"))),
        };
        let (revision, version) = result.as_ref().map_or((revision, version), |done| {
            (done["revision"].as_str().map(str::to_owned), done["version"].as_str().map(str::to_owned))
        });
        let extra: Vec<String> = result
            .as_ref()
            .ok()
            .and_then(|done| serde_json::from_value(done["extra"].clone()).ok())
            .unwrap_or_default();
        let manifest =
            result.as_ref().ok().map(|done| done["manifest"].clone()).filter(|m| held && !m.is_null());
        let outcome = BuildOutcome {
            status,
            revision: revision.as_deref(),
            version: version.as_deref(),
            failure: failure.as_deref(),
            extra: &extra,
            manifest: manifest.as_ref(),
        };
        store.finish_release(app, tag, &outcome).await?;
        match &failure {
            None => tracing::info!(%app, %tag, %status, "release built"),
            Some(reason) => {
                tracing::warn!(%app, %tag, %reason, "could not build a release");
                self.runtime().event(
                    app,
                    "-",
                    "warn",
                    format!("release {tag} could not be deployed: {reason}"),
                );
            }
        }
        result
    }

    async fn build_claimed(&self, source: &Source, release: &Claimed<'_>) -> anyhow::Result<Value> {
        let app = &source.app;
        let Claimed { tag, live, accept, by, .. } = *release;
        let (runtime, store) = (self.runtime(), self.runtime().store());
        // built before (as a preview, held for approval, or live earlier): make that revision live again, no download
        if let Some(revision) = release.built.filter(|_| live)
            && store.has_revision(app, revision).await?
        {
            let bundle =
                store.bundle(app, revision).await?.ok_or_else(|| anyhow!("revision {revision} is gone"))?;
            let extra = apis::exceeding(&bundle.apis, &store.granted_modules(app).await?);
            if !extra.is_empty() && !accept {
                return Ok(self.hold(app, tag, revision, &extra, release.manifest));
            }
            let change = grant_change(accept, by, &bundle.apis);
            store.activate(app, revision, "deploy", &change).await?;
            if accept {
                let (name, description) = manifest_text(release.manifest);
                store.set_source_title(app, name.as_deref(), description.as_deref()).await?;
                let granted = granted_text(&bundle.apis);
                runtime.event(
                    app,
                    revision,
                    "info",
                    format!(
                        "deployed {} (accepted release {tag}): granted {granted}, accepted by {by}",
                        short(revision)
                    ),
                );
            } else {
                runtime.event(
                    app,
                    revision,
                    "info",
                    format!("release {tag} is live again as {}", short(revision)),
                );
            }
            return Ok(json!({ "app": app, "tag": tag, "revision": revision, "live": true, "reused": true }));
        }
        let archive = self.port(source)?.download(account(source), release.url).await?;
        let archive_bytes = i64::try_from(archive.len()).unwrap_or(i64::MAX);
        runtime.event(
            app,
            "-",
            "info",
            format!("downloaded the archive of release {tag} ({})", kib(archive.len())),
        );
        store.record_archive_size(app, tag, archive_bytes).await?;
        let files = tokio::task::spawn_blocking(move || {
            let package = neoc_package::Package::from_bytes(&archive).map_err(|e| e.to_string())?;
            AppFiles::from_package(package)
        })
        .await?
        .map_err(|e| anyhow!("{e} (in the asset of {tag})"))?;
        let label = release_label(tag, release.name);
        let deploy =
            DeployBody::from_settings(files.body, &label).map_err(|e| anyhow!("neocloud.json: {e}"))?;
        deploy.bundle.validate().map_err(|message| anyhow!(message))?;
        let extra = apis::exceeding(&deploy.bundle.apis, &store.granted_modules(app).await?);
        let revision = if !live {
            let revision = store.store_revision(app, &label, &deploy.bundle).await?;
            runtime.event(
                app,
                &revision,
                "info",
                format!("stored release {tag} as preview {}", short(&revision)),
            );
            revision
        } else if !extra.is_empty() && !accept {
            let revision = store.store_revision(app, &label, &deploy.bundle).await?;
            let manifest = json!({ "name": files.name, "description": files.description });
            let mut held = self.hold(app, tag, &revision, &extra, Some(&manifest));
            held["version"] = json!(files.version);
            return Ok(held);
        } else {
            let apis = deploy.bundle.apis.clone();
            let deployed = deploy_with(runtime, app, deploy, &grant_change(accept, by, &apis))
                .await
                .map_err(|e| anyhow!("{e}"))?;
            if accept {
                runtime.event(
                    app,
                    "-",
                    "info",
                    format!("accepted release {tag}: granted {}, accepted by {by}", granted_text(&apis)),
                );
            }
            deployed["revision"].as_str().unwrap_or_default().to_owned()
        };
        if live {
            store.set_source_title(app, files.name.as_deref(), files.description.as_deref()).await?;
        }
        Ok(json!({
            "app": app, "tag": tag, "revision": revision, "live": live, "version": files.version,
            "label": label, "preview": format!("/apps/{app}@{revision}/"), "skipped": files.skipped,
        }))
    }
}

/// How going live changes the grants: accepting (as `by`) grants exactly what the release declares, a plain deploy changes nothing
/// (a release that declares more is held before it gets here).
fn grant_change<'a>(accept: bool, by: &'a str, declared: &'a [String]) -> GrantChange<'a> {
    if accept { GrantChange::Replace { modules: declared, by } } else { GrantChange::Keep }
}

fn granted_text(modules: &[String]) -> String {
    if modules.is_empty() { "no modules".to_owned() } else { modules.join(", ") }
}

/// The manifest's name and description a held release kept.
fn manifest_text(manifest: Option<&Value>) -> (Option<String>, Option<String>) {
    let text = |key: &str| manifest.and_then(|m| m[key].as_str()).map(str::to_owned);
    (text("name"), text("description"))
}

impl Catalog {
    /// A release that declares modules beyond the app's grants isn't deployed: it waits for a person to accept it, and the
    /// live version keeps running.
    fn hold(
        &self,
        app: &str,
        tag: &str,
        revision: &str,
        extra: &[String],
        manifest: Option<&Value>,
    ) -> Value {
        self.runtime().event(
            app,
            revision,
            "warn",
            format!(
                "release {tag} declares modules the app isn't granted ({}): it waits for approval",
                extra.join(", ")
            ),
        );
        json!({ "app": app, "tag": tag, "revision": revision, "live": false, "needs_approval": true, "extra": extra, "manifest": manifest })
    }
}

/// A revision's label: the tag, with the release's name after it when it says more.
fn release_label(tag: &str, name: &str) -> String {
    if name == tag {
        tag.to_owned()
    } else {
        format!("{tag} · {}", name.chars().take(60).collect::<String>())
    }
}

fn kib(bytes: usize) -> String {
    format!("{:.1} KiB", f64::from(u32::try_from(bytes).unwrap_or(u32::MAX)) / 1024.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepting_grants_exactly_the_declared_modules_and_a_plain_deploy_changes_nothing() {
        let declared = vec!["lib:json".to_owned()];
        assert!(
            matches!(grant_change(true, "install", &declared), GrantChange::Replace { modules, by: "install" } if modules == declared)
        );
        assert!(matches!(grant_change(false, "install", &declared), GrantChange::Keep));
        assert_eq!(granted_text(&[]), "no modules");
        assert_eq!(manifest_text(Some(&json!({ "name": "Hello" }))), (Some("Hello".to_owned()), None));
    }

    #[test]
    fn a_label_is_the_tag_and_a_release_name_that_differs() {
        assert_eq!(release_label("v1", "v1"), "v1");
        assert_eq!(release_label("v1", "First"), "v1 · First");
        assert_eq!(release_label("v1", &"x".repeat(100)).chars().count(), "v1 · ".chars().count() + 60);
    }
}
