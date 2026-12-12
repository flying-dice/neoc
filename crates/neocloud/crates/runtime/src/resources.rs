//! Live authorization and direct calls to an app's active exports.

use neocloud_domain::{
    app,
    bindings::Table,
    resource::{Resolved, Uri, grant},
};
use neocloud_sandbox::{Platform, ResourceHost, ResourceResult, Resources, Vm};
use neocloud_store::Store;
use serde_json::Value;
use std::sync::Arc;

pub(crate) struct ResourceRuntime {
    pub store: Store,
    pub platform: Arc<Platform>,
    /// The node's cache folder (stored archives and extracted native libraries).
    pub cache: std::path::PathBuf,
}

tokio::task_local! {
    /// The qualified names of the apps a chain of calls has passed through.
    static CALLERS: Vec<String>;
}

impl ResourceRuntime {
    async fn active_resource(&self, consumer: &str, uri: &Uri) -> anyhow::Result<(String, Resolved)> {
        let (revision, owner) = self
            .store
            .resource_declarations(&uri.owner)
            .await?
            .ok_or_else(|| anyhow::anyhow!("{} isn't deployed", app::bare(&uri.owner)))?;
        let resolved =
            grant(consumer, &uri.owner, &uri.name, uri.kind, Some(&owner)).map_err(anyhow::Error::msg)?;
        Ok((revision, resolved))
    }
}

impl ResourceHost for ResourceRuntime {
    fn resolve<'a>(&'a self, consumer: &'a str, uri: &'a Uri) -> ResourceResult<'a, Resolved> {
        Box::pin(async move { self.active_resource(consumer, uri).await.map(|(_, resolved)| resolved) })
    }

    fn invoke<'a>(
        self: Arc<Self>,
        consumer: &'a str,
        uri: &'a Uri,
        args: Vec<Value>,
    ) -> ResourceResult<'a, Vec<Value>> {
        Box::pin(async move {
            let mut callers = CALLERS.try_with(Clone::clone).unwrap_or_else(|_| vec![consumer.to_owned()]);
            anyhow::ensure!(
                callers.len() < 16 && !callers.contains(&uri.owner),
                "cyclic or too deeply nested call to {}",
                uri.shown()
            );
            callers.push(uri.owner.clone());
            CALLERS
                .scope(callers, async move {
                    let (revision, _) = self.active_resource(consumer, uri).await?;
                    let bundle = self
                        .store
                        .bundle(&uri.owner, &revision)
                        .await?
                        .ok_or_else(|| anyhow::anyhow!("{} is no longer available", uri.shown()))?;
                    let secrets = self.store.secrets(&uri.owner).await?;
                    let grants = self.store.granted_modules(&uri.owner).await?;
                    // a sealed app runs the bundle its verified archive makes, never the stored JSON
                    let (carried, bundle) =
                        match crate::ntar::carried(&self.store, &self.cache, &uri.owner, &revision, &bundle)
                            .await
                            .map_err(|error| platform_text_shown(&uri.owner, &error))?
                        {
                            Some((carried, verified)) => (Some(carried), verified),
                            None => (None, bundle),
                        };
                    let resources = Resources { bundle: Arc::new(bundle), host: self.clone(), carried };
                    // A call uses its own VM, so waiting on another app never occupies that app's request or queue pool.
                    let vm = Vm::load(
                        &uri.owner,
                        &revision,
                        resources,
                        &secrets,
                        Table::new(),
                        &grants,
                        self.platform.clone(),
                    )
                    .await
                    .map_err(|error| load_failure_shown(&uri.owner, error))?;
                    let (current, _) = self.active_resource(consumer, uri).await?;
                    anyhow::ensure!(
                        current == revision,
                        "{} changed while preparing the call; retry",
                        uri.shown()
                    );
                    Ok(vm.invoke(&uri.name, args).await?)
                })
                .await
        })
    }
}

/// The platform's own message about `owner` (qualified), as its caller is shown it: every mention of the provider bare,
/// since the caller never learns its namespace (decision 043). Only for text the platform wrote, never an app's.
fn platform_text_shown(owner: &str, error: &anyhow::Error) -> anyhow::Error {
    anyhow::anyhow!(format!("{error:#}").replace(owner, app::bare(owner)))
}

/// A provider's failure to load, as its caller is shown it. The platform names the provider first
/// (`<owner>@<revision> failed to load: …`): that name is made bare, and what follows, the provider's own error, is
/// left exactly as it was.
fn load_failure_shown(owner: &str, error: anyhow::Error) -> anyhow::Error {
    let text = format!("{error:#}");
    match text.strip_prefix(owner) {
        Some(rest) => anyhow::anyhow!("{}{rest}", app::bare(owner)),
        None => error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_provider_is_named_bare_and_its_own_words_are_kept() {
        let shown = load_failure_shown(
            "dev~tools",
            anyhow::anyhow!("dev~tools@abc failed to load: bad id dev~draft"),
        );
        assert_eq!(shown.to_string(), "tools@abc failed to load: bad id dev~draft");
        let other = load_failure_shown("dev~tools", anyhow::anyhow!("the store is down"));
        assert_eq!(other.to_string(), "the store is down");
        let platform =
            platform_text_shown("dev~tools", &anyhow::anyhow!("revision abc of dev~tools has no archive"));
        assert_eq!(platform.to_string(), "revision abc of tools has no archive");
    }
}
