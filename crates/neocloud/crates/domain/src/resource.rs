//! Canonical resource addresses and consumer-side allowlists.
//!
//! An app writes URIs, shares and allowlist patterns with bare app names, relative to its own namespace (decision
//! 043): [`Uri::within`] qualifies a URI for lookup, the allowlist is matched on the URI as written, and [`grant`] lets
//! a share reach only apps of the owner's namespace.

use crate::{
    app,
    bundle::{Access, Bundle, Grant, Kind, Share, valid_app, valid_name},
};

/// The implicit KV namespace and SQL database keep their original storage scope.
pub const DEFAULT: &str = "@default";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Uri {
    pub kind: Kind,
    pub owner: String,
    pub name: String,
}

impl Uri {
    pub fn parse(text: &str) -> Result<Self, String> {
        let (kind, owner, name) = parts(text)?;
        if !valid_app(owner) || !(valid_name(name) || implicit(kind, name)) {
            return Err(format!("{text}: expected a concrete resource URI"));
        }
        Ok(Self { kind, owner: owner.to_owned(), name: name.to_owned() })
    }

    /// This URI, as `app` (qualified) wrote it, with its owner qualified in `app`'s namespace: the resource it means.
    #[must_use]
    pub fn within(&self, app: &str) -> Self {
        Self { kind: self.kind, owner: app::sibling(app, &self.owner), name: self.name.clone() }
    }

    /// The URI as the app wrote it, with its owner's bare name: what an app is shown.
    pub fn shown(&self) -> String {
        format!("{}://{}/{}", self.kind.scheme(), app::bare(&self.owner), self.name)
    }
}

impl std::fmt::Display for Uri {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}://{}/{}", self.kind.scheme(), self.owner, self.name)
    }
}

pub fn implicit(kind: Kind, name: &str) -> bool {
    name == DEFAULT && matches!(kind, Kind::Kv | Kind::Sql)
}

pub fn check_pattern(pattern: &str) -> Result<(), String> {
    let (kind, owner, name) = parts(pattern)?;
    let wildcard = |c| matches!(c, '*' | '?');
    let glob = |segment: &str, character: fn(char) -> bool| {
        segment.len() <= 96
            && segment.contains(wildcard)
            && segment.chars().all(|c| character(c) || wildcard(c))
    };
    if !(valid_app(owner) || glob(owner, |c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'))
        || !(valid_name(name)
            || implicit(kind, name)
            || glob(name, |c| c.is_ascii_alphanumeric() || c == '-' || c == '_'))
    {
        return Err(format!("{pattern}: invalid resource allowlist pattern"));
    }
    Ok(())
}

pub fn matches(pattern: &str, uri: &Uri) -> bool {
    parts(pattern).is_ok_and(|(kind, owner, name)| {
        kind == uri.kind
            && glob_matches(owner.as_bytes(), uri.owner.as_bytes())
            && glob_matches(name.as_bytes(), uri.name.as_bytes())
    })
}

/// Does this permission of `consumer` (qualified) name the provider (qualified), regardless of which resources it
/// currently exports? A pattern only ever names apps of the consumer's namespace.
pub fn matches_provider(pattern: &str, consumer: &str, provider: &str) -> bool {
    app::same_namespace(consumer, provider)
        && parts(pattern)
            .is_ok_and(|(_, owner, _)| glob_matches(owner.as_bytes(), app::bare(provider).as_bytes()))
}

fn parts(text: &str) -> Result<(Kind, &str, &str), String> {
    let invalid =
        || format!("{text}: expected kv://, sql://, queue:// or ipc:// followed by <app>/<resource>");
    let (scheme, address) = text.split_once("://").ok_or_else(invalid)?;
    let kind = match scheme {
        "kv" => Kind::Kv,
        "sql" => Kind::Sql,
        "queue" => Kind::Queue,
        "ipc" => Kind::Ipc,
        _ => return Err(invalid()),
    };
    let (owner, name) = address.split_once('/').ok_or_else(invalid)?;
    if owner.is_empty() || name.is_empty() || name.contains('/') {
        return Err(invalid());
    }
    Ok((kind, owner, name))
}

fn glob_matches(mut pattern: &[u8], mut value: &[u8]) -> bool {
    let mut star = None;
    while let Some((&byte, rest)) = value.split_first() {
        match pattern.split_first() {
            Some((&b'*', suffix)) => {
                star = Some((suffix, value));
                pattern = suffix;
            }
            Some((&letter, suffix)) if letter == byte || letter == b'?' => {
                pattern = suffix;
                value = rest;
            }
            _ => match star {
                Some((suffix, [_, rest @ ..])) => {
                    star = Some((suffix, rest));
                    pattern = suffix;
                    value = rest;
                }
                _ => return false,
            },
        }
    }
    pattern.iter().all(|&byte| byte == b'*')
}

/// A resource approved for use by this consumer.
#[derive(Clone, Debug)]
pub struct Resolved {
    pub uri: Uri,
    /// The owner shared it with `"access": "read"`.
    pub read_only: bool,
}

impl Resolved {
    /// The scope a named KV namespace or SQL database is kept under: `<owner>.<name>`. App and resource names have
    /// no dots, so it can't collide with an app's default scope (its bare name) or another resource's.
    pub fn scope(&self) -> String {
        if implicit(self.uri.kind, &self.uri.name) {
            self.uri.owner.clone()
        } else {
            format!("{}.{}", self.uri.owner, self.uri.name)
        }
    }
}

fn namespace(grant: Option<&Grant>, implicit: bool) -> Option<(Option<&Share>, Access)> {
    grant.map(|g| (g.share.as_ref(), g.access)).or_else(|| implicit.then_some((None, Access::Write)))
}

/// Authorize one resource of `owner` for `app` against the owner's active bundle (the app's own bundle for its own
/// resources). Both names are qualified; a share names apps of the owner's namespace, so it never reaches another
/// namespace. The reasons name both apps bare, as the consumer wrote them.
pub fn grant(
    app: &str,
    owner: &str,
    name: &str,
    kind: Kind,
    owner_bundle: Option<&Bundle>,
) -> Result<Resolved, String> {
    let shown = app::bare(owner);
    let Some(owner_bundle) = owner_bundle else { return Err(format!("{shown} isn't deployed")) };
    let missing = || format!("{shown} has no {} {name}", kind.word());
    let implicit = implicit(kind, name);
    let own = owner == app;
    let (share, access) = match kind {
        Kind::Kv => namespace(owner_bundle.resources.kv.get(name), implicit).ok_or_else(missing)?,
        Kind::Sql => namespace(owner_bundle.resources.sql.get(name), implicit).ok_or_else(missing)?,
        Kind::Queue => owner_bundle
            .queues
            .get(name)
            .map(|q| (q.share.as_ref(), Access::Write))
            .or_else(|| own.then_some((None, Access::Write)))
            .ok_or_else(missing)?,
        Kind::Ipc => {
            owner_bundle.exports.get(name).map(|f| (f.share.as_ref(), Access::Write)).ok_or_else(missing)?
        }
    };
    let shared = app::same_namespace(app, owner) && share.is_some_and(|s| s.allows(app::bare(app)));
    if !own && !shared {
        return Err(format!("{shown} doesn't share its {} {name} with {}", kind.word(), app::bare(app)));
    }
    Ok(Resolved {
        uri: Uri { kind, owner: owner.to_owned(), name: name.to_owned() },
        read_only: !own && access == Access::Read,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_match_only_canonical_addresses_in_their_scheme() {
        let tool = Uri::parse("ipc://notes/tools_create").unwrap();
        assert!(check_pattern("ipc://*/tools_*").is_ok());
        assert!(matches("ipc://*/tools_*", &tool));
        assert!(matches("ipc://n?tes/t*o*s_*", &tool));
        assert!(!matches("kv://*/tools_*", &tool));
        assert!(!matches("ipc://*/tools_?", &tool));
        for bad in [
            "ipc://*/tool",
            "ipc://notes/group/f",
            "ipc://Notes/f",
            "ipc://notes/%66",
            "ipc://notes/f?x",
            "ipc://notes/@default",
        ] {
            assert!(Uri::parse(bad).is_err(), "{bad}");
        }
        for bad in ["*://notes/tool", "ipc://*/a/b", "kv://notes/[ab]", "kv://notes/"] {
            assert!(check_pattern(bad).is_err(), "{bad}");
        }
        assert!(matches("kv://notes/*", &Uri::parse("kv://notes/@default").unwrap()));
    }

    #[test]
    fn an_app_names_resources_within_its_own_namespace() {
        let written = Uri::parse("kv://apps/registry").unwrap();
        assert!(Uri::parse("kv://dev~apps/registry").is_err(), "an app can't name another namespace");
        let meant = written.within("dev~agents");
        assert_eq!((meant.owner.as_str(), meant.shown()), ("dev~apps", "kv://apps/registry".to_owned()));
        assert_eq!(written.within("agents"), written);
        // allowlists match what the app wrote, and name providers of its own namespace only
        assert!(matches("kv://apps/*", &written));
        assert!(matches_provider("kv://ap*/*", "dev~agents", "dev~apps"));
        assert!(!matches_provider("kv://ap*/*", "dev~agents", "apps"));
        assert!(!matches_provider("kv://ap*/*", "agents", "dev~apps"));
        assert!(matches_provider("kv://ap*/*", "agents", "apps"));
    }

    #[test]
    fn a_share_reaches_only_apps_of_the_owners_namespace() {
        let owner: Bundle = serde_json::from_str(
            r#"{ "files": {}, "resources": { "kv": { "registry": { "share": "*" }, "catalog": { "share": ["agents"] } } } }"#,
        )
        .unwrap();
        // in `dev`, "*" is every app of `dev`, and ["agents"] is `dev~agents`
        assert!(grant("dev~notes", "dev~apps", "registry", Kind::Kv, Some(&owner)).is_ok());
        assert!(grant("dev~agents", "dev~apps", "catalog", Kind::Kv, Some(&owner)).is_ok());
        let resolved = grant("dev~agents", "dev~apps", "registry", Kind::Kv, Some(&owner)).unwrap();
        assert_eq!(resolved.scope(), "dev~apps.registry");
        for (consumer, owner_name) in
            [("notes", "dev~apps"), ("agents", "dev~apps"), ("qa~agents", "dev~apps"), ("dev~agents", "apps")]
        {
            let refused = grant(consumer, owner_name, "catalog", Kind::Kv, Some(&owner)).unwrap_err();
            assert!(refused.contains("doesn't share"), "{consumer} -> {owner_name}: {refused}");
            assert!(!refused.contains('~'), "an app is shown bare names: {refused}");
        }
        assert!(grant("qa~notes", "dev~apps", "registry", Kind::Kv, Some(&owner)).is_err());
        // an app's own resources, in a namespace too
        assert_eq!(
            grant("dev~apps", "dev~apps", "@default", Kind::Kv, Some(&owner)).unwrap().scope(),
            "dev~apps"
        );
        assert_eq!(
            grant("dev~notes", "dev~apps", "registry", Kind::Kv, None).unwrap_err(),
            "apps isn't deployed"
        );
    }
}
