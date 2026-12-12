//! A stored revision's named bindings, each resolved or refused (new deployments use URI allowlists instead). The
//! tests check the sharing rules those bindings resolve by (`resource::grant`).

use crate::resource::Resolved;
use std::collections::BTreeMap;

/// Each binding by name: resolved, or why not.
pub type Table = BTreeMap<String, Result<Resolved, String>>;

#[cfg(test)]
mod tests {
    use crate::{
        bundle::{Bundle, Kind},
        resource::grant,
    };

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
        assert!(
            grant("todos", "apps", "catalog", Kind::Kv, Some(&owner)).unwrap_err().contains("doesn't share")
        );
        assert!(
            grant("notes", "apps", "private", Kind::Kv, Some(&owner)).unwrap_err().contains("doesn't share")
        );
        assert!(
            grant("notes", "apps", "nope", Kind::Kv, Some(&owner))
                .unwrap_err()
                .contains("has no KV namespace nope")
        );
        assert!(grant("notes", "apps", "jobs", Kind::Queue, Some(&owner)).is_ok());
        assert!(grant("todos", "apps", "jobs", Kind::Queue, Some(&owner)).is_err());
        assert!(grant("notes", "apps", "registry", Kind::Kv, None).unwrap_err().contains("isn't deployed"));
        // an app always reaches its own resources, shared or not, with full access
        assert!(!grant("apps", "apps", "private", Kind::Kv, Some(&owner)).unwrap().read_only);
    }

    #[test]
    fn a_bundle_without_resources_or_bindings_keeps_its_revision() {
        let plain = bundle(r#"{ "files": { "main.luau": "return 1" } }"#);
        assert_eq!(
            serde_json::to_string(&plain).unwrap(),
            r#"{"entry":"main.luau","files":{"main.luau":"return 1"},"vars":{},"crons":[],"queues":{}}"#
        );
        let historic = bundle(r#"{ "files": { "main.luau": "" }, "bindings": { "X": { "kv": "a/b" } } }"#);
        assert!(historic.validate().unwrap_err().contains("resource_allowlist"));
        assert_eq!(historic.bindings["X"].owner_and_name("c"), Ok((Kind::Kv, "a".to_owned(), "b")));
        // a binding names its owner in its app's namespace
        assert_eq!(historic.bindings["X"].owner_and_name("dev~c"), Ok((Kind::Kv, "dev~a".to_owned(), "b")));
    }
}
