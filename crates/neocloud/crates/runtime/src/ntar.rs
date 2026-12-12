//! Apps that arrive as a sealed `.app.ntar`: deploying one, and loading its stored archive on a node.
//!
//! A deploy admits the archive before anything of the app runs (`neocloud_domain::ntar::admit`: the shared check, then
//! what `NeoCloud` offers), stores the revision with the archive in its canonical form, and records the grants the caller
//! asked for. A node that loads the revision fetches that archive (its own cache first, proven against the digest the
//! revision records), admits it again on this node's target and ABI, and only then builds VMs from it.

use crate::{DeployError, Deployed, Runtime, deploy::grantor, short};
use neocloud_domain::{
    apis,
    bundle::{Bundle, check_app},
    ntar::{Admitted, admit},
    token::sha256_hex,
};
use neocloud_sandbox::{
    cache::PrivateCache,
    ntar::{Carried, node_host},
};
use neocloud_store::{ArtifactDeployment, ArtifactTarget, GrantChange, Store};
use std::{path::Path, sync::Arc};

/// What a deploy of an `.app.ntar` is asked to do besides storing it.
#[derive(Debug, Default)]
pub struct NtarDeploy {
    /// Which app may receive this revision.
    pub target: ArtifactTarget,
    /// A label for the revision (`deploy` when absent).
    pub label: Option<String>,
    /// Modules to grant with the deploy: offered ones, and native libraries the archive carries (by their grant name).
    pub grant: Vec<String>,
    /// Grant everything the archive declares: the modules it requires and the native libraries it asks for.
    pub grant_declared: bool,
    /// Who is granting (`console`, `cli`, `dev` or `mcp`).
    pub granted_by: Option<String>,
}

/// Admit an `.app.ntar` or `.app.ntar.gz` on this node before storing it as a deployment, preview or held release.
pub async fn admit_ntar(bytes: Vec<u8>) -> Result<Admitted, DeployError> {
    let host = node_host().map_err(DeployError::Invalid)?;
    let admitted = tokio::task::spawn_blocking(move || admit(&bytes, &host))
        .await
        .map_err(|e| DeployError::Internal(e.into()))?
        .map_err(|reason| DeployError::Invalid(format!("refused before any of the app ran: {reason}")))?;
    admitted.bundle.validate().map_err(DeployError::Invalid)?;
    Ok(admitted)
}

/// Admits `bytes` (an `.app.ntar` or `.app.ntar.gz`) as a new revision of `app`, makes it live and announces it. A refused
/// archive changes nothing.
pub async fn deploy_ntar(
    runtime: &Runtime,
    app: &str,
    bytes: Vec<u8>,
    options: NtarDeploy,
) -> Result<Deployed, DeployError> {
    check_app(app).map_err(|message| DeployError::Invalid(message.to_owned()))?;
    let admitted = admit_ntar(bytes).await?;
    neocloud_domain::app::check_sql_roles(app, &admitted.bundle).map_err(DeployError::Invalid)?;
    let info = admitted.bundle.ntar.as_ref().map(|info| info.native.keys().cloned().collect::<Vec<_>>());
    let carried = info.unwrap_or_default();

    let grant = apis::canonical_all(&options.grant);
    apis::check_offered(&grant).map_err(|e| DeployError::Invalid(format!("grant: {e}")))?;
    if let Some(name) = grant.iter().find(|name| apis::kind(name) == "native" && !carried.contains(name)) {
        return Err(DeployError::Invalid(format!(
            "grant: native module `{name}` is not a library this archive carries"
        )));
    }
    let by = grantor(options.granted_by.as_deref())
        .map_err(|message| DeployError::Invalid(format!("granted_by: {message}")))?
        .to_owned();
    let mut modules = grant;
    if options.grant_declared {
        modules.extend(admitted.bundle.apis.iter().cloned());
    }
    let label = options.label.unwrap_or_else(|| "deploy".to_owned());
    let outcome = runtime
        .store()
        .deploy_artifact(
            app,
            &label,
            &admitted.bundle,
            admitted.app.tar(),
            &GrantChange::Add { modules: &modules, by: &by },
            &options.target,
        )
        .await
        .map_err(DeployError::Internal)?;
    let (revision, granted) = match outcome {
        ArtifactDeployment::Activated { revision, granted } => (revision, granted),
        ArtifactDeployment::UnknownApp => {
            return Err(DeployError::NotFound(format!(
                "no app {app}: deploy it before installing a dependency"
            )));
        }
        ArtifactDeployment::StaleRevision => {
            return Err(DeployError::Conflict(format!(
                "the live revision of {app} changed while preparing the dependency; reconcile the current app source and retry"
            )));
        }
    };
    runtime.event(
        app,
        &revision,
        "info",
        format!(
            "deployed {} ({label}) from an .app.ntar: {} {}, {}, digest {}",
            short(&revision),
            admitted.app.label().name,
            admitted.app.label().version,
            admitted.app.label().target,
            admitted.app.digest()
        ),
    );
    let pending = apis::exceeding(&admitted.bundle.apis, &granted);
    if !pending.is_empty() {
        runtime.event(
            app,
            &revision,
            "warn",
            format!("{} declared but not granted: {}", short(&revision), pending.join(", ")),
        );
    }
    let preview =
        format!("http://{revision}.{}.{}/", neocloud_domain::app::bare(app), runtime.settings().app_domain);
    let artifact_digest = admitted.bundle.ntar.as_ref().map(|info| info.digest.clone());
    Ok(Deployed { app: app.to_owned(), revision, label, preview, granted, pending, artifact_digest })
}

/// Why a grant of `modules` to `app` can't be made, when one names a native library its live revision does not carry. A native
/// module loads from the app's own `.app.ntar` and from nowhere else, so only a name that archive carries is grantable.
///
/// # Errors
/// The store failed.
pub async fn native_refusal(
    runtime: &Runtime,
    app: &str,
    modules: &[String],
) -> anyhow::Result<Option<String>> {
    let natives: Vec<&String> = modules.iter().filter(|module| apis::kind(module) == "native").collect();
    if natives.is_empty() {
        return Ok(None);
    }
    let store = runtime.store();
    let carried: Vec<String> = match store.active_revision(app).await? {
        Some(revision) => store
            .bundle(app, &revision)
            .await?
            .and_then(|bundle| bundle.ntar)
            .map_or_default(|info| info.native.into_keys().collect()),
        None => Vec::new(),
    };
    let missing: Vec<String> = natives
        .iter()
        .filter(|module| !carried.contains(module))
        .map(|module| format!("`{module}`"))
        .collect();
    Ok((!missing.is_empty()).then(|| {
        format!(
            "native module {} can't be granted to {app}: a native module loads only from the app's own .app.ntar, and \
             the live revision carries no such library (it carries: {}); {}",
            missing.join(", "),
            if carried.is_empty() { "none".to_owned() } else { carried.join(", ") },
            neocloud_sandbox::native::NOT_YET
        )
    }))
}

/// The archive of a revision on this node: the cached copy if the private cache holds it (a regular file this node owns, in
/// a protected folder chain) and its bytes are the digest the revision records, else the store's, which must be that
/// digest too (and is then cached, best effort).
async fn archive(
    store: &Store,
    cache: &Path,
    app: &str,
    revision: &str,
    digest: &str,
) -> anyhow::Result<Vec<u8>> {
    let name = format!("{app}-{revision}.app.ntar");
    let cached = {
        let (cache, name, digest) = (cache.to_owned(), name.clone(), digest.to_owned());
        tokio::task::spawn_blocking(move || {
            PrivateCache::open(&cache)
                .ok()?
                .read(&["artifacts"], &name)
                .filter(|bytes| sha256_hex(bytes) == digest)
        })
        .await?
    };
    if let Some(bytes) = cached {
        return Ok(bytes);
    }
    let (recorded, bytes) = store
        .artifact(app, revision)
        .await?
        .ok_or_else(|| anyhow::anyhow!("revision {revision} of {app} has no stored .app.ntar"))?;
    anyhow::ensure!(
        recorded == digest && sha256_hex(&bytes) == digest,
        "the stored .app.ntar of {app}@{revision} is not the one admitted (digest {digest})"
    );
    let (cache, copy) = (cache.to_owned(), bytes.clone());
    // a cache that cannot be kept safely is not used; the store's copy is
    let _ = tokio::task::spawn_blocking(move || {
        PrivateCache::open(&cache)?.publish(&["artifacts"], &name, &copy)
    })
    .await?;
    Ok(bytes)
}

/// Whether `bundle` and the store's own record agree on what the revision is: the store has an archive for it exactly when
/// the bundle says it came from one, and then the digests are the same. The store decides which kind it is, so a bundle
/// that left out its `ntar` (or claims one the store never admitted) is never run as the other kind.
///
/// # Errors
/// The two disagree.
fn consistent(recorded: Option<&str>, bundle: &Bundle, app: &str, revision: &str) -> anyhow::Result<()> {
    let claimed = bundle.ntar.as_ref().map(|info| info.digest.as_str());
    anyhow::ensure!(
        recorded == claimed,
        "the store's records of {app}@{revision} disagree about whether it is a sealed app (archive {}, bundle {}): \
         refusing to load it",
        recorded.unwrap_or("none"),
        claimed.unwrap_or("none")
    );
    Ok(())
}

/// The archive `bundle` came from, loaded for this node: fetched, proven against its digest, admitted here (this node's
/// target, ABI and exact built-in modules) and its libraries extracted. Returns the archive and the bundle to run, which
/// is derived again from the verified archive and must be the revision's own (its id is the hash of exactly that), so
/// nothing in the stored bundle is run that the archive does not say. Whether the revision is a sealed app is the store's
/// to say (`revision_artifacts`), not the bundle's: `None` only when the store has no archive for it and the bundle claims
/// none. Nothing of the app has run when this fails.
///
/// # Errors
/// The store and the bundle disagree, the archive is missing, is not the one admitted, does not make this revision, or
/// this node refuses it.
pub(crate) async fn carried(
    store: &Store,
    cache: &Path,
    app: &str,
    revision: &str,
    bundle: &Bundle,
) -> anyhow::Result<Option<(Arc<Carried>, Bundle)>> {
    let recorded = store.artifact_info(app, revision).await?.map(|(digest, _)| digest);
    consistent(recorded.as_deref(), bundle, app, revision)?;
    let Some(info) = bundle.ntar.clone() else { return Ok(None) };
    let bytes = archive(store, cache, app, revision, &info.digest).await?;
    let host = node_host().map_err(|e| anyhow::anyhow!(e))?;
    let cache = cache.to_owned();
    let revision = revision.to_owned();
    let loaded = tokio::task::spawn_blocking(move || -> anyhow::Result<(Carried, Bundle)> {
        let admitted =
            admit(&bytes, &host).map_err(|reason| anyhow::anyhow!("this node refuses the app: {reason}"))?;
        anyhow::ensure!(
            admitted.bundle.ntar.as_ref() == Some(&info) && admitted.bundle.revision()? == revision,
            "the stored .app.ntar does not make revision {revision}: its files, settings or digest differ from what was deployed"
        );
        let carried = Carried::open(&admitted.app, &info, &cache)?;
        Ok((carried, admitted.bundle))
    })
    .await??;
    Ok(Some((Arc::new(loaded.0), loaded.1)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bundle(ntar: bool) -> Bundle {
        let mut value = serde_json::json!({ "files": { "main.luau": "" } });
        if ntar {
            value["ntar"] = serde_json::json!({
                "digest": "d1", "name": "a", "version": "1", "target": "linux_x64", "abi": "x", "native": {}
            });
        }
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn the_stores_record_and_the_bundle_must_agree_on_the_kind_and_the_digest() {
        assert!(consistent(None, &bundle(false), "a", "r").is_ok());
        assert!(consistent(Some("d1"), &bundle(true), "a", "r").is_ok());
        // an archive the bundle does not mention, a claim the store never admitted, and another archive's digest
        for (recorded, with_ntar) in [(Some("d1"), false), (None, true), (Some("d2"), true)] {
            let error = consistent(recorded, &bundle(with_ntar), "a", "r").unwrap_err().to_string();
            assert!(error.contains("disagree") && error.contains("refusing to load"), "{error}");
        }
    }
}
