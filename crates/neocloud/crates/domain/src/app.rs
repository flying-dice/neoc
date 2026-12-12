//! An app's identity: its name, and the namespace it is in (decision 043). Inside a node an app in a namespace is the
//! one string `<namespace>~<app>`, its **qualified name**, and an app in the default namespace is its bare name, so
//! storage, announcements, pools and caches take the qualified name unchanged. `~` can't appear in an app name, so the
//! mapping can't collide.
//!
//! What an app writes (resource URI owners, share lists, allowlist patterns) is relative to its own namespace:
//! [`sibling`] qualifies a bare name with the namespace of the app that wrote it.

use crate::bundle::{Bundle, valid_app};
use std::fmt;

/// Between a namespace and an app's name in a qualified name.
pub const SEPARATOR: char = '~';

/// Postgres cuts identifiers at 63 bytes, so a longer role name could make two databases one.
pub const MAX_ROLE: usize = 63;

/// The message every seam shows for a name that isn't an app's.
const BAD_APP: &str = "use a lowercase app name (letters, digits, inner hyphens), or <namespace>~<app> for an app in a \
                       namespace (a namespace is 1-16 lowercase letters and digits, starting with a letter)";

/// An app, by its namespace (`None`: the default namespace) and its bare name.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AppId {
    namespace: Option<String>,
    name: String,
}

impl AppId {
    /// Read a bare name (the default namespace) or a qualified one (`<namespace>~<app>`).
    pub fn parse(text: &str) -> Result<Self, &'static str> {
        check(text)?;
        let (namespace, name) = text.split_once(SEPARATOR).map_or((None, text), |(n, name)| (Some(n), name));
        Ok(Self { namespace: namespace.map(str::to_owned), name: name.to_owned() })
    }

    /// The app `name` in `namespace` (`None` or `""`: the default namespace).
    pub fn new(namespace: Option<&str>, name: &str) -> Result<Self, &'static str> {
        let namespace = namespace.filter(|n| !n.is_empty());
        if !valid_app(name) || namespace.is_some_and(|n| !valid_namespace(n)) {
            return Err(BAD_APP);
        }
        Ok(Self { namespace: namespace.map(str::to_owned), name: name.to_owned() })
    }

    /// The namespace, `None` for the default one.
    pub fn namespace(&self) -> Option<&str> {
        self.namespace.as_deref()
    }

    /// The bare name, what the app itself sees.
    pub fn name(&self) -> &str {
        &self.name
    }
}

impl fmt::Display for AppId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.namespace {
            Some(namespace) => write!(f, "{namespace}{SEPARATOR}{}", self.name),
            None => f.write_str(&self.name),
        }
    }
}

/// `Ok` for a bare or qualified app name, else the one message every seam shows for it.
pub fn check(text: &str) -> Result<(), &'static str> {
    if valid(text) { Ok(()) } else { Err(BAD_APP) }
}

/// Whether `text` is a bare or qualified app name, read in place: a request's path checks it this way, allocating nothing.
pub fn valid(text: &str) -> bool {
    match text.split_once(SEPARATOR) {
        Some((namespace, name)) => valid_namespace(namespace) && valid_app(name),
        None => valid_app(text),
    }
}

/// A namespace: 1–16 lowercase letters and digits, starting with a letter.
pub fn valid_namespace(namespace: &str) -> bool {
    namespace.len() <= 16
        && namespace.bytes().next().is_some_and(|b| b.is_ascii_lowercase())
        && namespace.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}

/// The namespace of a qualified name (`""` for the default namespace).
pub fn namespace_of(app: &str) -> &str {
    app.split_once(SEPARATOR).map_or("", |(namespace, _)| namespace)
}

/// The bare name of a qualified name: what the app is called inside its namespace.
pub fn bare(app: &str) -> &str {
    app.split_once(SEPARATOR).map_or(app, |(_, name)| name)
}

/// `name` qualified with `namespace` (`""`: the default namespace, where the name stays bare).
pub fn qualify(namespace: &str, name: &str) -> String {
    if namespace.is_empty() { name.to_owned() } else { format!("{namespace}{SEPARATOR}{name}") }
}

/// The app that `app` (qualified) means by `name`, a bare name it wrote: `name` in `app`'s namespace.
pub fn sibling(app: &str, name: &str) -> String {
    qualify(namespace_of(app), name)
}

/// `text` as `app` (qualified) may be shown it: every name of `app`'s namespace bare. An app never learns its namespace,
/// so what another app's load or call failure says (`dev~tools@<revision> failed to load`) reaches it as
/// `tools@<revision> failed to load`. `~` is never in a bare name, so nothing else changes.
pub fn shown_to(app: &str, text: &str) -> String {
    let namespace = namespace_of(app);
    if namespace.is_empty() { text.to_owned() } else { text.replace(&format!("{namespace}{SEPARATOR}"), "") }
}

/// Whether two qualified names are in one namespace.
pub fn same_namespace(a: &str, b: &str) -> bool {
    namespace_of(a) == namespace_of(b)
}

/// The Postgres role (and schema) of a SQL scope: the app's own database (its qualified name) or a named one
/// (`<app>.<name>`), as `nc_app_<scope>` with hyphens as underscores. Still one-to-one: a bare app name has no `_`
/// and no `~`, and the role is always quoted, so `~` and `.` stay as they are.
pub fn sql_role(scope: &str) -> String {
    format!("nc_app_{}", scope.replace('-', "_"))
}

/// Refuse a deploy whose SQL roles Postgres would cut: the app's own, and the role of each named database it declares.
pub fn check_sql_roles(app: &str, bundle: &Bundle) -> Result<(), String> {
    let scopes = std::iter::once(app.to_owned()).chain(
        bundle
            .resources
            .sql
            .keys()
            .filter(|name| *name != crate::resource::DEFAULT)
            .map(|name| format!("{app}.{name}")),
    );
    for scope in scopes {
        let role = sql_role(&scope);
        if role.len() > MAX_ROLE {
            return Err(format!(
                "the SQL role {role} would be {} bytes, more than the {MAX_ROLE} Postgres allows: shorten the namespace, \
                 the app's name or the database's name",
                role.len()
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bare_name_is_the_default_namespace_and_a_qualified_one_round_trips() {
        let plain = AppId::parse("notes").unwrap();
        assert_eq!((plain.namespace(), plain.name(), plain.to_string()), (None, "notes", "notes".to_owned()));
        let dev = AppId::parse("dev~notes").unwrap();
        assert_eq!(
            (dev.namespace(), dev.name(), dev.to_string()),
            (Some("dev"), "notes", "dev~notes".to_owned())
        );
        assert_eq!(AppId::new(Some(""), "notes"), Ok(plain.clone()));
        assert_ne!(plain, dev);
        assert_eq!((namespace_of("dev~notes"), bare("dev~notes")), ("dev", "notes"));
        assert_eq!((namespace_of("notes"), bare("notes")), ("", "notes"));
    }

    #[test]
    fn a_namespace_is_one_to_sixteen_lowercase_letters_and_digits_starting_with_a_letter() {
        for good in ["a", "dev", "prod2", "abcdefghijklmnop"] {
            assert!(valid_namespace(good), "{good}");
            assert!(check(&format!("{good}~notes")).is_ok(), "{good}");
        }
        for bad in ["", "Dev", "2dev", "de-v", "de_v", "abcdefghijklmnopq", "dév"] {
            assert!(!valid_namespace(bad), "{bad}");
            assert!(check(&format!("{bad}~notes")).is_err(), "{bad}");
        }
        for bad in ["dev~", "~notes", "dev~Notes", "dev~a~b", "dev~-x", "notes~"] {
            assert!(check(bad).unwrap_err().contains("<namespace>~<app>"), "{bad}");
        }
    }

    #[test]
    fn what_an_app_is_shown_names_its_namespace_s_apps_bare() {
        assert_eq!(
            shown_to("dev~notes", "dev~tools@abc failed to load: dev~tools"),
            "tools@abc failed to load: tools"
        );
        assert_eq!(shown_to("notes", "dev~tools failed"), "dev~tools failed");
    }

    #[test]
    fn the_borrowed_check_agrees_with_parsing() {
        for text in [
            "notes",
            "dev~notes",
            "abcdefghijklmnop~x",
            "",
            "~notes",
            "dev~",
            "Dev~notes",
            "dev~a~b",
            "2dev~x",
            "notes-",
            "dev~-x",
            "a~b",
            "abcdefghijklmnopq~x",
        ] {
            assert_eq!(valid(text), AppId::parse(text).is_ok(), "{text}");
            assert_eq!(check(text).is_ok(), valid(text), "{text}");
        }
    }

    #[test]
    fn names_an_app_writes_are_qualified_with_its_own_namespace() {
        assert_eq!(sibling("dev~notes", "apps"), "dev~apps");
        assert_eq!(sibling("notes", "apps"), "apps");
        assert!(same_namespace("dev~a", "dev~b") && same_namespace("a", "b"));
        assert!(!same_namespace("dev~a", "a") && !same_namespace("dev~a", "qa~a"));
        assert_eq!(qualify("", "x"), "x");
    }

    #[test]
    fn sql_roles_stay_one_to_one_and_are_refused_past_sixty_three_bytes() {
        assert_eq!(sql_role("dev~my-app"), "nc_app_dev~my_app");
        assert_eq!(sql_role("my-app.my-db"), "nc_app_my_app.my_db");
        // the default app `dev-x` and `x` in `dev` don't meet
        assert_ne!(sql_role("dev-x"), sql_role("dev~x"));
        let bundle = |sql: &str| -> Bundle {
            serde_json::from_str(&format!(r#"{{"files":{{}},"resources":{{"sql":{sql}}}}}"#)).unwrap()
        };
        let none = bundle("{}");
        let longest = "a".repeat(48);
        assert!(check_sql_roles(&longest, &none).is_ok());
        let qualified = format!("abcdefghijklmnop~{longest}");
        let refused = check_sql_roles(&qualified, &none).unwrap_err();
        assert!(refused.contains("72 bytes") && refused.contains("63"), "{refused}");
        let named = bundle(&format!(r#"{{"{}":{{}}}}"#, "d".repeat(48)));
        assert!(check_sql_roles("dev~notes", &named).unwrap_err().contains("nc_app_dev~notes.ddd"));
        assert!(check_sql_roles("dev~notes", &bundle(r#"{"ledger":{}}"#)).is_ok());
    }
}
