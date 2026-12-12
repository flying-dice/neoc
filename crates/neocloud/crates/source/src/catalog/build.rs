//! Building a release: claim it, download and unpack its archive, deploy it (or store a preview), record how it went.

use super::{Catalog, CatalogError, Source, account};
use anyhow::{anyhow, bail};
use neoc_package::{
    Package,
    ntar::{App, Kind, LABEL, Label},
};
use neocloud_domain::{
    apis,
    bundle::{AppFiles, Bundle},
    ntar::Admitted,
};
use neocloud_runtime::{DeployBody, Runtime, admit_ntar, deploy_with, short};
use neocloud_store::{ArtifactDeployment, ArtifactTarget, BuildOutcome, GrantChange, Store};
use serde_json::{Value, json};

/// The release being built, as the claim found it.
struct Claimed<'a> {
    tag: &'a str,
    name: &'a str,
    url: &'a str,
    /// The revision it was built into before, if it was.
    built: Option<&'a str>,
    /// The manifest's name and description, if the release stored them before.
    manifest: Option<&'a Value>,
    sealed: bool,
    live: bool,
    /// The person has accepted the modules the release declares: grant exactly them as it goes live.
    accept: bool,
    /// Who made the acceptance, as the grants' history records it.
    by: &'a str,
}

/// What building a release came to.
pub(super) enum Built {
    /// Built before and made live again, with no download.
    Reused { revision: String, manifest: Option<Value> },
    /// Downloaded and deployed (`live`) or stored as a preview.
    Stored {
        revision: String,
        live: bool,
        version: Option<String>,
        label: String,
        skipped: Vec<String>,
        manifest: Option<Value>,
    },
    /// It declares modules beyond the app's grants (`extra`): stored, waiting for a person to accept it.
    Held { revision: String, extra: Vec<String>, manifest: Option<Value>, version: Option<String> },
}

impl Built {
    fn revision(&self) -> &str {
        match self {
            Self::Reused { revision, .. } | Self::Stored { revision, .. } | Self::Held { revision, .. } => {
                revision
            }
        }
    }

    /// The answer the dashboard and MCP get, with a stored revision's preview.
    pub(super) fn answer(&self, settings: &neocloud_runtime::Settings, app: &str, tag: &str) -> Value {
        match self {
            Self::Reused { revision, .. } => json!({
                "app": app, "tag": tag, "revision": revision, "live": true, "reused": true,
                "preview": release_preview(settings, app, revision),
            }),
            Self::Stored { revision, live, version, label, skipped, .. } => json!({
                "app": app, "tag": tag, "revision": revision, "live": live, "version": version,
                "label": label, "preview": release_preview(settings, app, revision), "skipped": skipped,
            }),
            // a held release is stored: it can be previewed before anyone accepts it
            Self::Held { revision, extra, manifest, version } => json!({
                "app": app, "tag": tag, "revision": revision, "live": false, "needs_approval": true,
                "extra": extra, "manifest": manifest, "version": version,
                "preview": release_preview(settings, app, revision),
            }),
        }
    }
}

/// Where a catalog release's revision is opened: the path on the node that answered, `/apps/<app>@<revision>/`, for an
/// app in the default namespace (which works behind any proxy); a namespaced app's is where `settings` says, on its
/// namespace's listener when there is one.
fn release_preview(settings: &neocloud_runtime::Settings, app: &str, revision: &str) -> String {
    if neocloud_domain::app::namespace_of(app).is_empty() {
        format!("/apps/{app}@{revision}/")
    } else {
        settings.preview(app, revision)
    }
}

impl Catalog {
    /// Deploy a release (`live`) or store it as a preview: the dashboard's "Deploy" and "Preview" on a release. A
    /// release that declares modules the app isn't granted is held (`needs_approval` in the answer), not deployed.
    pub async fn deploy(&self, app: &str, tag: &str, live: bool) -> Result<Value, CatalogError> {
        let source = self.require(app).await?;
        let built = self.build(&source, tag, live, None).await;
        built
            .map(|b| b.answer(self.runtime().settings(), app, tag))
            .map_err(|e| CatalogError::invalid(format!("{e:#}")))
    }

    /// Accept a release: grant the app exactly the modules it declares, and make it live.
    pub async fn accept(&self, app: &str, tag: &str, by: &str) -> Result<Value, CatalogError> {
        let source = self.require(app).await?;
        let built = self.build(&source, tag, true, Some(by)).await;
        built
            .map(|b| b.answer(self.runtime().settings(), app, tag))
            .map_err(|e| CatalogError::invalid(format!("{e:#}")))
    }

    /// `accepted_by`: the person or agent accepting the modules the release declares, if one is.
    pub(super) async fn build(
        &self,
        source: &Source,
        tag: &str,
        live: bool,
        accepted_by: Option<&str>,
    ) -> anyhow::Result<Built> {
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
            sealed: release.asset.as_deref().and_then(Kind::of) == Some(Kind::App),
            live,
            accept: accepted_by.is_some(),
            by: accepted_by.unwrap_or("install"),
        };
        let result = self.build_claimed(source, &claimed).await;
        let failure = result.as_ref().err().map(|e| format!("{e:#}"));
        let (status, version, extra, manifest) = match &result {
            Ok(Built::Held { version, extra, manifest, .. }) => {
                ("needs-approval", version.as_deref(), extra.as_slice(), manifest.as_ref())
            }
            Ok(Built::Stored { version, manifest, .. }) => {
                (if live { "deployed" } else { "preview" }, version.as_deref(), &[][..], manifest.as_ref())
            }
            Ok(Built::Reused { manifest, .. }) => ("deployed", None, &[][..], manifest.as_ref()),
            Err(_) => ("failed", None, &[][..], None),
        };
        let outcome = BuildOutcome {
            status,
            revision: result.as_ref().ok().map(Built::revision),
            version,
            failure: failure.as_deref(),
            extra,
            manifest,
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

    async fn build_claimed(&self, source: &Source, release: &Claimed<'_>) -> anyhow::Result<Built> {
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
                return Ok(self.hold(app, tag, revision, extra, release.manifest.cloned(), None));
            }
            let change = grant_change(accept, by, &bundle.apis);
            store.activate(app, revision, &change).await?;
            let sealed = bundle.ntar.is_some();
            if accept || sealed {
                let (name, description) = manifest_text(release.manifest);
                store.set_source_title(app, name.as_deref(), description.as_deref()).await?;
            }
            if accept {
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
            return Ok(Built::Reused {
                revision: revision.to_owned(),
                manifest: release.manifest.filter(|_| sealed).cloned(),
            });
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
        let label = release_label(tag, release.name);
        let ReleaseArchive { deploy, name, description, version, skipped } =
            ReleaseArchive::read(archive, release, &label).await?;
        let extra = apis::exceeding(&deploy.bundle().apis, &store.granted_modules(app).await?);
        let revision = if !live {
            let revision = deploy.store_revision(store, app, &label).await?;
            runtime.event(
                app,
                &revision,
                "info",
                format!("stored release {tag} as preview {}", short(&revision)),
            );
            revision
        } else if !extra.is_empty() && !accept {
            let revision = deploy.store_revision(store, app, &label).await?;
            let manifest = json!({ "name": name, "description": description });
            return Ok(self.hold(app, tag, &revision, extra, Some(manifest), version));
        } else {
            let apis = deploy.bundle().apis.clone();
            let revision = deploy.activate(runtime, app, &label, &grant_change(accept, by, &apis)).await?;
            if accept {
                runtime.event(
                    app,
                    "-",
                    "info",
                    format!("accepted release {tag}: granted {}, accepted by {by}", granted_text(&apis)),
                );
            }
            revision
        };
        if live {
            store.set_source_title(app, name.as_deref(), description.as_deref()).await?;
        }
        let manifest = release.sealed.then(|| json!({ "name": name, "description": description }));
        Ok(Built::Stored { revision, live, version, label, skipped, manifest })
    }
}

struct ReleaseArchive {
    deploy: ReleaseDeploy,
    name: Option<String>,
    description: Option<String>,
    version: Option<String>,
    skipped: Vec<String>,
}

impl ReleaseArchive {
    async fn read(archive: Vec<u8>, release: &Claimed<'_>, label: &str) -> anyhow::Result<Self> {
        let tag = release.tag;
        if release.sealed {
            let Admitted { app, bundle, name, description } =
                admit_ntar(archive).await.map_err(|e| anyhow!("{e} (in the asset of {tag})"))?;
            let version = Some(app.label().version.clone());
            return Ok(Self {
                deploy: ReleaseDeploy::Sealed { bundle, archive: app },
                name,
                description,
                version,
                skipped: vec![],
            });
        }
        let files = tokio::task::spawn_blocking(move || {
            let package = Package::from_bytes(&archive).map_err(|e| e.to_string())?;
            if package.files().get(LABEL).is_some_and(|bytes| Label::from_bytes(bytes).is_ok()) {
                return Err(
                    "select the sealed release's .app.ntar or .app.ntar.gz by its file name".to_owned()
                );
            }
            AppFiles::from_package(package)
        })
        .await?
        .map_err(|e| anyhow!("{e} (in the asset of {tag})"))?;
        let deploy =
            DeployBody::from_settings(files.body, label).map_err(|e| anyhow!("neocloud.json: {e}"))?;
        deploy.bundle.validate().map_err(|message| anyhow!(message))?;
        Ok(Self {
            deploy: ReleaseDeploy::Text(deploy),
            name: files.name,
            description: files.description,
            version: files.version,
            skipped: files.skipped,
        })
    }
}

enum ReleaseDeploy {
    Text(DeployBody),
    Sealed { bundle: Bundle, archive: App },
}

impl ReleaseDeploy {
    fn bundle(&self) -> &Bundle {
        match self {
            Self::Text(deploy) => &deploy.bundle,
            Self::Sealed { bundle, .. } => bundle,
        }
    }

    async fn store_revision(&self, store: &Store, app: &str, label: &str) -> anyhow::Result<String> {
        neocloud_domain::app::check_sql_roles(app, self.bundle()).map_err(|message| anyhow!(message))?;
        match self {
            Self::Text(deploy) => store.store_revision(app, label, &deploy.bundle).await,
            Self::Sealed { bundle, archive } => {
                store.store_artifact_revision(app, label, bundle, archive.tar()).await
            }
        }
    }

    async fn activate(
        self,
        runtime: &Runtime,
        app: &str,
        label: &str,
        grants: &GrantChange<'_>,
    ) -> anyhow::Result<String> {
        // Postgres's limit on the app's SQL roles, checked before anything is stored (a text release's deploy checks it too)
        neocloud_domain::app::check_sql_roles(app, self.bundle()).map_err(|message| anyhow!(message))?;
        match self {
            Self::Text(deploy) => {
                Ok(deploy_with(runtime, app, deploy, grants).await.map_err(|e| anyhow!("{e}"))?.revision)
            }
            Self::Sealed { bundle, archive } => {
                let outcome = runtime
                    .store()
                    .deploy_artifact(
                        app,
                        label,
                        &bundle,
                        archive.tar(),
                        grants,
                        &ArtifactTarget::CreateOrUpdate,
                    )
                    .await?;
                let ArtifactDeployment::Activated { revision, .. } = outcome else {
                    bail!("could not activate sealed release of {app}");
                };
                runtime.event(
                    app,
                    &revision,
                    "info",
                    format!("deployed {} ({label}) from an .app.ntar", short(&revision)),
                );
                Ok(revision)
            }
        }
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
        extra: Vec<String>,
        manifest: Option<Value>,
        version: Option<String>,
    ) -> Built {
        self.runtime().event(
            app,
            revision,
            "warn",
            format!(
                "release {tag} declares modules the app isn't granted ({}): it waits for approval",
                extra.join(", ")
            ),
        );
        Built::Held { revision: revision.to_owned(), extra, manifest, version }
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
        let declared = vec!["@neoc/json".to_owned()];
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

#[cfg(test)]
mod preview_tests {
    use super::release_preview;
    use neocloud_runtime::{NamespaceListener, Settings};
    use std::time::Duration;

    #[test]
    fn a_release_preview_is_the_default_app_s_path_or_its_namespace_s_listener() {
        let settings = Settings {
            node: "n".into(),
            app_domain: "example.test".into(),
            bundle_cache: std::path::PathBuf::new(),
            pool_size: 1,
            idle_evict: Duration::ZERO,
            poll: Duration::ZERO,
            call_budget: Duration::ZERO,
            vm_memory_bytes: 0,
            namespace_listen: [("dev".to_owned(), NamespaceListener { port: 8081, url: None })].into(),
        };
        // the default namespace keeps the path that works behind any proxy
        assert_eq!(release_preview(&settings, "notes", "abc"), "/apps/notes@abc/");
        assert_eq!(release_preview(&settings, "dev~notes", "abc"), "http://abc.notes.example.test:8081/");
        assert_eq!(release_preview(&settings, "qa~notes", "abc"), "/apps/qa~notes@abc/");
    }
}
