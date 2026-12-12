//! Resolving an app's bindings against the owners' active bundles in the platform store. The rules (shares, access)
//! are the domain's `resource::grant`.

use crate::Store;
use neocloud_domain::{
    app,
    bindings::Table,
    bundle::Bundle,
    resource::{Uri, grant},
};
use std::collections::BTreeMap;

/// Resolve every binding of `app`'s `bundle` against the owners' active bundles (the app's own bundle for its own
/// resources). A binding names its owner in `app`'s namespace.
pub async fn resolve(store: &Store, app: &str, bundle: &Bundle) -> anyhow::Result<Table> {
    let mut owners: BTreeMap<String, Option<Bundle>> = BTreeMap::new();
    let mut table = Table::new();
    for (binding_name, binding) in &bundle.bindings {
        let (kind, owner, name) = match binding.owner_and_name(app) {
            Ok(target) => target,
            Err(e) => {
                table.insert(binding_name.clone(), Err(e));
                continue;
            }
        };
        if owner != app && !owners.contains_key(&owner) {
            let active = match store.active_revision(&owner).await? {
                Some(revision) => store.bundle(&owner, &revision).await?,
                None => None,
            };
            owners.insert(owner.clone(), active);
        }
        let owner_bundle =
            if owner == app { Some(bundle) } else { owners.get(&owner).and_then(Option::as_ref) };
        table.insert(binding_name.clone(), grant(app, &owner, name, kind, owner_bundle));
    }
    Ok(table)
}

/// Exact references to the live provider (qualified) that would be broken by deletion. Patterns may match other
/// providers and carry no expectation that this app exists. Historical required bindings retain their deletion
/// safeguard. A reference is written in its app's namespace, so only apps of the provider's namespace can hold one.
pub async fn references_to(store: &Store, owner: &str) -> anyhow::Result<Vec<String>> {
    let provider = store.resource_declarations(owner).await?.map(|(_, bundle)| bundle);
    let mut found = Vec::new();
    for (app, revision) in store.active_revisions().await? {
        if app == owner || !app::same_namespace(&app, owner) {
            continue;
        }
        let Some(bundle) = store.bundle(&app, &revision).await? else { continue };
        for uri in bundle.resource_allowlist.iter().filter_map(|entry| Uri::parse(entry).ok()) {
            let meant = uri.within(&app);
            if meant.owner == owner && grant(&app, owner, &uri.name, uri.kind, provider.as_ref()).is_ok() {
                found.push(format!("{app} references {uri}"));
            }
        }
        for binding in bundle.bindings.values().filter(|binding| !binding.optional) {
            if let Ok((kind, bound, name)) = binding.owner_and_name(&app)
                && bound == owner
            {
                found.push(format!("{app} binds the {} {name}", kind.word()));
            }
        }
    }
    found.sort_unstable();
    found.dedup();
    Ok(found)
}

impl Store {
    /// Read a provider's active revision and declarations together, without fetching its source code or assets.
    pub async fn resource_declarations(&self, app: &str) -> anyhow::Result<Option<(String, Bundle)>> {
        let row: Option<(String, sqlx::types::Json<Bundle>)> = sqlx::query_as(
            "SELECT r.id, jsonb_build_object('files', '{}'::jsonb,
                         'resources', coalesce(r.bundle->'resources', '{}'::jsonb),
                         'queues', coalesce(r.bundle->'queues', '{}'::jsonb),
                         'exports', coalesce(r.bundle->'exports', '{}'::jsonb))
             FROM apps a JOIN revisions r ON r.app = a.name AND r.id = a.active_revision WHERE a.name = $1",
        )
        .bind(app)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(|(revision, bundle)| (revision, bundle.0)))
    }
}
