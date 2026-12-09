//! Zero-trust module grants: an app's VM can `require` only the modules it declares (`neocloud.json`'s `"apis"`) and
//! has been granted. This is the catalog of modules `NeoCloud` offers, the scan that finds what code requires, and the
//! rule that decides which declared modules exceed a grant.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

/// A module apps may be granted, with the line the console shows beside its switch.
pub struct Offered {
    pub name: &'static str,
    pub summary: &'static str,
}

const fn module(name: &'static str, summary: &'static str) -> Offered {
    Offered { name, summary }
}

/// Every module `NeoCloud` offers an app, platform modules first. Anything else (`@neoc/compile`, `@neoc/fs`, ...) is never
/// offered and cannot be declared.
pub const OFFERED: &[Offered] = &[
    module("neocloud:http", "Handle HTTP requests and build responses"),
    module("neocloud:kv", "Key-value storage in the app's own and bound namespaces"),
    module("neocloud:cache", "Fast shared cache: strings, hashes and sorted sets"),
    module("neocloud:sql", "SQL in the app's own Postgres schema, and bound databases"),
    module("neocloud:queue", "Send and consume messages on queues"),
    module("neocloud:cron", "Run scheduled work on cron expressions"),
    module("neocloud:env", "Read the app's variables and secrets"),
    module("neocloud:node", "Which node, app and revision is running"),
    module("@neoc/collections", "Sets, deques and other collections"),
    module("@neoc/io", "Standard streams and in-memory readers and writers"),
    module("@neoc/path", "Build and take apart file paths (no file access)"),
    module("@neoc/task", "Run async tasks and wait on them"),
    module("@neoc/time", "Clocks, sleeping and durations"),
    module("@neoc/base64", "Base64 encoding and decoding"),
    module("@neoc/cache", "In-process caches with expiry"),
    module("@neoc/chrono", "Dates, times and time zones"),
    module("@neoc/compress", "gzip, zlib and zstd compression"),
    module("@neoc/crypto", "Encryption, signing and key derivation"),
    module("@neoc/csv", "Read and write CSV"),
    module("@neoc/diff", "Text diffs"),
    module("@neoc/hash", "SHA-2, SHA-3 and other digests"),
    module("@neoc/hex", "Hex encoding and decoding"),
    module("@neoc/hmac", "Keyed message authentication codes"),
    module("@neoc/html", "Parse and query HTML"),
    module("@neoc/http", "Make outgoing HTTP requests to any host"),
    module("@neoc/ini", "Read and write INI files"),
    module("@neoc/json", "JSON handles onto Rust-held documents"),
    module("@neoc/log", "Write leveled log lines"),
    module("@neoc/mime", "MIME types by extension"),
    module("@neoc/pkey", "Public and private key handling"),
    module("@neoc/random", "Random numbers and bytes"),
    module("@neoc/regex", "Regular expressions"),
    module("@neoc/semver", "Semantic versions and ranges"),
    module("@neoc/template", "Text templates"),
    module("@neoc/text", "Text helpers: wrapping, case and similarity"),
    module("@neoc/tracing", "Spans and structured events in the app's logs"),
    module("@neoc/unicode", "Unicode text: graphemes, normalisation, width"),
    module("@neoc/url", "Parse and build URLs"),
    module("@neoc/websocket", "Outgoing WebSocket connections to any host"),
    module("@neoc/yaml", "Read and write YAML (no file or network access)"),
    module(
        "@lute/crypto",
        "Hash digests: SHA-256, SHA-512, SHA-1, MD5 and BLAKE2b (`digest` and `hash` only)",
    ),
];

/// The scope the platform modules are also named under: `@neocloud/http` is `neocloud:http` (decision 041).
const PLATFORM_SCOPE: &str = "@neocloud/";

/// The scope of Lute's native modules, of which only the ones in [`OFFERED`] are ever offered.
pub const LUTE_SCOPE: &str = "@lute/";

/// What follows `scope` in `name` when `name` is written under it in any case of the scope (Luau reads an alias in any
/// case), else `None`.
fn under<'a>(name: &'a str, scope: &str) -> Option<&'a str> {
    name.get(..scope.len())
        .filter(|written| written.eq_ignore_ascii_case(scope))
        .map(|_| &name[scope.len()..])
}

/// The one name a module is stored, granted, required and compared under: **every** check of a name, grants included,
/// goes through this first, so what loads is what was granted.
///
/// - the scope of `@neoc/`, `@neocloud/` and `@lute/` is read in any case, as Luau reads an alias (`@LUTE/crypto` is
///   `@lute/crypto`); the module's own name keeps its case;
/// - `@neocloud/<name>` and `neocloud:<name>` are one platform module, held as `neocloud:<name>`;
/// - a `@neocloud/` name that is no platform module, and any other name, comes back as given (with its scope as
///   canonical as above), so it is refused by name.
pub fn canonical(name: &str) -> Cow<'_, str> {
    let named = neoc_vm_core::modules::canonical(name);
    if let Some(module) = under(&named, PLATFORM_SCOPE) {
        let held = format!("neocloud:{module}");
        return if is_offered(&held) { Cow::Owned(held) } else { named };
    }
    match under(&named, LUTE_SCOPE) {
        Some(module) if !named.starts_with(LUTE_SCOPE) => Cow::Owned(format!("{LUTE_SCOPE}{module}")),
        _ => named,
    }
}

/// Whether `name` is written under `@neocloud/` (a platform module's alias, or a name `NeoCloud` does not provide).
pub fn in_platform_scope(name: &str) -> bool {
    name.get(..PLATFORM_SCOPE.len()).is_some_and(|scope| scope.eq_ignore_ascii_case(PLATFORM_SCOPE))
}

/// Whether `name` is written under `@lute/`, in any case.
pub fn in_lute_scope(name: &str) -> bool {
    name.get(..LUTE_SCOPE.len()).is_some_and(|scope| scope.eq_ignore_ascii_case(LUTE_SCOPE))
}

/// A list of module names as [`canonical`] holds them, for a field that arrives in either spelling (`serde`'s
/// `deserialize_with`).
///
/// # Errors
/// Fails when the input is not a list of strings.
pub fn deserialize_canonical<'de, D>(deserializer: D) -> Result<Vec<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let names: Vec<String> = serde::Deserialize::deserialize(deserializer)?;
    Ok(names.into_iter().map(|name| canonical(&name).into_owned()).collect())
}

/// Whether `NeoCloud` offers `name` among its built-in modules (the catalog above).
pub fn is_offered(name: &str) -> bool {
    OFFERED.iter().any(|offered| offered.name == name)
}

/// The grants `names` stand for, each as [`canonical`] holds it.
pub fn canonical_all(names: &[String]) -> Vec<String> {
    names.iter().map(|name| canonical(name).into_owned()).collect()
}

/// Whether `name` is written like a native module's: a bare name (no namespace). Whether one loads is the node's (none
/// does until an app carries its own in its `.app.ntar`, NEOC-768); the domain only knows the form.
pub fn is_native_name(name: &str) -> bool {
    crate::bundle::valid_name(name)
}

/// `platform` for `neocloud:*`, `neoc` for neoc's own `@neoc/*`, `lute` for `@lute/*`, `native` for a bare name,
/// otherwise the namespace.
pub fn kind(name: &str) -> &str {
    if name.starts_with("@neoc/") {
        return "neoc";
    }
    if name.starts_with(LUTE_SCOPE) {
        return "lute";
    }
    match name.split_once(':') {
        Some(("neocloud", _)) => "platform",
        Some((namespace, _)) => namespace,
        None => "native",
    }
}

/// `Ok` when every name is a built-in module or written like a native one, else a message naming the ones that aren't.
pub fn check_offered<'a>(names: impl IntoIterator<Item = &'a String>) -> Result<(), String> {
    let unknown: Vec<String> = names
        .into_iter()
        .filter(|name| !is_offered(name) && !is_native_name(name))
        .map(|name| format!("`{name}`"))
        .collect();
    match unknown.as_slice() {
        [] => Ok(()),
        [one] => Err(format!("{one} isn't a module NeoCloud offers to apps")),
        several => Err(format!("{} aren't modules NeoCloud offers to apps", several.join(", "))),
    }
}

/// A declared list's problems: a module `NeoCloud` doesn't offer, or one named twice.
pub fn check_declared(declared: &[String]) -> Result<(), String> {
    check_offered(declared).map_err(|e| format!("apis: {e}"))?;
    let mut seen = BTreeSet::new();
    match declared.iter().find(|name| !seen.insert(name.as_str())) {
        Some(twice) => Err(format!("apis: `{twice}` is listed twice")),
        None => Ok(()),
    }
}

/// The declared modules that the granted set doesn't cover, in declared order.
pub fn exceeding(declared: &[String], granted: &BTreeSet<String>) -> Vec<String> {
    declared.iter().filter(|name| !granted.contains(*name)).cloned().collect()
}

/// The offered modules a Luau source `require`s by literal name (see [`neoc_package::literal_requires`]), named as
/// they load ([`canonical`]): `require("@NEOC/json")` needs `@neoc/json`, `require("@LUTE/crypto")` needs `@lute/crypto`.
pub fn required_in(source: &str) -> BTreeSet<String> {
    neoc_package::literal_requires(source)
        .iter()
        .map(|name| canonical(name).into_owned())
        .filter(|name| is_offered(name))
        .collect()
}

/// The offered modules any Luau file of a bundle requires: what an app that predates grants is given.
pub fn required_by(files: &BTreeMap<String, String>) -> BTreeSet<String> {
    files
        .iter()
        .filter(|(path, _)| crate::bundle::is_module(path))
        .flat_map(|(_, source)| required_in(source))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|n| (*n).to_owned()).collect()
    }

    #[test]
    fn the_catalog_has_no_duplicates_and_every_kind_is_known() {
        let names: BTreeSet<_> = OFFERED.iter().map(|o| o.name).collect();
        assert_eq!(names.len(), OFFERED.len());
        assert!(
            OFFERED
                .iter()
                .all(|o| matches!(kind(o.name), "platform" | "neoc" | "lute") && !o.summary.is_empty())
        );
        // of Lute's native modules, only the digests of crypto are on offer (decision 041)
        let lute: Vec<_> = OFFERED.iter().filter(|o| kind(o.name) == "lute").map(|o| o.name).collect();
        assert_eq!(lute, ["@lute/crypto"]);
    }

    #[test]
    fn declared_modules_must_be_offered_and_unique() {
        let ok = |names: &[&str]| check_declared(&names.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>());
        assert!(ok(&["neocloud:http", "@neoc/json"]).is_ok());
        let unknown = ok(&["neocloud:http", "@neoc/compile", "@neoc/fs"]).unwrap_err();
        assert!(
            unknown.contains("`@neoc/compile`")
                && unknown.contains("`@neoc/fs`")
                && unknown.contains("aren't modules")
                && !unknown.contains("http"),
            "{unknown}"
        );
        // a bare name is a native module's: whether it is installed is for a node to say
        assert!(ok(&["hello_native"]).is_ok() && ok(&["not a name"]).is_err());
        assert_eq!(kind("hello_native"), "native");
        assert_eq!((kind("@neoc/json"), kind("neocloud:kv"), kind("acme:x")), ("neoc", "platform", "acme"));
        assert!(ok(&["@neoc/json", "@neoc/json"]).unwrap_err().contains("listed twice"));
    }

    #[test]
    fn a_platform_module_is_named_either_way_and_held_as_neocloud_colon() {
        for (written, held) in [
            ("@neocloud/http", "neocloud:http"),
            ("@NeoCloud/kv", "neocloud:kv"),
            ("@NEOCLOUD/node", "neocloud:node"),
            ("neocloud:http", "neocloud:http"),
            ("@neoc/json", "@neoc/json"),
            ("@lute/crypto", "@lute/crypto"),
            ("@LUTE/crypto", "@lute/crypto"),
            ("@Lute/process", "@lute/process"),
            ("@lute/Crypto", "@lute/Crypto"),
            ("@NEOC/json", "@neoc/json"),
            // not a platform module: as given, so it is refused by name
            ("@neocloud/nope", "@neocloud/nope"),
            ("@neocloud/", "@neocloud/"),
            ("@neocloud", "@neocloud"),
            ("@né/x", "@né/x"),
        ] {
            assert_eq!(canonical(written), held, "{written}");
        }
        assert!(is_offered(&canonical("@neocloud/http")) && !is_offered(&canonical("@neocloud/nope")));
        assert!(in_platform_scope("@NeoCloud/nope") && !in_platform_scope("neocloud:http"));
        assert!(in_lute_scope("@LUTE/process") && !in_lute_scope("@lutes/process"));
        let both = ["neocloud:http".to_owned(), "@neocloud/http".to_owned()];
        assert_eq!(canonical_all(&both), ["neocloud:http", "neocloud:http"]);
        // declared in both spellings is declared twice
        assert!(check_declared(&canonical_all(&both)).unwrap_err().contains("listed twice"));
        assert!(
            check_declared(&["@neocloud/http".to_owned()]).is_err(),
            "only the held form is valid unparsed"
        );
        assert!(check_offered(&["@neocloud/nope".to_owned()]).unwrap_err().contains("`@neocloud/nope`"));
        assert_eq!(kind("@lute/crypto"), "lute");
    }

    #[test]
    fn a_manifest_names_platform_modules_either_way() {
        #[derive(serde::Deserialize)]
        struct Manifest {
            #[serde(deserialize_with = "deserialize_canonical")]
            apis: Vec<String>,
        }
        let parsed: Manifest =
            serde_json::from_str(r#"{"apis":["@neocloud/http","neocloud:kv","@neoc/json","@lute/crypto"]}"#)
                .unwrap();
        assert_eq!(parsed.apis, ["neocloud:http", "neocloud:kv", "@neoc/json", "@lute/crypto"]);
        assert!(serde_json::from_str::<Manifest>(r#"{"apis":"@neocloud/http"}"#).is_err());
    }

    #[test]
    fn what_exceeds_a_grant_is_the_declared_modules_not_granted() {
        let declared = vec!["neocloud:http".to_owned(), "neocloud:kv".to_owned(), "@neoc/json".to_owned()];
        assert_eq!(exceeding(&declared, &set(&["neocloud:http"])), ["neocloud:kv", "@neoc/json"]);
        assert!(
            exceeding(&declared, &set(&["@neoc/json", "neocloud:kv", "neocloud:http", "@neoc/time"]))
                .is_empty()
        );
        assert!(exceeding(&[], &set(&[])).is_empty());
    }

    #[test]
    fn a_scan_finds_literal_requires_of_offered_modules() {
        let source = r#"
local http = require("neocloud:http")
local json = require('@neoc/json')
local time = require  "@neoc/time"
local spaced = require( "@neoc/regex" )
local own = require("@neoc/compile")        -- never offered
local dynamic = require("neocloud:" .. name)
local lookalike = my_require("@neoc/csv")
local field = obj.require("@neoc/hex")
local alias = require("@neocloud/kv")
local lute = require("@lute/crypto")
local upper = require("@LUTE/crypto")
local never = require("@lute/process")      -- never offered
local nope = require("@neocloud/nope")      -- not a platform module
"#;
        assert_eq!(
            required_in(source),
            set(&["neocloud:http", "@neoc/json", "@neoc/time", "@neoc/regex", "neocloud:kv", "@lute/crypto"])
        );
        assert!(required_in("return 1").is_empty());
        assert!(required_in("require(").is_empty() && required_in("require(\"unterminated").is_empty());
    }

    #[test]
    fn a_bundle_scan_reads_luau_files_only() {
        let files: BTreeMap<String, String> = [
            ("main.luau", r#"local kv = require("neocloud:kv")"#),
            ("lib/util.luau", r#"return require("@neoc/json")"#),
            ("public/app.js", r#"require("@neoc/csv")"#),
        ]
        .iter()
        .map(|(p, s)| ((*p).to_owned(), (*s).to_owned()))
        .collect();
        assert_eq!(required_by(&files), set(&["neocloud:kv", "@neoc/json"]));
    }

    #[test]
    fn a_scope_written_in_another_case_is_the_module_it_loads() {
        // Luau takes `@NEOC/json` as `@neoc/json`, so the scan must too
        let source = r#"local json = require("@NEOC/json"); local time = require("@Neoc/time"); require("@NEOC/compile")"#;
        assert_eq!(required_in(source), set(&["@neoc/json", "@neoc/time"]));
        // so must the grants a template or a rollback is given: Lute's crypto and the platform's alias, in any case
        let source = r#"require("@LUTE/crypto"); require("@Lute/process"); require("@NeoCloud/kv"); require("@lute/Crypto")"#;
        assert_eq!(required_in(source), set(&["@lute/crypto", "neocloud:kv"]));
        // a revision written so, rolled back after `@neoc/time` was revoked, needs it again: it is held, not activated
        let files: BTreeMap<String, String> =
            [("main.luau".to_owned(), r#"return require("@Neoc/time")"#.to_owned())].into_iter().collect();
        let needed: Vec<String> = required_by(&files).into_iter().collect();
        assert_eq!(exceeding(&needed, &set(&["@neoc/json"])), ["@neoc/time"]);
    }
}
