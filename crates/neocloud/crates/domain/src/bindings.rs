//! Bindings: an app reaches resources by name, its own or another app's, the way a Cloudflare Worker reaches its
//! bindings. The owner declares a resource (`resources.kv`, `resources.sql`, or a queue in `queues`) and opts in to
//! sharing it (`"share": "*"` or a list of apps, `"access": "read"` to allow only reads); a binder names it in
//! `bindings` (`"REGISTRY": { "kv": "apps/registry" }`) and opens it in Luau (`kv.bind("REGISTRY")`).
//!
//! A binding is checked when the binder deploys (one that can't resolve refuses the deploy, unless it is
//! `"optional": true`) and again whenever the
//! binder's VMs load; an owner's deploy reloads the apps that bind it, so revoking a share takes effect at once. A
//! binding that stopped resolving fails when it is used, with the reason, and the rest of the app keeps working.

use crate::bundle::{Access, Bundle, Kind};
use std::collections::BTreeMap;

/// A binding as a VM uses it.
#[derive(Clone, Debug)]
pub struct Resolved {
    pub kind: Kind,
    pub owner: String,
    pub name: String,
    /// The owner shared it with `"access": "read"`.
    pub read_only: bool,
}

impl Resolved {
    /// The scope a named KV namespace or SQL database is kept under: `<owner>.<name>`. App and resource names have
    /// no dots, so it can't collide with an app's default scope (its bare name) or another resource's.
    pub fn scope(&self) -> String {
        format!("{}.{}", self.owner, self.name)
    }
}

/// Each binding by name: resolved, or why not.
pub type Table = BTreeMap<String, Result<Resolved, String>>;

/// Resolve one binding against the owner's active bundle (the app's own bundle for its own resources).
pub fn grant(app: &str, owner: &str, name: &str, kind: Kind, owner_bundle: Option<&Bundle>) -> Result<Resolved, String> {
    let Some(owner_bundle) = owner_bundle else { return Err(format!("{owner} isn't deployed")) };
    let missing = || format!("{owner} has no {} {name}", kind.word());
    let (share, access) = match kind {
        Kind::Kv => owner_bundle.resources.kv.get(name).map(|g| (g.share.as_ref(), g.access)).ok_or_else(missing)?,
        Kind::Sql => owner_bundle.resources.sql.get(name).map(|g| (g.share.as_ref(), g.access)).ok_or_else(missing)?,
        Kind::Queue => owner_bundle.queues.get(name).map(|q| (q.share.as_ref(), Access::Write)).ok_or_else(missing)?,
    };
    let own = owner == app;
    if !own && !share.is_some_and(|s| s.allows(app)) {
        return Err(format!("{owner} doesn't share its {} {name} with {app}", kind.word()));
    }
    Ok(Resolved { kind, owner: owner.to_owned(), name: name.to_owned(), read_only: !own && access == Access::Read })
}

/// The first required binding that can't resolve, as a deploy error. An optional binding never refuses a deploy.
pub fn refusal(table: &Table, bundle: &Bundle) -> Option<String> {
    table
        .iter()
        .filter(|(name, _)| !bundle.bindings.get(*name).is_some_and(|b| b.optional))
        .find_map(|(name, resolved)| resolved.as_ref().err().map(|e| format!("binding {name}: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bundle(json: &str) -> Bundle {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn a_resource_is_bound_only_where_its_owner_shares_it() {
        let owner = bundle(
            r#"{ "files": {}, "resources": { "kv": { "registry": { "share": "*" }, "private": {}, "catalog": { "share": ["notes"], "access": "read" } } },
                 "queues": { "jobs": { "share": ["notes"] } } }"#,
        );
        let ok = grant("notes", "apps", "registry", Kind::Kv, Some(&owner)).unwrap();
        assert!(!ok.read_only && ok.scope() == "apps.registry");
        assert!(grant("notes", "apps", "catalog", Kind::Kv, Some(&owner)).unwrap().read_only);
        assert!(grant("todos", "apps", "catalog", Kind::Kv, Some(&owner)).unwrap_err().contains("doesn't share"));
        assert!(grant("notes", "apps", "private", Kind::Kv, Some(&owner)).unwrap_err().contains("doesn't share"));
        assert!(grant("notes", "apps", "nope", Kind::Kv, Some(&owner)).unwrap_err().contains("has no KV namespace nope"));
        assert!(grant("notes", "apps", "jobs", Kind::Queue, Some(&owner)).is_ok());
        assert!(grant("todos", "apps", "jobs", Kind::Queue, Some(&owner)).is_err());
        assert!(grant("notes", "apps", "registry", Kind::Kv, None).unwrap_err().contains("isn't deployed"));
        // an app always reaches its own resources, shared or not, with full access
        assert!(!grant("apps", "apps", "private", Kind::Kv, Some(&owner)).unwrap().read_only);
    }

    #[test]
    fn a_bundle_without_resources_or_bindings_keeps_its_revision() {
        let plain = bundle(r#"{ "files": { "main.luau": "return 1" } }"#);
        assert_eq!(serde_json::to_string(&plain).unwrap(), r#"{"entry":"main.luau","files":{"main.luau":"return 1"},"vars":{},"crons":[],"queues":{}}"#);
        let bad = bundle(r#"{ "files": { "main.luau": "" }, "bindings": { "X": { "kv": "a/b", "queue": "a/c" } } }"#);
        assert!(bad.validate().unwrap_err().contains("exactly one"));
        let optional = bundle(r#"{ "files": {}, "bindings": { "APPS": { "kv": "apps/registry", "optional": true }, "DB": { "sql": "x/y" } } }"#);
        let table: Table = [("APPS".to_owned(), Err("apps isn't deployed".to_owned())), ("DB".to_owned(), Err("x isn't deployed".to_owned()))].into();
        assert_eq!(refusal(&table, &optional).as_deref(), Some("binding DB: x isn't deployed"));
    }
}
