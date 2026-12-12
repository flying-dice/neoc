//! An app that came in an `.app.ntar`: its files, in memory, as the app's whole file system, and the native libraries it
//! carries, which load only if the operator granted each one.
//!
//! Everything an app VM can reach is the archive's. `require` reads the archive's files (and its `.luaurc`, so an alias
//! leads only where the app's own `.luaurc` says, inside the archive); no file of the node is reachable by a path or an
//! alias. A native library cannot be opened from memory, so each is written once to the node's native folder
//! (`<folder>/<sha256 of the library>/<file>`, checked against the sha256 the admission recorded) and reached at its path
//! in the archive. Three things stand between an app and a library:
//!
//! 1. the library is only found where the archive's own alias or relative path leads ([`Source::library_file`]);
//! 2. the policy asks whether the operator granted the module the file is named for ([`Policy::permit_native`]);
//! 3. the loader opens no file but the extracted libraries of this archive ([`Guarded`]), so `package.loadlib` with a
//!    path of the node, or another app's extracted library, finds nothing.
//!
//! The library's own ABI check (`neoc-native`) runs before it is opened as well.

use crate::cache::{PrivateCache, read_file};
use neoc_native::DynamicLoader;
use neoc_package::ntar::{App, Label};
use neoc_vm::{
    PackageConfig, mlua,
    resolve::{MemorySource, ModuleSource, PathStyle, is_folder_of, normalize},
};
use neoc_vm_core::{
    modules::{CallSite, RequirePolicy},
    resolve::NativeLoader,
};
use neocloud_domain::ntar::{NativeFile, NtarInfo, grant_name};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    sync::Arc,
};

/// An admitted archive, ready to build VMs from: shared by every VM of the revision's pool.
pub struct Carried {
    /// Everything but the native libraries.
    source: Arc<Source>,
    loader: Arc<Guarded>,
    info: NtarInfo,
    label: Label,
    /// The `public/` files that are not UTF-8 text (an image, say), by path in the archive: served as the bytes they are.
    binary: BTreeMap<String, Arc<[u8]>>,
}

impl Carried {
    /// Prepares `app` (read and admitted already, whose recorded facts are `info`): its libraries are extracted under
    /// `native/` of the private cache rooted at `cache_root`, each checked against the sha256 `info` holds for it.
    ///
    /// # Errors
    /// The archive does not match what was admitted, or a library cannot be written.
    pub fn open(app: &App, info: &NtarInfo, cache_root: &Path) -> anyhow::Result<Self> {
        // the private cache is needed only to extract a native library: an app that carries none (a pure sealed app) never
        // touches it, so an unavailable cache folder costs it nothing; with a library, the cache must open and pass its checks
        let mut cache: Option<PrivateCache> = None;
        anyhow::ensure!(
            app.digest() == info.digest,
            "the archive is not the one admitted: its digest is {}, the revision records {}",
            app.digest(),
            info.digest
        );
        let label = app.label().clone();
        let binary = app
            .files()
            .iter()
            .filter(|(path, bytes)| path.starts_with("public/") && std::str::from_utf8(bytes).is_err())
            .map(|(path, bytes)| (path.clone(), Arc::from(bytes.as_slice())))
            .collect();
        let mut libraries: BTreeMap<String, Library> = BTreeMap::new();
        let mut files = Vec::new();
        for (path, bytes) in app.files() {
            let carried = info.native.iter().find(|(_, native)| native.path == *path);
            let Some((name, native)) = carried else {
                anyhow::ensure!(
                    !neoc_package::ntar::looks_native(path, bytes),
                    "{path} is a native library the admission did not record"
                );
                files.push((path.clone(), bytes.clone()));
                continue;
            };
            anyhow::ensure!(
                neocloud_domain::token::sha256_hex(bytes) == native.sha256 && grant_name(path) == name,
                "{path} is not the library admitted as `{name}`"
            );
            libraries.insert(
                normalize(path),
                Library {
                    file: extract(open_cache(&mut cache, cache_root)?, native, bytes)?,
                    sha256: native.sha256.clone(),
                },
            );
        }
        anyhow::ensure!(
            libraries.len() == info.native.len(),
            "the archive lacks a native library its revision records"
        );
        let allowed = libraries
            .values()
            .map(|library| (normalize(&library.file), (library.file.clone(), library.sha256.clone())))
            .collect();
        Ok(Self {
            source: Arc::new(Source {
                files: MemorySource::new(files),
                keys: app_keys(app.files(), &libraries),
                libraries,
            }),
            loader: Arc::new(Guarded { inner: DynamicLoader::new(), allowed }),
            info: info.clone(),
            label,
            binary,
        })
    }

    /// The names an operator may grant for this archive's native libraries.
    pub fn native_names(&self) -> BTreeSet<&str> {
        self.info.native.keys().map(String::as_str).collect()
    }

    /// The `public/` file a GET of `path` names when it is not text: its content type and its exact bytes, from the verified
    /// archive. Text files are the bundle's ([`neocloud_domain::bundle::Bundle::asset`]).
    #[must_use]
    pub fn binary_asset(&self, path: &str) -> Option<(&'static str, Arc<[u8]>)> {
        let name = neocloud_domain::bundle::asset_name(path);
        let bytes = self.binary.get(&name)?;
        let kind = neocloud_domain::bundle::content_type(&name).unwrap_or("application/octet-stream");
        Some((kind, bytes.clone()))
    }

    /// What the archive says about itself.
    pub fn label(&self) -> &Label {
        &self.label
    }

    /// What `require` offers the app: `allowed` built-in modules, the archive's files and, of its native libraries,
    /// only those whose names are in `granted`.
    /// `app` is the name the app is shown in a refusal: its bare name (decision 043).
    pub fn package(&self, app: &str, allowed: &[&str], granted: &BTreeSet<String>) -> PackageConfig {
        let policy = Policy { app: app.to_owned(), granted: granted.clone() };
        PackageConfig::default()
            .allowing(allowed)
            .reading(self.source.clone() as Arc<dyn ModuleSource>)
            .loading_native(self.loader.clone() as Arc<dyn NativeLoader>)
            .policed(Arc::new(policy))
    }
}

/// This node as the host of an app: the shared check with the modules this build really provides, so a module that is
/// offered in the catalog but not linked in is refused with the others, before any of the app runs.
///
/// # Errors
/// This build is not on a platform an app is sealed for.
pub fn node_host() -> Result<neoc_package::ntar::Host, String> {
    neocloud_domain::ntar::host(|name| {
        if let Some(module) = name.strip_prefix("@lute/") {
            neoc_vm::lute::module(module).is_some()
        } else if name.starts_with("@neoc/") {
            neoc_vm::modules::names().any(|known| known == name)
        } else {
            true
        }
    })
}

/// The chunk name the entry runs under. A sealed app's entry is a file of its archive, `@<path>` as `neoc run` names a script's
/// files, so a `./x` or an alias in it is read from where the file is (a nested entry, `src/main.luau`, finds `src/x.luau`
/// and the `.luaurc` above it); another app's entry has no file behind it (`=<path>`), as before.
#[must_use]
pub fn entry_chunk(entry: &str, sealed: bool) -> String {
    if sealed { format!("@{}", normalize(entry)) } else { format!("={entry}") }
}

/// The alias of an `@alias/...` name, in any case (`@Std/fs` is `std`).
fn alias_of(name: &str) -> Option<String> {
    let alias = name.strip_prefix('@')?.split('/').next().unwrap_or_default();
    Some(alias.to_ascii_lowercase())
}

/// Whether `name` is under `@std`: the core mounts Lute's embedded library there before any alias of the app's `.luaurc`, so
/// a require of it would reach Lute's own modules, which `NeoCloud` offers no app (the catalog has none: [`node_host`] refuses
/// a literal one before the app runs). The router refuses every spelling at the call, computed names included.
#[must_use]
pub fn is_reserved_mount(name: &str) -> bool {
    alias_of(name).is_some_and(|alias| alias == "std")
}

/// Whether a `require` of `name` is by path in the app's own files: `./` or `../`, or an alias that is the app's own (a
/// `.luaurc` alias such as `@serde_yaml`, or `@batteries`, which the core mounts only for its embedded code), not one of the
/// mounts of the built-in modules, which the platform's `require` answers, nor `@std` ([`is_reserved_mount`]).
fn is_app_path(name: &str) -> bool {
    if name.starts_with("./") || name.starts_with("../") {
        return true;
    }
    alias_of(name).is_some_and(|alias| !matches!(alias.as_str(), "neoc" | "neocloud" | "lute" | "std"))
}

/// Where the engine's own `require` is kept once the platform's yielding one replaces it.
const PLAIN_REQUIRE: &str = "neocloud.plain_require";

/// Installs the platform's yielding `require` and keeps the engine's own (which [`route_paths`] uses for a sealed app).
///
/// # Errors
/// The engine's `require` cannot be read or replaced.
pub fn install_require(lua: &mlua::Lua, carried: bool) -> mlua::Result<()> {
    if carried {
        let plain: mlua::Function = lua.globals().get("require")?;
        lua.set_named_registry_value(PLAIN_REQUIRE, plain)?;
    }
    neoc_vm::package::install_yielding_require(lua)
}

/// For a sealed app, a `require` of a path into its own files (`./x`, `../x`, an alias of its `.luaurc` such as
/// `@serde_yaml`: how it reaches a native library it carries, decision 033) goes to the engine's own `require`, which
/// reads where the asking file is from the stack; everything else goes to the `require` that was there, the platform's
/// with its grant checks. The yielding one cannot say which file asked. The engine finds the asking chunk as the first
/// frame that is not a native function, so the call is made from a small function named for the chunk that asked
/// (made once per chunk): `./y` from `src/x.luau` is `src/y.luau`, not a file of the root. Install it after the grant
/// checks are, so it is the outermost.
///
/// # Errors
/// The functions cannot be made.
pub fn route_paths(lua: &mlua::Lua, carried: bool) -> mlua::Result<()> {
    if !carried {
        return Ok(());
    }
    let plain: mlua::Function = lua.named_registry_value(PLAIN_REQUIRE)?;
    let outer: mlua::Function = lua.globals().get("require")?;
    let route = lua.create_function(|_, name: mlua::LuaString| {
        let name = name.to_string_lossy();
        if is_reserved_mount(&name) {
            return Err(mlua::Error::runtime(format!("{name} isn't a module NeoCloud offers to apps")));
        }
        Ok(is_app_path(&name))
    })?;
    // the first frame above the router that is not a native function, as the engine's `require` looks for it
    let asker = lua.create_function(|lua, ()| {
        Ok((2..64)
            .map_while(|level| {
                lua.inspect_stack(level, |debug| {
                    let source = debug.source();
                    (source.what != "C").then(|| source.source.map(std::borrow::Cow::into_owned))
                })
            })
            .flatten()
            .flatten()
            .next())
    })?;
    let stand_in = {
        let plain = plain.clone();
        lua.create_function(move |lua, chunk: String| {
            lua.load(
                "local plain = ...
return function(name) return plain(name) end",
            )
            .set_name(chunk)
            .call::<mlua::Function>(plain.clone())
        })?
    };
    let router = lua
        .load(
            r"
        local plain, outer, route, asker, stand_in = ...
        local stand_ins = {}
        return function(name)
            if type(name) == 'string' and route(name) then
                local chunk = asker()
                if chunk then
                    local call = stand_ins[chunk]
                    if not call then
                        call = stand_in(chunk)
                        stand_ins[chunk] = call
                    end
                    return call(name)
                end
                return plain(name)
            end
            return outer(name)
        end
    ",
        )
        .set_name("=NeoCloud paths")
        .call::<mlua::Function>((plain, outer, route, asker, stand_in))?;
    lua.globals().set("require", router)
}

/// The native modules among `missing` that the revision does not carry itself: a node loads no native module that is not
/// in the app's own `.app.ntar`, and loads the ones that are when they are granted.
pub fn uncarried<'a>(carried: Option<&Carried>, missing: Vec<&'a String>) -> Vec<&'a String> {
    let names = carried.map_or_default(Carried::native_names);
    missing.into_iter().filter(|module| !names.contains(module.as_str())).collect()
}

/// The private cache rooted at `root`, opened (and so checked) the first time a library needs it.
fn open_cache<'a>(cache: &'a mut Option<PrivateCache>, root: &Path) -> anyhow::Result<&'a PrivateCache> {
    if cache.is_none() {
        *cache = Some(PrivateCache::open(root)?);
    }
    cache.as_ref().ok_or_else(|| anyhow::anyhow!("the private cache did not open"))
}

/// The paths of the app's folders: every file's, libraries included, so a folder holding only a library is still a folder.
fn app_keys(files: &BTreeMap<String, Vec<u8>>, libraries: &BTreeMap<String, Library>) -> Vec<String> {
    files.keys().map(|path| normalize(path)).chain(libraries.keys().cloned()).collect()
}

/// A native library of the archive, extracted.
struct Library {
    /// The file the loader opens: an absolute path in the private cache, verified when it was written.
    file: String,
    /// The sha256 its bytes must have, checked again just before it is opened.
    sha256: String,
}

/// Extracts a library to `native/<sha256>/<file name>` of the private cache ([`PrivateCache::publish`]): what the loader
/// opens. The path is returned only after the library there was read back and found to be these bytes.
fn extract(cache: &PrivateCache, native: &NativeFile, bytes: &[u8]) -> anyhow::Result<String> {
    let name = native.path.rsplit('/').next().unwrap_or(&native.path);
    Ok(cache.publish(&["native", &native.sha256], name, bytes)?.to_string_lossy().into_owned())
}

/// The archive's files as `require` reads them, with its libraries reachable only through `library_file`.
struct Source {
    files: MemorySource,
    /// Every path of the archive (normalised), for folders.
    keys: Vec<String>,
    libraries: BTreeMap<String, Library>,
}

impl ModuleSource for Source {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        self.files.read(path)
    }

    fn is_dir(&self, path: &str) -> bool {
        is_folder_of(self.keys.iter(), path)
    }

    fn library_file(&self, path: &str) -> Option<String> {
        self.libraries.get(&normalize(path)).map(|library| library.file.clone())
    }

    fn path_style(&self) -> PathStyle {
        PathStyle::Posix
    }
}

/// Which native libraries the operator granted this app.
struct Policy {
    app: String,
    granted: BTreeSet<String>,
}

impl RequirePolicy for Policy {
    /// Built-in modules are limited by the allowed list the package was built with (the app's grants).
    fn permit(&self, _module: &str, _site: &CallSite) -> Result<(), String> {
        Ok(())
    }

    fn permit_native(&self, module: &str, _file: &str, _site: &CallSite) -> Result<(), String> {
        if self.granted.contains(module) {
            Ok(())
        } else {
            Err(format!(
                "native module {module} isn't granted to {}: grant it on the app's Environment page, or with the grants API",
                self.app
            ))
        }
    }
}

/// Opens only the extracted libraries of one archive, and each only as it was last verified: just before a library is
/// opened its file is checked again (a regular file this process owns that no group or other can write) and its bytes
/// must still be the sha256 the admission recorded. The path opened is that same absolute path.
struct Guarded {
    inner: DynamicLoader,
    /// Normalised path → (the file, its sha256).
    allowed: BTreeMap<String, (String, String)>,
}

impl Guarded {
    fn check(&self, path: &str) -> mlua::Result<()> {
        let refuse = |why: String| mlua::Error::runtime(format!("{path}: {why}"));
        let Some((file, sha256)) = self.allowed.get(&normalize(path)) else {
            return Err(refuse("an app loads native libraries only from its own .app.ntar".to_owned()));
        };
        if file != path {
            return Err(refuse("an app loads native libraries only from its own .app.ntar".to_owned()));
        }
        let bytes = read_file(Path::new(file))
            .map_err(|e| refuse(format!("the library is no longer as admitted: {e}")))?;
        if neocloud_domain::token::sha256_hex(&bytes) != *sha256 {
            return Err(refuse("the library is no longer the one admitted (its bytes changed)".to_owned()));
        }
        Ok(())
    }
}

impl NativeLoader for Guarded {
    fn exists(&self, path: &str) -> bool {
        self.check(path).is_ok() && self.inner.exists(path)
    }

    fn open(&self, lua: &mlua::Lua, path: &str, symbol: &str) -> mlua::Result<Option<mlua::Function>> {
        self.check(path)?;
        self.inner.open(lua, path, symbol)
    }

    fn link(&self, path: &str) -> mlua::Result<()> {
        self.check(path)?;
        self.inner.link(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_into_the_apps_files_is_the_engines_and_a_built_in_mount_is_the_platforms() {
        for path in
            ["./lib/x", "../x", "@serde_yaml", "@SERDE_YAML", "@rc/init", "@neoc_like/x", "@batteries/x"]
        {
            assert!(is_app_path(path), "{path}");
        }
        for name in ["@neoc/json", "@NEOC/json", "@neocloud/http", "@lute/crypto", "@LUTE/crypto", "@std/fs"]
        {
            assert!(!is_app_path(name), "{name}");
        }
        for name in ["lib.slug", "neocloud:http", "serde_yaml", ""] {
            assert!(!is_app_path(name), "{name}");
        }
    }

    #[test]
    fn std_is_reserved_in_every_spelling_and_batteries_is_the_apps_own_alias() {
        for name in ["@std", "@std/fs", "@STD/fs", "@Std/test/init"] {
            assert!(is_reserved_mount(name) && !is_app_path(name), "{name}");
        }
        for name in ["@batteries/x", "@stdx/y", "@my_std/z", "./std", "@neoc/json"] {
            assert!(!is_reserved_mount(name), "{name}");
        }
    }

    /// The catalog and the router agree: what a sealed app may not `require` at run time is what admission refuses when it
    /// names it, and what admission lets through is not refused by the router.
    #[test]
    fn the_node_catalog_and_the_runtime_router_agree_about_std() {
        use neoc_package::ntar::{AppSpec, Compression, Target, seal};
        let host = node_host().unwrap();
        let spec = |main: &str| AppSpec {
            name: "a".into(),
            version: "1".into(),
            target: Target::current().unwrap(),
            runtime: env!("CARGO_PKG_VERSION").into(),
            abi: neoc_abi::ABI.into(),
            entry: "main.luau".into(),
            allow: Vec::new(),
            files: vec![("main.luau".into(), main.as_bytes().to_vec())],
            natives: Vec::new(),
            deprecated: BTreeSet::new(),
            compression: Compression::None,
        };
        for module in ["@std/fs", "@STD/test"] {
            let sealed = seal(spec(&format!(
                "require(\"{module}\")
"
            )))
            .unwrap();
            let error = neocloud_domain::ntar::admit(&sealed.bytes, &host).unwrap_err();
            assert!(error.contains("which only neoc provides"), "{module}: {error}");
            assert!(is_reserved_mount(module));
        }
        // a name built at run time is not seen by admission; the router refuses it at the call
        let lua = mlua::Lua::new();
        lua.globals().set("require", lua.create_function(|_, _: String| Ok(1)).unwrap()).unwrap();
        let stub = lua.create_function(|_, _: String| Ok(1)).unwrap();
        lua.set_named_registry_value(PLAIN_REQUIRE, stub).unwrap();
        route_paths(&lua, true).unwrap();
        let outcome =
            |name: &str| {
                lua.load(format!("local ok, e = pcall(require, '@' .. '{name}') return ok, tostring(e)"))
                    .eval::<(bool, String)>()
            };
        for name in ["std/fs", "STD/test", "std"] {
            let (ok, message) = outcome(name).unwrap();
            assert!(!ok && message.contains("isn't a module NeoCloud offers to apps"), "{name}: {message}");
        }
        // and a name admission lets through is not refused
        assert!(outcome("batteries/x").unwrap().0);
    }

    /// A pure sealed app (no native library) does not depend on the private cache: with a cache folder that cannot be made
    /// it still opens, and nothing is created there. An app that carries a library needs a cache that opens and is checked
    /// ([`PrivateCache::open`]'s own tests).
    #[test]
    fn a_sealed_app_without_natives_needs_no_cache() {
        use neoc_package::ntar::{AppSpec, Compression, Target, seal};
        let target = Target::current().unwrap();
        let sealed = seal(AppSpec {
            name: "pure".into(),
            version: "1".into(),
            target,
            runtime: env!("CARGO_PKG_VERSION").into(),
            abi: neoc_abi::ABI.into(),
            entry: "main.luau".into(),
            allow: Vec::new(),
            files: vec![
                ("main.luau".into(), b"return 1".to_vec()),
                ("public/logo.png".into(), vec![0x89, 0xff, 0x00]),
            ],
            natives: Vec::new(),
            deprecated: BTreeSet::new(),
            compression: Compression::None,
        })
        .unwrap();
        let admitted = neocloud_domain::ntar::admit(&sealed.bytes, &node_host().unwrap()).unwrap();
        let info = admitted.bundle.ntar.clone().unwrap();
        // a cache folder that cannot exist: below a regular file
        let nanos =
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let file = std::env::temp_dir().join(format!("neocloud-nocache-{}-{nanos}", std::process::id()));
        std::fs::write(&file, b"a file, not a folder").unwrap();
        let unavailable = file.join("cache");
        assert!(PrivateCache::open(&unavailable).is_err(), "the cache really is unavailable");
        let carried = Carried::open(&admitted.app, &info, &unavailable).unwrap();
        assert!(carried.native_names().is_empty());
        assert_eq!(carried.binary_asset("/logo.png").unwrap().1.as_ref(), [0x89, 0xff, 0x00]);
        assert!(!unavailable.exists());
        std::fs::remove_file(&file).unwrap();
    }

    #[test]
    fn a_sealed_entry_stands_where_its_file_is() {
        assert_eq!(entry_chunk("src/main.luau", true), "@src/main.luau");
        assert_eq!(entry_chunk("./main.luau", true), "@main.luau");
        assert_eq!(entry_chunk("main.luau", false), "=main.luau");
    }

    #[test]
    fn a_native_module_the_archive_does_not_carry_stays_missing() {
        let (yaml, other) = ("serde_yaml".to_owned(), "other".to_owned());
        let missing = vec![&yaml, &other];
        assert_eq!(uncarried(None, missing.clone()), [&yaml, &other]);
    }
}
