//! Admitting a sealed app (`<name>-<version>-<target>.app.ntar`, neoc's decision 041) to a node: the one check, before any
//! of the app's code runs, and what a node keeps of an admitted app.
//!
//! The format, its canonical reader and the check every runtime makes (target, native ABI, the built-in modules the app
//! needs) are `neoc-package`'s, shared with `neoc run` ([`neoc_package::ntar`]). This module adds only what is
//! `NeoCloud`'s: the node is the [`Host`], the built-in modules an app may require are the ones the node offers
//! ([`apis::OFFERED`]), and the names an app asks to be granted are either of those or a native library the archive
//! carries (a bare name that is the library's own file name, so a grant is tied to a validated file).
//!
//! An admitted app becomes a [`Bundle`] (the Luau and `public/` text, the entry, the declared modules, the settings of a
//! carried `neocloud.json` and an [`NtarInfo`]) plus the archive itself in its canonical, uncompressed form. The info names the archive's digest, so a
//! revision's id changes with the artifact and a node reloading it can prove it holds the same bytes.

use crate::{
    apis,
    bundle::{Bundle, is_module, valid_name},
    token::sha256_hex,
};
use neoc_package::{
    MAX_ENTRIES, MAX_FILES,
    ntar::{App, Catalog, Host, LABEL, NtarError, Provider, Target, looks_native},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read as _;

/// The app's own `NeoCloud` settings, when its archive carries them (a project's `neocloud.json`, as a folder deploy reads it).
pub const SETTINGS: &str = "neocloud.json";

/// One native library an app carries: where it is in the archive and the sha256 of its bytes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NativeFile {
    pub path: String,
    pub sha256: String,
}

/// What a revision records of the `.app.ntar` it came from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NtarInfo {
    /// The sha256 of the canonical (uncompressed) archive: the same app whether it was sent compressed or not.
    pub digest: String,
    /// The project's name and version, from the archive's label.
    pub name: String,
    pub version: String,
    /// The target the archive was sealed for and the native ABI it was built against.
    pub target: String,
    pub abi: String,
    /// The native libraries it carries, by the name an operator grants (the library's file name without its extension
    /// and without the `lib` cargo adds), each tied to the file it names.
    pub native: BTreeMap<String, NativeFile>,
}

/// An app that passed admission.
#[derive(Debug)]
pub struct Admitted {
    /// The archive, read and checked.
    pub app: App,
    /// What the node runs from: text files, entry, declared modules and the [`NtarInfo`].
    pub bundle: Bundle,
    /// The display name and description in the archive's `neocloud.json`, for the release catalog.
    pub name: Option<String>,
    pub description: Option<String>,
}

/// The built-in modules `NeoCloud` provides, as a [`Catalog`] the shared host check uses: exactly the modules in
/// [`apis::OFFERED`] that `provided` says this node really has (a module can be offered and not linked), the platform
/// ones under their `@neocloud/` names. The other runtime is by prefix: it only says which one provides a module this
/// one does not.
#[must_use]
pub fn catalog(provided: impl Fn(&str) -> bool) -> Catalog {
    let modules =
        apis::OFFERED.iter().map(|offered| offered.name).filter(|name| provided(name)).map(|name| {
            name.strip_prefix("neocloud:").map_or_else(|| name.to_owned(), |rest| format!("@neocloud/{rest}"))
        });
    Catalog::exact(vec![
        Provider::prefixes("neoc", &["@neoc/", "@lute/", "@std/"]),
        Provider::exact("neocloud", modules),
    ])
}

/// This node as the host of an app: its target, `NeoCloud`'s release, the native ABI it was built with and the exact
/// modules it provides ([`catalog`]).
///
/// # Errors
/// This build is not on a platform an app is sealed for.
pub fn host(provided: impl Fn(&str) -> bool) -> Result<Host, String> {
    let target = Target::current()
        .ok_or_else(|| "this node is not on a platform an .app.ntar is sealed for".to_owned())?;
    Ok(Host::with_catalog("neocloud", target, env!("CARGO_PKG_VERSION"), neoc_abi::ABI, catalog(provided)))
}

/// Whether a deployment body that is not JSON is a sealed app, for routing only: a tar (plain, or inside gzip) holding a
/// `ntar.json`, which tells it from an app folder's `.tar.gz`. What the body is, is [`admit`]'s to say, by the shared
/// reader and its limits.
#[must_use]
pub fn is_app_ntar(bytes: &[u8]) -> bool {
    // the scan never reads more than any archive may be once decompressed
    const SCAN: u64 = (MAX_FILES + MAX_ENTRIES * 2048 + 4096) as u64;
    fn holds_label(reader: impl std::io::Read) -> bool {
        let mut archive = tar::Archive::new(reader);
        let Ok(entries) = archive.entries() else { return false };
        entries.map_while(Result::ok).any(|entry| entry.path_bytes().as_ref() == LABEL.as_bytes())
    }
    if bytes.starts_with(&[0x1f, 0x8b]) {
        holds_label(flate2::read::GzDecoder::new(bytes).take(SCAN))
    } else {
        bytes.get(257..262) == Some(b"ustar".as_slice()) && holds_label(bytes)
    }
}

/// The name an operator grants for the native library at `path`: what `require` of it asks the grant about.
#[must_use]
pub fn grant_name(path: &str) -> &str {
    neoc_vm_core::package::module_of_file(path)
}

/// The native libraries of `app` by grant name, each file already checked by the reader against the archive's target and
/// ABI. A library whose name is not a plain name, whose extension is not the target's, or that shares its name with another is
/// refused: a grant must name exactly one file.
fn natives(app: &App) -> Result<BTreeMap<String, NativeFile>, Vec<String>> {
    let target = app.label().target;
    let mut found = BTreeMap::new();
    let mut problems = Vec::new();
    for (path, bytes) in app.files().iter().filter(|(path, bytes)| looks_native(path, bytes)) {
        let name = grant_name(path).to_owned();
        let extension = path.rsplit_once('.').map(|(_, ext)| ext.to_ascii_lowercase());
        if extension.as_deref() != Some(target.library_extension()) {
            problems.push(format!(
                "{path}: a native library for {target} ends in .{}",
                target.library_extension()
            ));
        } else if !valid_name(&name) {
            problems.push(format!(
                "{path}: `{name}` is not a name that can be granted (letters, digits, - and _)"
            ));
        } else if let Some(other) =
            found.insert(name.clone(), NativeFile { path: path.clone(), sha256: sha256_hex(bytes) })
        {
            problems.push(format!(
                "{path} and {} are both the native module `{name}`: a grant must name one file",
                other.path
            ));
        }
    }
    if problems.is_empty() { Ok(found) } else { Err(problems) }
}

/// Reads and admits an `.app.ntar` (`.gz` or not) on `host`, before anything of the app runs, by the one reader every
/// runtime shares ([`App::from_bytes`]: its limits, decompression, canonical form, label, file hashes and each native
/// library's format, architecture, ABI and linkage) and the host's exact check ([`Host::admit`]: target, ABI and each
/// built-in module the app requires against the modules the host provides); then that every grant the app asks for is
/// a module `NeoCloud` offers or a native library it carries. What it admits is everything the node runs: the entry and the
/// whole [`Bundle`] are derived here from the verified archive, never taken from the caller.
///
/// # Errors
/// Every reason, in plain words, one per line when there are several.
pub fn admit(bytes: &[u8], host: &Host) -> Result<Admitted, String> {
    let app = App::from_bytes(bytes).map_err(|error| match error {
        NtarError::Malformed(message) => message,
        NtarError::Refused(refusal) => refusal.to_string(),
    })?;
    let mut problems = host.admit(&app).err().map_or_default(|refusal| refusal.problems);
    let native = match natives(&app) {
        Ok(native) => native,
        Err(more) => {
            problems.extend(more);
            BTreeMap::new()
        }
    };
    let label = app.label();
    // the app's `NeoCloud` settings, when it carries `neocloud.json`: what a folder deploy reads from it (crons, queues,
    // variables, resources, shares, exports and the modules it declares). The label is what the archive is, so it names the
    // entry and the grants it asks for, and nothing in the manifest can change those or what was admitted.
    let mut settings = serde_json::Map::new();
    let mut declared: Vec<String> = Vec::new();
    if let Some(bytes) = app.files().get(SETTINGS) {
        match serde_json::from_slice::<serde_json::Value>(bytes) {
            Ok(serde_json::Value::Object(map)) => settings = map,
            Ok(_) => problems.push(format!("{SETTINGS} is not a JSON object")),
            Err(e) => problems.push(format!("{SETTINGS} is not valid JSON: {e}")),
        }
        for key in ["apis", "allow"] {
            match settings.remove(key) {
                None => {}
                Some(serde_json::Value::Array(names)) => {
                    declared.extend(names.iter().filter_map(|name| name.as_str().map(str::to_owned)));
                    if names.iter().any(|name| !name.is_string()) {
                        problems.push(format!("{SETTINGS}: {key} must be a list of names"));
                    }
                }
                Some(_) => problems.push(format!("{SETTINGS}: {key} must be a list of names")),
            }
        }
        if settings.contains_key("ntar") {
            problems
                .push(format!("{SETTINGS}: `ntar` is the node's own record of a sealed app, not a setting"));
        }
        for key in ["app", "version", "main", "entry", "files", "ntar"] {
            settings.remove(key);
        }
    }
    let mut manifest_text = |key| match settings.remove(key) {
        Some(serde_json::Value::String(value)) => Some(value),
        _ => None,
    };
    let (name, description) = (manifest_text("name"), manifest_text("description"));
    let mut apis_declared = BTreeSet::new();
    for name in label.builtins.keys().chain(&label.allow).chain(&declared) {
        let named = neoc_vm_core::modules::canonical(name);
        let held = apis::canonical(&named).into_owned();
        if !apis::is_offered(&held) && !native.contains_key(&held) {
            problems.push(format!(
                "ntar.json asks for `{name}`, which is neither a module NeoCloud offers nor a native library the app carries"
            ));
        }
        apis_declared.insert(held);
    }
    if !problems.is_empty() {
        let list = if problems.len() == 1 {
            problems.remove(0)
        } else {
            problems.iter().map(|problem| format!("  - {problem}")).collect::<Vec<_>>().join("\n")
        };
        return Err(list);
    }
    let digest = app.digest().to_owned();
    // the text the console shows and the platform serves: Luau (the app's and its packages') and `public/`
    let files: BTreeMap<String, String> = app
        .files()
        .iter()
        .filter(|(path, _)| is_module(path) || path.starts_with("public/"))
        .filter_map(|(path, bytes)| Some((path.clone(), String::from_utf8(bytes.clone()).ok()?)))
        .collect();
    let info = NtarInfo {
        digest,
        name: label.name.clone(),
        version: label.version.clone(),
        target: label.target.to_string(),
        abi: label.abi.clone(),
        native,
    };
    settings.insert("entry".to_owned(), serde_json::json!(label.entry));
    settings.insert("files".to_owned(), serde_json::json!(files));
    settings.insert("apis".to_owned(), serde_json::json!(apis_declared.into_iter().collect::<Vec<_>>()));
    settings.insert("ntar".to_owned(), serde_json::json!(info));
    let bundle: Bundle = serde_json::from_value(serde_json::Value::Object(settings))
        .map_err(|e| format!("{SETTINGS}: {e}"))?;
    Ok(Admitted { app, bundle, name, description })
}

#[cfg(test)]
mod tests {
    use super::*;
    use neoc_package::ntar::{AppSpec, Compression, seal};

    const RUNTIME: &str = "0.3.0";

    fn host() -> Host {
        Host::with_catalog("neocloud", Target::LinuxX64, RUNTIME, neoc_abi::ABI, catalog(|_| true))
    }

    fn spec(main: &str) -> AppSpec {
        AppSpec {
            name: "hello".into(),
            version: "1.0.0".into(),
            target: Target::LinuxX64,
            runtime: RUNTIME.into(),
            abi: neoc_abi::ABI.into(),
            entry: "main.luau".into(),
            allow: Vec::new(),
            files: vec![
                ("main.luau".into(), main.as_bytes().to_vec()),
                ("lib/util.luau".into(), b"return 1".to_vec()),
                ("public/index.html".into(), b"<p>hi</p>".to_vec()),
                ("public/logo.bin".into(), vec![0xff, 0xfe, 0x00]),
            ],
            natives: Vec::new(),
            deprecated: BTreeSet::default(),
            compression: Compression::None,
        }
    }

    const HELLO: &str = "local http = require(\"@neocloud/http\")\nlocal json = require(\"@neoc/json\")\n";

    #[test]
    fn a_fresh_simple_app_is_admitted_with_what_it_declares_and_what_it_is() {
        let sealed = seal(spec(HELLO)).unwrap();
        let admitted = admit(&sealed.bytes, &host()).unwrap();
        let info = admitted.bundle.ntar.as_ref().unwrap();
        assert_eq!((info.digest.as_str(), info.target.as_str()), (sealed.digest.as_str(), "linux_x64"));
        assert_eq!(info.abi, neoc_abi::ABI);
        assert!(info.native.is_empty());
        assert_eq!(admitted.bundle.entry, "main.luau");
        // the built-ins it requires are what it declares, named as the platform holds them
        assert_eq!(admitted.bundle.apis, ["@neoc/json", "neocloud:http"]);
        // text the console shows and the platform serves; a file that is not text is only in the archive
        let files: Vec<&str> = admitted.bundle.files.keys().map(String::as_str).collect();
        assert_eq!(files, ["lib/util.luau", "main.luau", "public/index.html"]);
        assert!(admitted.bundle.validate().is_ok());
        assert_eq!(sha256_hex(admitted.app.tar()), sealed.digest);
        // the digest is the revision's: another archive of the same files is another revision
        let other = admit(&seal(spec(&format!("{HELLO}-- changed"))).unwrap().bytes, &host()).unwrap();
        assert_ne!(other.bundle.revision().unwrap(), admitted.bundle.revision().unwrap());
        assert_eq!(
            admit(&sealed.bytes, &host()).unwrap().bundle.revision().unwrap(),
            admitted.bundle.revision().unwrap()
        );
    }

    #[test]
    fn the_settings_an_archive_carries_are_the_apps_and_cannot_change_what_was_admitted() {
        let manifest = r#"{
            "name": "ignored", "main": "evil.luau", "entry": "evil.luau", "files": {"x": "y"},
            "apis": ["@neocloud/sql"],
            "crons": ["*/5 * * * *"], "vars": {"MODE": "test"},
            "queues": {"jobs": {"max_retries": 5}},
            "resource_allowlist": ["kv://apps/registry"]
        }"#;
        let mut with = spec(HELLO);
        with.files.push(("neocloud.json".into(), manifest.as_bytes().to_vec()));
        let admitted = admit(&seal(with).unwrap().bytes, &host()).unwrap();
        let bundle = &admitted.bundle;
        assert_eq!(bundle.entry, "main.luau");
        assert_eq!(bundle.apis, ["@neoc/json", "neocloud:http", "neocloud:sql"]);
        assert_eq!(bundle.crons, ["*/5 * * * *"]);
        assert_eq!(bundle.vars["MODE"], "test");
        assert_eq!(bundle.queues["jobs"].max_retries, Some(5));
        assert_eq!(bundle.resource_allowlist, ["kv://apps/registry"]);
        assert!(!bundle.files.contains_key("x") && !bundle.files.contains_key("neocloud.json"));
        assert!(bundle.ntar.is_some() && bundle.validate().is_ok());
        for (bad, why) in [
            ("[]", "not a JSON object"),
            ("{", "not valid JSON"),
            (r#"{"apis": ["@neoc/fs"]}"#, "which is neither a module NeoCloud offers"),
            (r#"{"crons": ["not a cron"]}"#, ""),
            (r#"{"ntar": {"digest": "forged"}}"#, "node's own record of a sealed app"),
        ] {
            let mut with = spec(HELLO);
            with.files.push(("neocloud.json".into(), bad.as_bytes().to_vec()));
            let sealed = seal(with).unwrap();
            let outcome = admit(&sealed.bytes, &host()).and_then(|a| a.bundle.validate().map(|()| a));
            assert!(outcome.is_err_and(|e| e.contains(why)), "{bad}");
        }
    }

    #[test]
    fn compressed_or_not_it_is_the_same_app() {
        let plain = seal(spec(HELLO)).unwrap();
        let gz = seal(AppSpec { compression: Compression::Gzip, ..spec(HELLO) }).unwrap();
        assert_ne!(plain.bytes, gz.bytes);
        let (a, b) = (admit(&plain.bytes, &host()).unwrap(), admit(&gz.bytes, &host()).unwrap());
        assert_eq!((a.app.tar(), a.app.digest()), (b.app.tar(), b.app.digest()));
        assert_eq!(a.bundle.revision().unwrap(), b.bundle.revision().unwrap());
        assert!(is_app_ntar(&plain.bytes) && is_app_ntar(&gz.bytes));
    }

    #[test]
    fn what_is_stored_is_the_verified_tar_whatever_the_form_it_arrived_in() {
        let gz = seal(AppSpec { compression: Compression::Gzip, ..spec(HELLO) }).unwrap();
        let admitted = admit(&gz.bytes, &host()).unwrap();
        assert_eq!(sha256_hex(admitted.app.tar()), gz.digest);
        assert!(!admitted.app.tar().starts_with(&[0x1f, 0x8b]));
        // and reading it back is the same app
        let again = admit(admitted.app.tar(), &host()).unwrap();
        assert_eq!(again.bundle.revision().unwrap(), admitted.bundle.revision().unwrap());
    }

    /// The same app written with its label in another JSON layout is a different tar, and a canonical one: the shared reader
    /// accepts it, and what a node keeps is those bytes, with the digest of those bytes, never a tar written again.
    #[test]
    fn a_label_in_another_layout_is_kept_as_it_came_and_round_trips() {
        let original = seal(spec(HELLO)).unwrap();
        let mut entries: BTreeMap<String, Vec<u8>> = BTreeMap::new();
        for entry in tar::Archive::new(original.bytes.as_slice()).entries().unwrap() {
            let mut entry = entry.unwrap();
            let name = entry.path().unwrap().to_string_lossy().into_owned();
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            entries.insert(name, bytes);
        }
        let label: serde_json::Value = serde_json::from_slice(&entries[LABEL]).unwrap();
        let compact = serde_json::to_vec(&label).unwrap(); // one line, no newline: the same label
        assert_ne!(compact, entries[LABEL]);
        entries.insert(LABEL.to_owned(), compact);
        let mut builder = tar::Builder::new(Vec::new());
        for (name, bytes) in &entries {
            let mut header = tar::Header::new_gnu();
            header.set_size(bytes.len() as u64);
            header.set_mode(0o644);
            header.set_mtime(0);
            header.set_uid(0);
            header.set_gid(0);
            builder.append_data(&mut header, name, bytes.as_slice()).unwrap();
        }
        let other = builder.into_inner().unwrap();
        assert_ne!(sha256_hex(&other), original.digest);

        let admitted = admit(&other, &host()).unwrap();
        assert_eq!(admitted.app.tar(), other.as_slice(), "the bytes the reader verified are the bytes kept");
        assert_eq!(admitted.app.digest(), sha256_hex(&other));
        assert_eq!(admitted.bundle.ntar.as_ref().unwrap().digest, sha256_hex(&other));
        // what is stored is admitted again, as a node does on load, to the same revision
        let again = admit(admitted.app.tar(), &host()).unwrap();
        assert_eq!(again.bundle.revision().unwrap(), admitted.bundle.revision().unwrap());
        assert_eq!(again.app.tar(), other.as_slice());
        // the same bytes in gzip are the same app
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::new(6));
        std::io::Write::write_all(&mut gz, &other).unwrap();
        let gz = gz.finish().unwrap();
        let from_gz = admit(&gz, &host()).unwrap();
        assert_eq!(from_gz.app.tar(), other.as_slice());
        assert_eq!(from_gz.bundle.revision().unwrap(), admitted.bundle.revision().unwrap());
        // the command line's check and the node's are one reader: the same digest, the same refusals
        assert_eq!(App::from_bytes(&gz).unwrap().digest(), admitted.app.digest());
        assert!(
            App::from_bytes(&other[..other.len() / 2]).is_err()
                && admit(&other[..other.len() / 2], &host()).is_err()
        );
        // it is not the original app: another digest, another revision
        assert_ne!(
            admitted.bundle.revision().unwrap(),
            admit(&original.bytes, &host()).unwrap().bundle.revision().unwrap()
        );
    }

    #[test]
    fn an_app_folder_archive_is_not_a_sealed_app() {
        let mut builder = tar::Builder::new(Vec::new());
        let mut header = tar::Header::new_gnu();
        header.set_size(8);
        header.set_mode(0o644);
        builder.append_data(&mut header, "main.luau", b"return 1".as_slice()).unwrap();
        let tar = builder.into_inner().unwrap();
        assert!(!is_app_ntar(&tar));
        assert!(admit(&tar, &host()).unwrap_err().contains("no ntar.json"));
    }

    #[test]
    fn another_target_another_abi_and_a_module_nobody_offers_are_all_refused_with_their_causes() {
        let other_target = AppSpec { target: Target::MacosArm64, ..spec(HELLO) };
        let error = admit(&seal(other_target).unwrap().bytes, &host()).unwrap_err();
        assert_eq!(error, "this is a macos_arm64 app; this machine is linux_x64");

        let stale = AppSpec { abi: "neoc-module/1 luau/1 mlua/0.0.1".into(), ..spec(HELLO) };
        let error = admit(&seal(stale).unwrap().bytes, &host()).unwrap_err();
        assert!(error.contains("this app needs native ABI 'neoc-module/1 luau/1 mlua/0.0.1'"), "{error}");

        let wants = "require(\"@neoc/fs\")
require(\"@lute/process\")
require(\"@neocloud/nope\")
require(\"@neocloud/kv\")
";
        let error = admit(&seal(spec(wants)).unwrap().bytes, &host()).unwrap_err();
        for (module, who) in
            [("@neoc/fs", "only neoc"), ("@lute/process", "only neoc"), ("@neocloud/nope", "no runtime")]
        {
            assert!(
                error.contains(&format!("this app needs {module} (used by app), which {who} provides")),
                "{module}: {error}"
            );
        }
        assert!(!error.contains("@neocloud/kv"), "{error}");
        // a module that is offered but not linked in this node is not provided
        let thin = Host::with_catalog(
            "neocloud",
            Target::LinuxX64,
            RUNTIME,
            neoc_abi::ABI,
            catalog(|name| name != "@neoc/json"),
        );
        let error = admit(&seal(spec(HELLO)).unwrap().bytes, &thin).unwrap_err();
        assert!(error.contains("this app needs @neoc/json (used by app)"), "{error}");
        // several causes are a list
        let both = AppSpec { target: Target::LinuxArm64, ..spec(wants) };
        let error = admit(&seal(both).unwrap().bytes, &host()).unwrap_err();
        assert!(
            error.starts_with("  - ") && error.contains("linux_arm64 app") && error.contains("@neoc/fs"),
            "{error}"
        );
    }

    #[test]
    fn a_grant_the_app_asks_for_is_an_offered_module_or_a_library_it_carries() {
        let asks = |name: &str| AppSpec { allow: vec![name.into()], ..spec(HELLO) };
        let ok = admit(&seal(asks("@neocloud/kv")).unwrap().bytes, &host()).unwrap();
        assert!(ok.bundle.apis.contains(&"neocloud:kv".to_owned()), "{:?}", ok.bundle.apis);
        for name in ["serde_yaml", "net", "@neoc/fs"] {
            let error = admit(&seal(asks(name)).unwrap().bytes, &host()).unwrap_err();
            assert!(
                error.contains(&format!(
                    "asks for `{name}`, which is neither a module NeoCloud offers nor a native library"
                )),
                "{name}: {error}"
            );
        }
    }

    #[test]
    fn a_damaged_archive_is_refused_before_anything_is_read_of_it() {
        let sealed = seal(spec(HELLO)).unwrap();
        let mut damaged = sealed.bytes.clone();
        let at = damaged.len() / 2;
        damaged[at] ^= 0xff;
        assert!(admit(&damaged, &host()).is_err());
        assert!(admit(&sealed.bytes[..sealed.bytes.len() / 2], &host()).is_err());
        assert!(admit(b"", &host()).is_err());
        assert!(admit(b"return 1\n", &host()).is_err());
    }

    #[test]
    fn a_grant_is_named_for_the_library_file() {
        assert_eq!(grant_name("native/serde_yaml.so"), "serde_yaml");
        assert_eq!(grant_name("Packages/p@v1/native/libfast_hash.so"), "fast_hash");
        assert_eq!(grant_name("native/m.dylib"), "m");
    }

    #[test]
    fn anything_but_a_tar_or_gzip_is_not_a_sealed_app() {
        assert!(!is_app_ntar(b"print('hi')"));
        assert!(!is_app_ntar(&[0x28, 0xb5, 0x2f, 0xfd, 0, 0, 0]));
        assert!(admit(&[0x28, 0xb5, 0x2f, 0xfd], &host()).unwrap_err().contains("reserved"));
        assert!(admit(&[0x1f, 0x8b, 1, 2, 3], &host()).unwrap_err().contains("broken"));
    }
}
