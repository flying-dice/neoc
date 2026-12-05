//! Zero-trust module grants: an app's VM can `require` only the modules it declares (`neocloud.json`'s `"apis"`) and
//! has been granted. This is the catalog of modules `NeoCloud` offers, the scan that finds what code requires, and the
//! rule that decides which declared modules exceed a grant.

use std::collections::{BTreeMap, BTreeSet};

/// A module apps may be granted, with the line the console shows beside its switch.
pub struct Offered {
    pub name: &'static str,
    pub summary: &'static str,
}

const fn module(name: &'static str, summary: &'static str) -> Offered {
    Offered { name, summary }
}

/// Every module `NeoCloud` offers an app, platform modules first. Anything else (`lib:compile`, `std:fs`, ...) is never
/// offered and cannot be declared.
pub const OFFERED: &[Offered] = &[
    module("neocloud:http", "Handle HTTP requests and build responses"),
    module("neocloud:kv", "Key-value storage in the app's own and bound namespaces"),
    module("neocloud:cache", "Fast shared cache: strings, hashes and sorted sets"),
    module("neocloud:sql", "SQL in the app's own Postgres schema, and bound databases"),
    module("neocloud:queue", "Send and consume messages on queues"),
    module("neocloud:cron", "Run scheduled work on cron expressions"),
    module("neocloud:env", "Read the app's variables and secrets"),
    module("neocloud:node", "Which node is serving, and the platform's limits"),
    module("std:collections", "Sets, deques and other collections"),
    module("std:io", "Standard streams and in-memory readers and writers"),
    module("std:path", "Build and take apart file paths (no file access)"),
    module("std:task", "Run async tasks and wait on them"),
    module("std:time", "Clocks, sleeping and durations"),
    module("lib:base64", "Base64 encoding and decoding"),
    module("lib:cache", "In-process caches with expiry"),
    module("lib:chrono", "Dates, times and time zones"),
    module("lib:compress", "gzip, zlib and zstd compression"),
    module("lib:crypto", "Encryption, signing and key derivation"),
    module("lib:csv", "Read and write CSV"),
    module("lib:diff", "Text diffs"),
    module("lib:hash", "SHA-2, SHA-3 and other digests"),
    module("lib:hex", "Hex encoding and decoding"),
    module("lib:hmac", "Keyed message authentication codes"),
    module("lib:html", "Parse and query HTML"),
    module("lib:http", "Make outgoing HTTP requests to any host"),
    module("lib:ini", "Read and write INI files"),
    module("lib:json", "JSON handles onto Rust-held documents"),
    module("lib:log", "Write leveled log lines"),
    module("lib:mime", "MIME types by extension"),
    module("lib:pkey", "Public and private key handling"),
    module("lib:random", "Random numbers and bytes"),
    module("lib:regex", "Regular expressions"),
    module("lib:semver", "Semantic versions and ranges"),
    module("lib:template", "Text templates"),
    module("lib:text", "Text helpers: wrapping, case and similarity"),
    module("lib:tracing", "Spans and structured events in the app's logs"),
    module("lib:unicode", "Unicode text: graphemes, normalisation, width"),
    module("lib:url", "Parse and build URLs"),
    module("lib:websocket", "Outgoing WebSocket connections to any host"),
    module("vnd:jsonschema", "Validate JSON against a JSON Schema"),
    module("vnd:quick_xml", "Read and write XML"),
    module("vnd:serde_json", "Parse and print JSON text"),
    module("vnd:serde_yaml", "Read and write YAML"),
    module("vnd:toml", "Read and write TOML"),
];

/// Whether `NeoCloud` offers `name` among its built-in modules (the catalog above).
pub fn is_offered(name: &str) -> bool {
    OFFERED.iter().any(|offered| offered.name == name)
}

/// Whether `name` is written like a native module's: a bare name (no namespace). Which native modules exist is the
/// node operator's (the node's `LUA_CPATH`), so a node decides whether one is installed; the domain only knows the form.
pub fn is_native_name(name: &str) -> bool {
    crate::bundle::valid_name(name)
}

/// `platform` for `neocloud:*`, `native` for a bare name, otherwise the namespace (`std`, `lib`, `vnd`).
pub fn kind(name: &str) -> &str {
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

/// The offered modules a Luau source `require`s by literal name (see [`neoc_package::literal_requires`]).
pub fn required_in(source: &str) -> BTreeSet<String> {
    neoc_package::literal_requires(source).into_iter().filter(|name| is_offered(name)).collect()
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
                .all(|o| matches!(kind(o.name), "platform" | "std" | "lib" | "vnd") && !o.summary.is_empty())
        );
    }

    #[test]
    fn declared_modules_must_be_offered_and_unique() {
        let ok = |names: &[&str]| check_declared(&names.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>());
        assert!(ok(&["neocloud:http", "lib:json"]).is_ok());
        let unknown = ok(&["neocloud:http", "lib:compile", "std:fs"]).unwrap_err();
        assert!(
            unknown.contains("`lib:compile`")
                && unknown.contains("`std:fs`")
                && unknown.contains("aren't modules")
                && !unknown.contains("http"),
            "{unknown}"
        );
        // a bare name is a native module's: whether it is installed is for a node to say
        assert!(ok(&["hello_native"]).is_ok() && ok(&["not a name"]).is_err());
        assert_eq!(kind("hello_native"), "native");
        assert!(ok(&["lib:json", "lib:json"]).unwrap_err().contains("listed twice"));
    }

    #[test]
    fn what_exceeds_a_grant_is_the_declared_modules_not_granted() {
        let declared = vec!["neocloud:http".to_owned(), "neocloud:kv".to_owned(), "lib:json".to_owned()];
        assert_eq!(exceeding(&declared, &set(&["neocloud:http"])), ["neocloud:kv", "lib:json"]);
        assert!(
            exceeding(&declared, &set(&["lib:json", "neocloud:kv", "neocloud:http", "std:time"])).is_empty()
        );
        assert!(exceeding(&[], &set(&[])).is_empty());
    }

    #[test]
    fn a_scan_finds_literal_requires_of_offered_modules() {
        let source = r#"
local http = require("neocloud:http")
local json = require('lib:json')
local time = require  "std:time"
local spaced = require( "lib:regex" )
local own = require("lib:compile")        -- never offered
local dynamic = require("neocloud:" .. name)
local lookalike = my_require("lib:csv")
local field = obj.require("lib:hex")
"#;
        assert_eq!(required_in(source), set(&["neocloud:http", "lib:json", "std:time", "lib:regex"]));
        assert!(required_in("return 1").is_empty());
        assert!(required_in("require(").is_empty() && required_in("require(\"unterminated").is_empty());
    }

    #[test]
    fn a_bundle_scan_reads_luau_files_only() {
        let files: BTreeMap<String, String> = [
            ("main.luau", r#"local kv = require("neocloud:kv")"#),
            ("lib/util.luau", r#"return require("lib:json")"#),
            ("public/app.js", r#"require("lib:csv")"#),
        ]
        .iter()
        .map(|(p, s)| ((*p).to_owned(), (*s).to_owned()))
        .collect();
        assert_eq!(required_by(&files), set(&["neocloud:kv", "lib:json"]));
    }
}
