//! Resolving an app's bindings against the owners' active bundles in the platform store. The rules (shares, access)
//! are the domain's `bindings::grant`.

use crate::Store;
use neocloud_domain::{
    bindings::{Table, grant},
    bundle::Bundle,
};
use std::collections::BTreeMap;

/// Resolve every binding of `app`'s `bundle` against the owners' active bundles (the app's own bundle for its own
/// resources).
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
        if owner != app && !owners.contains_key(owner) {
            let active = match store.active_revision(owner).await? {
                Some(revision) => store.bundle(owner, &revision).await?,
                None => None,
            };
            owners.insert(owner.to_owned(), active);
        }
        let owner_bundle = if owner == app { Some(bundle) } else { owners.get(owner).and_then(Option::as_ref) };
        table.insert(binding_name.clone(), grant(app, owner, name, kind, owner_bundle));
    }
    Ok(table)
}


/// The other apps whose active revision binds a resource of `owner`, as sentences (`notes binds the KV namespace
/// registry`). `required` leaves out the bindings marked optional, which an owner's absence doesn't break.
pub async fn binders_of(store: &Store, owner: &str, required: bool) -> anyhow::Result<Vec<String>> {
    let mut found = Vec::new();
    for (app, revision) in store.active_revisions().await? {
        if app == owner {
            continue;
        }
        let Some(bundle) = store.bundle(&app, &revision).await? else { continue };
        for binding in bundle.bindings.values().filter(|b| !(required && b.optional)) {
            if let Ok((kind, bound, name)) = binding.owner_and_name(&app)
                && bound == owner
            {
                found.push(format!("{app} binds the {} {name}", kind.word()));
            }
        }
    }
    Ok(found)
}
