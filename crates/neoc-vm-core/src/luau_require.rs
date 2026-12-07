//! `require` by path, as Luau's require-by-string has it and Lute runs it (decision 027 of neoc's requirements).
//!
//! Luau's own navigator (shipped by mlua) does the resolving: `./` and `../` against the requiring file, `@self`, and
//! aliases from `.luaurc` and `.config.luau`. [`LuteRequirer`] tells it what is where: the script's files come from
//! the engine's [`ModuleSource`], Lute's own library is mounted at `@std` and `@batteries` from [`neoc_vm_lute`], and
//! Lute's native modules at `@lute` from [`lute`](crate::lute), and neoc's own library at `@neoc` from the
//! [`modules`](crate::modules) registry, whatever a project's configuration says, as Lute reserves its own. A native module is offered only when the engine offers it, as a built-in module is
//! ([`PackageConfig::allowed`](crate::package::PackageConfig::allowed) names it, or names nothing), and it is the one
//! a policy is then asked about (`@lute/process`); Luau files are neither.
//!
//! A built-in module (`@neoc/fs`) is a virtual `fs.luau` below `@neoc`, offered when the engine offers it and granted
//! under its `@neoc/` name; a name below `@neoc` that is no module is an error that lists the closest ones.
//!
//! A name is a path when it starts with `./`, `../` or `@` ([`is_path`]); the runtime's other names (a native module,
//! `a.b`) still go to the Lua 5.1 loaders of [`package`](crate::package).
//!
//! In an engine whose built-ins are read-only ([`make_read_only`](crate::engine::make_read_only)), each module file
//! runs on a global table of its own over the built-ins, as Lute runs each module on its own sandboxed thread
//! (`luaL_sandboxthread` in `lute/require/src/require.cpp`): what it sets as a global stays its own.

use std::io;
use std::sync::Arc;

use mlua::luau::{NavigateError, Require};
use mlua::{Function, Lua};

use crate::engine::{load_source, module_environment};
use crate::lute::LuteModule;
use crate::modules::{call_site, permission_denied, policy};
use crate::resolve::{ModuleSource, gone_or_unreadable, normalize};

/// The extensions a module file may have, in Luau's order.
const EXTENSIONS: &[&str] = &["luau", "lua"];

/// The configuration files Luau reads aliases from, in the order they are looked for.
const CONFIGS: &[&str] = &[".luaurc", ".config.luau"];

/// The mount only Lute's own library may require by its alias.
const BATTERIES: &str = "batteries";

/// Whether `name` is a path for Luau's require-by-string rather than a module name of the Lua 5.1 loaders.
#[must_use]
pub fn is_path(name: &str) -> bool {
    name.starts_with("./") || name.starts_with("../") || name.starts_with('@')
}

/// Where a path is read from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Root {
    /// The engine's module source: the script's own files.
    Source,
    /// Lute's embedded library, under one of its aliases.
    Mount(&'static str),
    /// Lute's native modules, at `@lute`: virtual `.luau` files, each built in Rust when it loads.
    Native,
    /// neoc's own library, at `@neoc`: a virtual `<name>.luau` for each built-in module the engine offers.
    BuiltIn,
}

/// Luau's navigator's view of the files: where the requiring module or the folder being walked is, and the file it
/// resolves to.
pub struct LuteRequirer {
    source: Arc<dyn ModuleSource>,
    root: Root,
    /// The module or folder below the root, `/`-separated and normalised; `""` is the root.
    path: String,
    /// The file `path` resolves to, with its extension; `None` for a folder with no `init` file.
    resolved: Option<String>,
    /// The native module `resolved` stands for, below `@lute` (found once, when the path resolved).
    native: Option<&'static LuteModule>,
    /// The built-in module `resolved` stands for, below `@neoc`, by its name (`@neoc/fs`).
    built_in: Option<&'static str>,
    /// The configuration file [`has_config`](Require::has_config) found, read, for [`config`](Require::config) to hand
    /// over: mlua asks for it right after.
    config: std::sync::Mutex<Option<Vec<u8>>>,
    /// The native modules offered, by their `@lute/` names (`None`: every one the program links), as
    /// [`PackageConfig::allowed`](crate::package::PackageConfig::allowed) offers the built-in ones.
    allowed: Option<Arc<[String]>>,
    /// The chunk that called the engine's `require`, which notes it here just before it hands a path over: the Luau
    /// `require` stands between that chunk and mlua's require-by-string ([`REQUIRE_CHUNK`]).
    caller: Option<Caller>,
}

/// The chunk name of the engine's `require` ([`package`](crate::package)): Luau code, so that a module required by
/// path may yield at its top level as in Lute, which stands between the requiring chunk and mlua's require-by-string.
pub const REQUIRE_CHUNK: &str = "=__neoc_require";

/// Where the engine's `require` notes the chunk that called it, for the requirer to stand at that chunk's file.
pub type Caller = Arc<std::sync::Mutex<Option<Noted>>>;

/// The chunk that called the engine's `require`, and where its code came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Noted {
    /// The chunk's name (`@./main.luau`, `@@std/fs.luau`).
    pub chunk: String,
    /// Whether the code is Lute's library, as the engine loaded it from its embedded copy ([`is_library_code`]):
    /// only then may a chunk named `@@<mount>/...` stand in Lute's library. A chunk `luau.load` gave such a name does
    /// not.
    pub library: bool,
}

/// The registry key of the global tables the engine gave the files of Lute's library it loaded, with weak keys.
const LIBRARY_GLOBALS: &str = "neoc.luau_require.library_globals";

/// The global tables of Lute's library's files, as a table with weak keys (made the first time).
fn library_globals(lua: &Lua) -> mlua::Result<mlua::Table> {
    if let Some(globals) = lua.named_registry_value::<Option<mlua::Table>>(LIBRARY_GLOBALS)? {
        return Ok(globals);
    }
    let globals = lua.create_table()?;
    let weak = lua.create_table()?;
    weak.raw_set("__mode", "k")?;
    globals.set_metatable(Some(weak))?;
    lua.set_named_registry_value(LIBRARY_GLOBALS, &globals)?;
    Ok(globals)
}

/// The global table a file of Lute's library runs on: the one every module found by path gets in a read-only engine,
/// else one that reads and writes the engine's globals. Either way it is recorded as the library's, so its functions
/// (each runs on its file's global table, and a script cannot reach that table) are known to be Lute's
/// ([`is_library_code`]).
fn library_environment(lua: &Lua) -> mlua::Result<mlua::Table> {
    let globals = if let Some(own) = module_environment(lua)? {
        own
    } else {
        let through = lua.create_table()?;
        let engine = lua.globals();
        through.raw_set("__index", &engine)?;
        through.raw_set("__newindex", engine)?;
        let globals = lua.create_table()?;
        globals.set_metatable(Some(through))?;
        globals
    };
    library_globals(lua)?.raw_set(&globals, true)?;
    Ok(globals)
}

/// Whether `function` is code the engine loaded from Lute's embedded library: whether it runs on a global table the
/// engine gave one of the library's files. No, when the record of those tables cannot be read or made.
#[must_use]
pub fn is_library_code(lua: &Lua, function: &Function) -> bool {
    function
        .environment()
        .is_some_and(|globals| library_globals(lua).and_then(|known| known.raw_get(globals)).unwrap_or(false))
}

impl LuteRequirer {
    /// A requirer reading the script's files from `source`.
    #[must_use]
    pub fn new(source: Arc<dyn ModuleSource>) -> Self {
        Self {
            source,
            root: Root::Source,
            path: String::new(),
            resolved: None,
            native: None,
            built_in: None,
            config: std::sync::Mutex::default(),
            allowed: None,
            caller: None,
        }
    }

    /// Reads the requiring chunk from `caller` when the chunk mlua names is the engine's `require` ([`REQUIRE_CHUNK`]).
    #[must_use]
    pub fn noting(mut self, caller: Caller) -> Self {
        self.caller = Some(caller);
        self
    }

    /// Offers only the native modules `allowed` names (`@lute/process`), as an engine offers only the built-in
    /// modules [`PackageConfig::allowed`](crate::package::PackageConfig::allowed) names; `None` offers every one the
    /// program links. A module not offered is not there: requiring it fails as a missing file does.
    #[must_use]
    pub fn offering(mut self, allowed: Option<&[String]>) -> Self {
        self.allowed = allowed.map(Arc::from);
        self
    }

    /// Whether the native module `name` (below `@lute`) is offered.
    fn offers(&self, name: &str) -> bool {
        self.allowed.as_deref().is_none_or(|allowed| allowed.contains(&crate::lute::grant_name(name)))
    }

    /// The built-in module offered that a virtual file below `@neoc` stands for: `fs.luau` is `@neoc/fs`.
    fn built_in_of(&self, path: &str) -> Option<&'static str> {
        let name = format!("@{}/{}", crate::modules::ALIAS, path.strip_suffix(".luau")?);
        self.built_ins().find(|known| *known == name)
    }

    /// The built-in modules offered, by name (`@neoc/fs`), as
    /// [`PackageConfig::allowed`](crate::package::PackageConfig::allowed) offers them.
    fn built_ins(&self) -> impl Iterator<Item = &'static str> + '_ {
        let prefix = format!("@{}/", crate::modules::ALIAS);
        crate::modules::names().filter(move |name| {
            name.starts_with(&prefix)
                && self.allowed.as_deref().is_none_or(|allowed| allowed.iter().any(|offered| offered == name))
        })
    }

    fn is_file(&self, root: Root, path: &str) -> bool {
        match root {
            Root::Source => self.source.exists(path),
            Root::Mount(mount) => neoc_vm_lute::file(mount, path).is_some(),
            Root::Native => crate::lute::file(path).is_some_and(|module| self.offers(module.name)),
            Root::BuiltIn => self.built_in_of(path).is_some(),
        }
    }

    fn is_dir(&self, root: Root, path: &str) -> bool {
        match root {
            Root::Source => self.source.is_dir(path),
            Root::Mount(mount) => neoc_vm_lute::is_dir(mount, path),
            Root::Native => crate::lute::is_dir_of(path, |name| self.offers(name)),
            // the mount is one folder of modules
            Root::BuiltIn => path.is_empty(),
        }
    }

    /// The file a module path names: `path.luau` or `path.lua`, else `path/init.luau` or `path/init.lua`. A folder
    /// with neither is a step on the way (`Ok(None)`); two candidates are ambiguous.
    fn resolve(&self, root: Root, path: &str) -> Result<Option<String>, NavigateError> {
        let mut found = None;
        let is_init = path.rsplit('/').next() == Some("init");
        if !path.is_empty() && !is_init {
            for extension in EXTENSIONS {
                let candidate = format!("{path}.{extension}");
                if self.is_file(root, &candidate) && found.replace(candidate).is_some() {
                    return Err(NavigateError::Ambiguous);
                }
            }
        }
        if self.is_dir(root, path) {
            for extension in EXTENSIONS {
                let candidate = join(path, &format!("init.{extension}"));
                if self.is_file(root, &candidate) && found.replace(candidate).is_some() {
                    return Err(NavigateError::Ambiguous);
                }
            }
            if found.is_none() {
                return Ok(None);
            }
        }
        found.map(Some).ok_or(NavigateError::NotFound)
    }

    fn go(&mut self, root: Root, path: String) -> Result<(), NavigateError> {
        self.release_config();
        let resolved = self.resolve(root, &path)?;
        // a native file resolves only when it is offered (`is_file`), so it names a module
        self.native =
            if root == Root::Native { resolved.as_deref().and_then(crate::lute::file) } else { None };
        self.built_in = if root == Root::BuiltIn {
            resolved.as_deref().and_then(|file| self.built_in_of(file))
        } else {
            None
        };
        (self.root, self.path, self.resolved) = (root, path, resolved);
        Ok(())
    }

    /// Drops the configuration bytes kept for Luau's buffer retry, once resolution has moved past that read.
    fn release_config(&mut self) {
        self.config.get_mut().unwrap_or_else(std::sync::PoisonError::into_inner).take();
    }

    /// The chunk name a module file runs under, as Lute names it (`RequireVfs::getChunkname`): `@` and its path for the
    /// script's files as Luau's `normalizePath` writes it ([`lute_path`](crate::resolve::lute_path)), so an error reads
    /// `./lib/a.luau:3:`, and `@@std/...` / `@@batteries/...` / `@@lute/...` for Lute's, so it reads
    /// `@std/test/init.luau:3:` and is never taken for a file of the script.
    fn chunk_name(&self, file: &str) -> String {
        match self.root {
            Root::Source => format!("@{}", crate::resolve::lute_path(file)),
            Root::Mount(mount) => format!("@@{mount}/{file}"),
            Root::Native => format!("@@{}/{file}", crate::lute::ALIAS),
            Root::BuiltIn => format!("@@{}/{file}", crate::modules::ALIAS),
        }
    }

    /// The loader of the native module `module`: it asks the engine's policy, under the module's `@lute/` name, then
    /// builds the module's table.
    fn native_loader(lua: &Lua, module: &'static LuteModule) -> mlua::Result<Function> {
        lua.create_function(move |lua, ()| {
            let name = crate::lute::grant_name(module.name);
            if let Some(policy) = policy(lua) {
                let site = call_site(lua);
                policy.permit(&name, &site).map_err(|reason| permission_denied(&name, &site, &reason))?;
            }
            (module.open)(lua)
        })
    }
}

/// `path` and `name` joined, normalised.
fn join(path: &str, name: &str) -> String {
    normalize(&if path.is_empty() { name.to_owned() } else { format!("{path}/{name}") })
}

/// The module a file is, as Luau's require-by-string names it: the path without its extension, and a folder for its
/// `init` file (`test/init.luau` is the module `test`). An `init` file at the root stays `init`, as a path cannot
/// climb above the root.
fn module_of(file: &str) -> &str {
    let module = EXTENSIONS
        .iter()
        .find_map(|extension| file.strip_suffix(extension).and_then(|rest| rest.strip_suffix('.')))
        .unwrap_or(file);
    module.strip_suffix("/init").filter(|folder| !folder.is_empty()).unwrap_or(module)
}

/// A chunk name without a trailing `:<line>`.
fn without_line(chunk_name: &str) -> &str {
    match chunk_name.rsplit_once(':') {
        Some((path, line)) if line.parse::<u32>().is_ok() => path,
        _ => chunk_name,
    }
}

impl Require for LuteRequirer {
    fn is_require_allowed(&self, _chunk_name: &str) -> bool {
        true
    }

    fn reset(&mut self, chunk_name: &str) -> Result<(), NavigateError> {
        self.release_config();
        let noted = (without_line(chunk_name) == REQUIRE_CHUNK)
            .then_some(self.caller.as_ref())
            .flatten()
            .and_then(|caller| caller.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone());
        // only code the engine loaded from Lute's library stands in it, whatever its chunk is named; a requirer that is
        // told no caller (one an embedder made itself) has only the chunk's name to go by
        let library = self.caller.is_none() || noted.as_ref().is_some_and(|noted| noted.library);
        let chunk_name = without_line(noted.as_ref().map_or(chunk_name, |noted| noted.chunk.as_str()));
        if chunk_name.starts_with('=') {
            // A chunk with no file (`--eval`, a compiled script): it stands at the source's root.
            (self.root, self.path, self.resolved, self.native, self.built_in) =
                (Root::Source, "(chunk)".to_owned(), None, None, None);
            return Ok(());
        }
        // `@@std/...` is a file of Lute's library, `@<path>` a file of the script (as Lute names them); a name with
        // neither (a chunk an embedder named) is taken for a file of the script too.
        let mounted =
            chunk_name.strip_prefix("@@").and_then(|rest| rest.split_once('/')).and_then(|(alias, rest)| {
                neoc_vm_lute::MOUNTS
                    .iter()
                    .find(|mount| **mount == alias)
                    .map(|mount| (Root::Mount(mount), normalize(rest)))
            });
        if mounted.is_some() && !library {
            // a name of Lute's library on code that is not (`luau.load(code, "@@std/x")`): Lute's "could not reset to
            // requiring context"
            return Err(NavigateError::NotFound);
        }
        let (root, file) = mounted
            .unwrap_or_else(|| (Root::Source, normalize(chunk_name.strip_prefix('@').unwrap_or(chunk_name))));
        // A chunk's name is its file; the requirer stands at the file's module, which `@self` names and whose parent
        // `./` is relative to. A chunk with no file behind it (a script handed over as text) still stands where its
        // name says.
        let path = module_of(&file).to_owned();
        let resolved = self.is_file(root, &file).then_some(file);
        (self.root, self.path, self.resolved, self.native, self.built_in) =
            (root, path, resolved, None, None);
        Ok(())
    }

    fn jump_to_alias(&mut self, path: &str) -> Result<(), NavigateError> {
        self.go(Root::Source, normalize(path))
    }

    fn to_alias_override(&mut self, alias: &str) -> Result<(), NavigateError> {
        let alias = alias.to_ascii_lowercase();
        if alias == crate::lute::ALIAS {
            return self.go(Root::Native, String::new());
        }
        if alias == crate::modules::ALIAS {
            return self.go(Root::BuiltIn, String::new());
        }
        let mount =
            neoc_vm_lute::MOUNTS.iter().find(|mount| **mount == alias).ok_or(NavigateError::NotFound)?;
        // `@batteries` is Lute's own: only its library reaches it (`RequireVfs::toAliasOverride`), and a script's
        // `require("@batteries/...")` goes on to its own configuration, where it is not a valid alias unless defined
        if *mount == BATTERIES && !matches!(self.root, Root::Mount(_)) {
            return Err(NavigateError::NotFound);
        }
        self.go(Root::Mount(mount), String::new())
    }

    fn to_parent(&mut self) -> Result<(), NavigateError> {
        if self.path.is_empty() {
            // The root: Luau stops looking for configuration here, and a path cannot climb above it.
            return Err(NavigateError::NotFound);
        }
        let parent = self.path.rsplit_once('/').map_or_else(String::new, |(parent, _)| parent.to_owned());
        self.go(self.root, parent)
    }

    fn to_child(&mut self, name: &str) -> Result<(), NavigateError> {
        let path = join(&self.path, name);
        if self.root != Root::BuiltIn {
            return self.go(self.root, path);
        }
        // a name below `@neoc` that is no module offered: what was meant, and what there is
        let missing = format!("@{}/{path}", crate::modules::ALIAS);
        self.go(Root::BuiltIn, path).map_err(|_| {
            let offered: Vec<&str> = self.built_ins().collect();
            NavigateError::Other(crate::modules::unknown_module(&missing, &offered))
        })
    }

    fn has_module(&self) -> bool {
        self.resolved.as_deref().is_some_and(|file| self.is_file(self.root, file))
    }

    fn cache_key(&self) -> String {
        self.chunk_name(self.resolved.as_deref().unwrap_or(&self.path))
    }

    fn has_config(&self) -> bool {
        // Only a regular file is a configuration: a named pipe or a device there would block the read.
        let found = (self.root == Root::Source && self.source.is_dir(&self.path))
            .then(|| {
                CONFIGS.iter().map(|config| join(&self.path, config)).find_map(|config| {
                    self.source.exists(&config).then(|| self.source.read(&config)).flatten()
                })
            })
            .flatten();
        let has = found.is_some();
        *self.config.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = found;
        has
    }

    fn config(&self) -> io::Result<Vec<u8>> {
        // mlua asks only after `has_config` found and read the file, and asks again when Luau's buffer was too small
        // for it: every ask gets the same bytes. Both asks happen inside one `getConfig` call, before Luau navigates
        // again or loads (mlua 0.12.2 `get_config_status`, then `get_config`, retried on `BufferTooSmall`), so the
        // bytes are released when the next navigation step or the load begins (`release_config`).
        Ok(self.config.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone().unwrap_or_default())
    }

    fn loader(&self, lua: &Lua) -> mlua::Result<Function> {
        // resolution is over: Luau has read whatever configuration it wanted
        self.config.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take();
        let file = self.resolved.as_deref().unwrap_or(&self.path);
        if let Some(module) = self.native {
            return Self::native_loader(lua, module);
        }
        if let Some(name) = self.built_in {
            // resolved only when the engine offers it, so its loader is there
            return crate::package::built_in(lua, name)
                .ok_or_else(|| mlua::Error::runtime(format!("module '{name}' is not offered here")));
        }
        // a native path with no module (a folder of modules) has no module to load, so is never asked for one
        let found = match self.root {
            Root::Mount(mount) => {
                neoc_vm_lute::file(mount, file).map(String::into_bytes).ok_or_else(gone_or_unreadable)
            }
            Root::Source | Root::Native | Root::BuiltIn => self.source.read_or_why(file),
        };
        let bytes = match found {
            Ok(bytes) => bytes,
            Err(reason) => {
                // found, and unreadable (or gone since): said so, with the reason the read itself gave, as a plain
                // string. Lute reads such a file as empty and then complains of its return value
                // (`.issues/lute/an-unreadable-module-is-read-as-empty.md`)
                let name = self.chunk_name(file);
                let message = format!(
                    "could not read module \"{}\": {reason}",
                    name.strip_prefix('@').unwrap_or(&name)
                );
                return lua.load("error((...), 0)").set_name(REQUIRE_CHUNK).into_function()?.bind(message);
            }
        };
        let chunk = load_source(lua, bytes.as_slice()).set_name(self.chunk_name(file));
        // In an engine made read-only, each module runs on a global table of its own, as Lute runs it; a file of Lute's
        // library always does, so its code is known to be the library's
        let globals = match self.root {
            Root::Mount(_) => Some(library_environment(lua)?),
            Root::Source | Root::Native | Root::BuiltIn => module_environment(lua)?,
        };
        let chunk = match globals {
            Some(globals) => chunk.set_environment(globals),
            None => chunk,
        }
        .into_function()?;
        // Two threads that require the module while its top level waits share that one run (the engine's `require`)
        let once =
            lua.try_app_data_ref::<crate::package::RequireOnce>().ok().flatten().map(|once| once.0.clone());
        match once {
            Some(wrap) => {
                let key = self.cache_key();
                let label = key.strip_prefix('@').unwrap_or(&key).to_owned();
                wrap.call((format!("path:{key}"), label, chunk))
            }
            None => Ok(chunk),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::LuteModule;
    use super::{
        Caller, LuteRequirer, Noted, REQUIRE_CHUNK, is_library_code, is_path, library_environment, module_of,
    };
    use crate::modules::{CallSite, PolicyHandle, RequirePolicy};
    use crate::resolve::MemorySource;

    // A native module only the tests link, at `@lute/neoc-test/answer` (a folder, so its parent is a step on the way).
    crate::inventory::submit! {
        LuteModule { name: "neoc-test/answer", open: |lua| lua.create_table_from([("answer", 42)]) }
    }

    fn run(files: &[(&str, &str)], script: &str) -> mlua::Result<String> {
        let lua = mlua::Lua::new();
        let source = MemorySource::new(
            files.iter().map(|(path, text)| ((*path).to_owned(), text.as_bytes().to_vec())),
        );
        lua.globals().set("require", lua.create_require_function(LuteRequirer::new(Arc::new(source)))?)?;
        lua.load(script).set_name("main.luau").eval()
    }

    #[test]
    fn a_path_is_told_from_a_module_name() {
        assert!(is_path("./x") && is_path("../x") && is_path("@std/json"));
        assert!(is_path("@neoc/fs") && !is_path("std:fs") && !is_path("a.b") && !is_path("x"));
    }

    #[test]
    fn neighbours_are_found_relative_to_the_requiring_file() {
        let files = [("lib/a.luau", "return require('./b') .. 'a'"), ("lib/b.luau", "return 'b'")];
        assert_eq!(run(&files, "return require('./lib/a')").ok().as_deref(), Some("ba"));
    }

    #[test]
    fn a_folder_with_an_init_file_is_a_module() {
        let files = [("pkg/init.luau", "return 'init'")];
        assert_eq!(run(&files, "return require('./pkg')").ok().as_deref(), Some("init"));
    }

    #[test]
    fn two_candidates_are_ambiguous() {
        let files = [("x.luau", "return 1"), ("x.lua", "return 2")];
        assert!(run(&files, "return require('./x')").is_err_and(|e| e.to_string().contains("ambiguous")));
    }

    #[test]
    fn lutes_library_is_mounted_at_std_whatever_the_project_says() {
        let files = [(".luaurc", r#"{"aliases": {"std": "./mine"}}"#), ("mine/json.luau", "return 'mine'")];
        assert_eq!(
            run(&files, "return type(require('@std/json').serialize)").ok().as_deref(),
            Some("function")
        );
    }

    /// Only code the engine loaded from Lute's library stands in it: a chunk the engine's `require` notes as not the
    /// library's, or does not note at all, is refused under a library name, as Lute refuses a chunk it cannot reset to
    /// ("could not reset to requiring context"); a script's chunk stands at its file either way.
    #[test]
    fn only_code_loaded_from_lutes_library_stands_in_it() {
        use mlua::luau::Require;
        let caller = Caller::default();
        let mut requirer = LuteRequirer::new(Arc::new(MemorySource::default())).noting(caller.clone());
        let note = |chunk: &str, library: bool| {
            *caller.lock().unwrap() = Some(Noted { chunk: chunk.to_owned(), library });
        };
        note("@@std/fs.luau", true);
        assert!(requirer.reset(REQUIRE_CHUNK).is_ok());
        assert!(requirer.to_alias_override("batteries").is_ok());
        note("@@std/x", false);
        assert!(requirer.reset(REQUIRE_CHUNK).is_err());
        assert!(requirer.reset("@@std/fs.luau").is_err(), "nothing noted vouches for it");
        note("@main.luau", false);
        assert!(requirer.reset(REQUIRE_CHUNK).is_ok());
        assert!(requirer.to_alias_override("batteries").is_err());
    }

    /// In an engine, a file of Lute's library runs on a global table the engine records, so its functions are known to
    /// be the library's; a chunk that only takes the library's name is not, and cannot reach `@batteries`.
    #[test]
    fn a_chunk_named_after_lutes_library_is_not_its_code() {
        let lua = crate::package::make_engine(crate::Life::new(), &crate::package::PackageConfig::default())
            .unwrap();
        let spoofed =
            lua.load("return require('@batteries/base64')").set_name("@@std/x").eval::<mlua::Value>();
        let refused = spoofed.unwrap_err().to_string();
        assert!(refused.contains("could not reset to requiring context"), "{refused}");
        let named = lua.load("return 1").set_name("@@std/x").into_function().unwrap();
        assert!(!is_library_code(&lua, &named));
        assert!(!is_library_code(&lua, &lua.create_function(|_, ()| Ok(())).unwrap()));
        // a function of a file the engine loaded from Lute's library
        let loaded: mlua::Function = lua.load("return require('@std/stringext').hasPrefix").eval().unwrap();
        assert!(is_library_code(&lua, &loaded));
    }

    /// In an engine whose built-ins stay writable, a file of Lute's library reads and writes the engine's globals
    /// through its own global table.
    #[test]
    fn a_library_file_in_a_writable_engine_reads_and_writes_the_engines_globals() {
        let lua = crate::engine::make_bare_engine().unwrap();
        crate::engine::install_runtime_state(&lua, crate::Life::new()).unwrap();
        crate::package::install(&lua, &crate::package::PackageConfig::default()).unwrap();
        lua.globals().set("seen", "engine's").unwrap();
        let globals = library_environment(&lua).unwrap();
        assert_eq!(globals.get::<String>("seen").unwrap(), "engine's");
        globals.set("written", 1).unwrap();
        assert_eq!(lua.globals().get::<i64>("written").unwrap(), 1);
    }

    /// `@batteries` is Lute's own: its library reaches it, a script does not, unless its configuration defines it.
    #[test]
    fn batteries_is_an_alias_of_lutes_library_alone() {
        use mlua::luau::Require;
        let refused = run(&[], "return require('@batteries/base64')").unwrap_err().to_string();
        assert!(refused.contains("@batteries is not a valid alias"), "{refused}");
        // a file of Lute's library (`@std/fs` requires `@batteries/collections/deque`)
        let mut requirer = LuteRequirer::new(Arc::new(MemorySource::default()));
        assert!(requirer.reset("@@std/fs.luau").is_ok());
        assert!(requirer.to_alias_override("batteries").is_ok());
        assert!(requirer.reset("@main.luau").is_ok());
        assert!(requirer.to_alias_override("batteries").is_err());
        let files =
            [(".luaurc", r#"{"aliases": {"batteries": "./mine"}}"#), ("mine/base64.luau", "return 'mine'")];
        assert_eq!(run(&files, "return require('@batteries/base64')").ok().as_deref(), Some("mine"));
    }

    #[test]
    fn a_files_module_drops_its_extension_and_an_init_file_is_its_folder() {
        assert_eq!(module_of("lib/a.luau"), "lib/a");
        assert_eq!(module_of("lib/a.lua"), "lib/a");
        assert_eq!(module_of("test/init.luau"), "test");
        assert_eq!(module_of("a/b/init.lua"), "a/b");
        assert_eq!(module_of("init.luau"), "init");
        assert_eq!(module_of("script"), "script");
    }

    #[test]
    fn self_in_an_init_file_is_its_folder() {
        let files =
            [("pkg/init.luau", "return require('@self/types')"), ("pkg/types.luau", "return 'types'")];
        assert_eq!(run(&files, "return require('./pkg')").ok().as_deref(), Some("types"));
    }

    #[test]
    fn self_in_a_file_is_the_folder_of_its_name() {
        let files = [("lib/a.luau", "return require('@self/inner')"), ("lib/a/inner.luau", "return 'inner'")];
        assert_eq!(run(&files, "return require('./lib/a')").ok().as_deref(), Some("inner"));
    }

    #[test]
    fn dot_in_an_init_file_is_relative_to_the_folders_parent() {
        let files = [("pkg/init.luau", "return require('./sibling')"), ("sibling.luau", "return 'sibling'")];
        assert_eq!(run(&files, "return require('./pkg')").ok().as_deref(), Some("sibling"));
    }

    #[test]
    fn self_and_dot_work_inside_lutes_library() {
        // `@std/test/init.luau` requires `@self/types`; `@std/test/assert.luau` requires `./failure`, its sibling.
        let script = "return type(require('@std/test').suite) .. type(require('@std/test/assert').eq)";
        assert_eq!(run(&[], script).ok().as_deref(), Some("functionfunction"));
    }

    #[test]
    fn a_native_module_is_mounted_at_lute() {
        let script = "local m = require('@lute/neoc-test/answer') return tostring(m.answer) .. tostring(m == require('@lute/neoc-test/answer'))";
        assert_eq!(run(&[], script).ok().as_deref(), Some("42true"));
        assert!(run(&[], "return require('@lute/neoc-test')").is_err());
        assert!(run(&[], "return require('@lute/missing')").is_err());
    }

    #[test]
    fn a_native_module_is_granted_by_the_policy_under_its_lute_name() {
        struct Deny;
        impl RequirePolicy for Deny {
            fn permit(&self, module: &str, site: &CallSite) -> Result<(), String> {
                Err(format!("{module} refused at {site}"))
            }
        }
        let lua = mlua::Lua::new();
        lua.set_app_data(PolicyHandle(Arc::new(Deny)));
        let source = Arc::new(MemorySource::default());
        lua.globals()
            .set("require", lua.create_require_function(LuteRequirer::new(source)).unwrap())
            .unwrap();
        let chunk = lua.load("\nreturn require('@lute/neoc-test/answer')").set_name("main.luau");
        let error = chunk.exec().unwrap_err().to_string();
        assert!(
            error.contains("permission denied for module \"@lute/neoc-test/answer\" at main.luau:2"),
            "{error}"
        );
    }

    fn run_offering(allowed: &[&str], script: &str) -> mlua::Result<String> {
        let lua = mlua::Lua::new();
        let config = crate::PackageConfig::default().allowing(allowed);
        crate::package::install(&lua, &config)?;
        lua.load(script).set_name("main.luau").eval()
    }

    #[test]
    fn a_native_module_is_offered_only_when_the_engine_offers_it() {
        let script = "return tostring(require('@lute/neoc-test/answer').answer)";
        let refused = run_offering(&[], script).unwrap_err().to_string();
        assert!(refused.contains("@lute/neoc-test/answer"), "{refused}");
        assert!(run_offering(&["@neoc/fs"], script).is_err());
        assert_eq!(run_offering(&["@lute/neoc-test/answer"], script).ok().as_deref(), Some("42"));
    }

    // A built-in module only the tests link, at `@neoc/neoctest`.
    #[allow(clippy::module_inception, clippy::must_use_candidate, clippy::missing_const_for_fn)]
    #[mlua_ir::module("@neoc/neoctest")]
    pub mod neoctest {
        /// The answer.
        pub fn answer() -> i64 {
            42
        }
    }

    // An embedder's built-in module with a namespaced name, as NeoCloud's `neocloud:http` is.
    #[allow(clippy::module_inception, clippy::must_use_candidate, clippy::missing_const_for_fn)]
    #[mlua_ir::module("neoctest:named")]
    pub mod named {
        /// The answer.
        pub fn answer() -> i64 {
            7
        }
    }

    #[test]
    fn an_embedders_namespaced_module_is_still_required_by_name_through_preload() {
        let script = "return tostring(require('neoctest:named').answer()) .. type(package.preload['neoctest:named']) \
                      .. type(package.preload['@neoc/neoctest'])";
        assert_eq!(
            run_on(crate::PackageConfig::default(), &[], script).ok().as_deref(),
            Some("7functionnil")
        );
        let refused = crate::PackageConfig::default().policed(Arc::new(Only(&[])));
        let error = run_on(refused, &[], "return require('neoctest:named')").unwrap_err().to_string();
        assert!(error.contains("permission denied for module \"neoctest:named\""), "{error}");
    }

    #[test]
    fn a_bare_name_not_found_is_told_the_built_in_it_may_mean() {
        let config = crate::PackageConfig::default;
        let error = run_on(config(), &[], "return require('neoctest')").unwrap_err().to_string();
        assert!(
            error.contains(r#"no field package.preload['neoctest'] — did you mean "@neoc/neoctest"?"#),
            "{error}"
        );
        // a namespaced built-in is both a preload entry and offered, and is listed once
        let error = run_on(config(), &[], "return require('neoctest:nam')").unwrap_err().to_string();
        assert_eq!(error.matches("neoctest:named").count(), 2, "{error}");
    }

    /// Who may load what: everything, or nothing but `allowed`, refused with the module's name.
    struct Only(&'static [&'static str]);

    impl RequirePolicy for Only {
        fn permit(&self, module: &str, site: &CallSite) -> Result<(), String> {
            if self.0.contains(&module) { Ok(()) } else { Err(format!("{module} refused at {site}")) }
        }
    }

    /// `script` on an engine `config` makes, reading `files`.
    fn run_on(config: crate::PackageConfig, files: &[(&str, &str)], script: &str) -> mlua::Result<String> {
        let source = MemorySource::new(
            files.iter().map(|(path, text)| ((*path).to_owned(), text.as_bytes().to_vec())),
        );
        let lua = mlua::Lua::new();
        crate::package::install(&lua, &config.reading(Arc::new(source)))?;
        lua.load(script).set_name("main.luau").eval()
    }

    #[test]
    fn a_built_in_module_is_mounted_at_neoc_whatever_the_project_says_and_loads_once() {
        let files = [
            (".luaurc", r#"{"aliases": {"neoc": "./mine", "NEOC": "./mine"}}"#),
            ("mine/neoctest.luau", "return { answer = function() return 'mine' end }"),
        ];
        let script = "local m = require('@neoc/neoctest') \
                      return tostring(m.answer()) .. tostring(m == require('@neoc/neoctest')) \
                      .. tostring(m == require('@NEOC/neoctest'))";
        assert_eq!(
            run_on(crate::PackageConfig::default(), &files, script).ok().as_deref(),
            Some("42truetrue")
        );
        // nor through a `.config.luau`
        let files = [
            (".config.luau", "return { luau = { aliases = { neoc = './mine' } } }"),
            ("mine/neoctest.luau", "return { answer = function() return 'mine' end }"),
        ];
        let script = "return tostring(require('@neoc/neoctest').answer())";
        assert_eq!(run_on(crate::PackageConfig::default(), &files, script).ok().as_deref(), Some("42"));
    }

    #[test]
    fn a_name_below_neoc_that_is_no_module_lists_the_closest() {
        let config = crate::PackageConfig::default;
        let error = run_on(config(), &[], "return require('@neoc/neoctst')").unwrap_err().to_string();
        assert!(
            error.contains(r#"unknown module "@neoc/neoctst" — did you mean "@neoc/neoctest"?"#),
            "{error}"
        );
        assert!(error.contains("available: @neoc/neoctest"), "{error}");
        let error = run_on(config(), &[], "return require('@neoc/neoctest/deeper')").unwrap_err().to_string();
        assert!(error.contains(r#"unknown module "@neoc/neoctest/deeper""#), "{error}");
        // the mount itself is a folder, not a module
        let error = run_on(config(), &[], "return require('@neoc')").unwrap_err().to_string();
        assert!(error.contains("no module present at resolved path"), "{error}");
    }

    #[test]
    fn a_built_in_module_is_there_only_when_the_engine_offers_it() {
        let script = "return tostring(require('@neoc/neoctest').answer())";
        let refused = run_offering(&[], script).unwrap_err().to_string();
        assert!(refused.contains(r#"unknown module "@neoc/neoctest""#), "{refused}");
        // offered under any other name, it is not offered under its own
        let refused = run_offering(&["@lute/neoc-test/answer", "neoctest", "lib:neoctest"], script)
            .unwrap_err()
            .to_string();
        assert!(refused.contains(r#"unknown module "@neoc/neoctest""#), "{refused}");
        assert_eq!(run_offering(&["@neoc/neoctest"], script).ok().as_deref(), Some("42"));
        // a requirer an embedder made without the engine's `package` has no built-in module to hand over
        let refused = run(&[], script).unwrap_err().to_string();
        assert!(refused.contains("module '@neoc/neoctest' is not offered here"), "{refused}");
    }

    #[test]
    fn a_built_in_module_is_granted_by_the_policy_under_its_neoc_name() {
        let script = "\nreturn tostring(require('@neoc/neoctest').answer())";
        let denied = crate::PackageConfig::default().policed(Arc::new(Only(&[])));
        let error = run_on(denied, &[], script).unwrap_err().to_string();
        assert!(error.contains("permission denied for module \"@neoc/neoctest\" at main.luau:2"), "{error}");
        let granted = crate::PackageConfig::default().policed(Arc::new(Only(&["@neoc/neoctest"])));
        assert_eq!(run_on(granted, &[], script).ok().as_deref(), Some("42"));
        // refused, it is not remembered: a later grant is asked again
        let refused_then = "local ok = pcall(require, '@neoc/neoctest') return tostring(ok)";
        let denied = crate::PackageConfig::default().policed(Arc::new(Only(&[])));
        assert_eq!(run_on(denied, &[], refused_then).ok().as_deref(), Some("false"));
    }

    #[test]
    fn a_former_built_in_name_says_its_new_name() {
        let config = crate::PackageConfig::default;
        let error = run_on(config(), &[], "return require('lib:neoctest')").unwrap_err().to_string();
        assert!(error.contains("lib:neoctest is now @neoc/neoctest"), "{error}");
        let error = run_on(config(), &[], "return require('std:neoctest')").unwrap_err().to_string();
        assert!(error.contains("std:neoctest is now @neoc/neoctest"), "{error}");
        // a former namespace with no module of that name now, or another namespace, is only not found
        let error = run_on(config(), &[], "return require('std:nothing')").unwrap_err().to_string();
        assert!(error.contains("module 'std:nothing' not found") && !error.contains("is now"), "{error}");
        let error = run_on(config(), &[], "return require('vnd:neoctest')").unwrap_err().to_string();
        assert!(!error.contains("is now"), "{error}");
    }

    #[test]
    fn lute_process_is_refused_by_an_engine_that_offers_nothing() {
        // The tests of `neoc-vm-core` link no native module but their own, so `@lute/process` is refused here either
        // way; the requirer is asked directly whether it offers the module by name.
        let offering = |allowed: &[&str]| {
            let allowed: Vec<String> = allowed.iter().map(|name| (*name).to_owned()).collect();
            LuteRequirer::new(Arc::new(MemorySource::default())).offering(Some(&allowed)).offers("process")
        };
        assert!(!offering(&[]));
        assert!(!offering(&["process", "lute/process", "@neoc/process"]));
        assert!(offering(&["@lute/process"]));
        assert!(LuteRequirer::new(Arc::new(MemorySource::default())).offers("process"));
    }

    #[test]
    fn two_init_files_are_ambiguous() {
        let files = [("pkg/init.luau", "return 1"), ("pkg/init.lua", "return 2")];
        assert!(run(&files, "return require('./pkg')").is_err_and(|e| e.to_string().contains("ambiguous")));
    }

    #[test]
    fn a_chunk_name_loses_only_a_trailing_line_number() {
        use super::without_line;
        assert_eq!(without_line("@lib/a.luau:12"), "@lib/a.luau");
        assert_eq!(without_line("@lib/a.luau"), "@lib/a.luau");
        assert_eq!(without_line("@a:b"), "@a:b");
    }

    /// A chunk with no file (`=name`) stands at the root of the source.
    #[test]
    fn a_chunk_with_no_file_requires_from_the_root() {
        let source = MemorySource::new([("x.luau".to_owned(), b"return 'x'".to_vec())]);
        let lua = mlua::Lua::new();
        lua.globals()
            .set("require", lua.create_require_function(LuteRequirer::new(Arc::new(source))).unwrap())
            .unwrap();
        let answer: String = lua.load("return require('./x')").set_name("=eval").eval().unwrap();
        assert_eq!(answer, "x");
    }

    /// A source whose files are all there, and none can be read: what a file vanishing after it was found looks like.
    /// With a reason it is a read that fails after the file was found (an I/O error), and the reason is the read's own.
    struct Unreadable(&'static str);

    impl crate::resolve::ModuleSource for Unreadable {
        fn read(&self, _path: &str) -> Option<Vec<u8>> {
            None
        }

        fn read_or_why(&self, path: &str) -> Result<Vec<u8>, String> {
            self.read(path).ok_or_else(|| self.0.to_owned())
        }

        fn exists(&self, path: &str) -> bool {
            path == "x.luau" || path == ".luaurc"
        }

        fn is_dir(&self, path: &str) -> bool {
            path.is_empty()
        }
    }

    /// A source that implements only what the trait requires, so `read_or_why` is its default.
    struct Gone;

    impl crate::resolve::ModuleSource for Gone {
        fn read(&self, _path: &str) -> Option<Vec<u8>> {
            None
        }

        fn exists(&self, path: &str) -> bool {
            path == "x.luau" || path == ".luaurc"
        }

        fn is_dir(&self, path: &str) -> bool {
            path.is_empty()
        }
    }

    /// What `require` says of a file found and then not read: the module's name and the reason, as a plain string, and
    /// never that it was not found.
    fn require_of(source: impl crate::resolve::ModuleSource + 'static) -> String {
        let lua = mlua::Lua::new();
        lua.globals()
            .set("require", lua.create_require_function(LuteRequirer::new(Arc::new(source))).unwrap())
            .unwrap();
        lua.load("return require('./x')").set_name("main.luau").eval::<String>().unwrap_err().to_string()
    }

    #[test]
    fn a_file_that_cannot_be_read_is_reported_by_name_and_reason() {
        let error = require_of(Unreadable("permission denied"));
        assert!(error.contains(r#"could not read module "./x.luau": permission denied"#), "{error}");
        assert!(!error.contains("could not resolve"), "{error}");
    }

    /// The reason is the one the read gave, whatever a second look at the file would say.
    #[test]
    fn a_read_that_fails_after_the_file_was_found_gives_its_own_reason() {
        let error = require_of(Unreadable("input/output error"));
        assert!(error.contains(r#"could not read module "./x.luau": input/output error"#), "{error}");
        assert!(!error.contains("gone or unreadable"), "{error}");
    }

    #[test]
    fn a_source_with_no_reason_to_give_says_the_file_is_gone_or_unreadable() {
        let error = require_of(Gone);
        assert!(error.contains(r#"could not read module "./x.luau": it is gone or unreadable"#), "{error}");
    }

    #[test]
    fn an_alias_with_a_plain_path_resolves_from_the_root() {
        let files = [(".luaurc", r#"{"aliases": {"util": "lib/util"}}"#), ("lib/util.luau", "return 'util'")];
        let answer = run(&files, "return require('@util')");
        assert_eq!(answer.as_deref().map_err(ToString::to_string), Ok("util"));
    }

    /// `.config.luau` is read as `.luaurc` is, for the files under its folder.
    #[test]
    fn an_alias_in_config_luau_resolves_for_the_files_under_it() {
        let files = [
            ("tools/.config.luau", "return { luau = { aliases = { shared = './common' } } }"),
            ("tools/common/thing.luau", "return 'thing'"),
            ("tools/use.luau", "return require('@shared/thing')"),
        ];
        assert_eq!(run(&files, "return require('./tools/use')").ok().as_deref(), Some("thing"));
    }

    /// Luau reads a configuration into a small buffer first and asks again, with a bigger one, when it does not fit:
    /// the second read gets the same bytes.
    #[test]
    fn an_alias_in_a_configuration_bigger_than_luaus_first_buffer_resolves() {
        let padding =
            (0..200).map(|n| format!("\"pad{n}\": \"./lib/pad{n}\", ")).collect::<Vec<_>>().concat();
        let config = format!(r#"{{"aliases": {{{padding}"util": "./lib/util"}}}}"#);
        assert!(config.len() > 4096, "the configuration must outgrow Luau's first buffer");
        let files = [(".luaurc", config.as_str()), ("lib/util.luau", "return 'util'")];
        let answer = run(&files, "return require('@util')");
        assert_eq!(answer.as_deref().map_err(ToString::to_string), Ok("util"));
    }

    /// The configuration kept for Luau's buffer retry is released when resolution moves on, and when loading begins.
    #[test]
    fn the_configuration_bytes_are_released_once_resolution_moves_on() {
        use mlua::luau::Require;
        let source = MemorySource::new([
            ("lib/.luaurc".to_owned(), b"{}".to_vec()),
            ("lib/x.luau".to_owned(), b"return 1".to_vec()),
        ]);
        let mut requirer = LuteRequirer::new(Arc::new(source));
        let held = |requirer: &LuteRequirer| requirer.config.lock().is_ok_and(|c| c.is_some());
        let at_lib = |requirer: &mut LuteRequirer| {
            assert!(requirer.reset("@lib/x.luau").is_ok() && requirer.to_parent().is_ok());
        };
        at_lib(&mut requirer);
        assert!(requirer.has_config() && held(&requirer));
        assert_eq!(requirer.config().ok().as_deref(), Some(&b"{}"[..]));
        assert_eq!(requirer.config().ok().as_deref(), Some(&b"{}"[..]), "the retry gets the bytes again");
        assert!(requirer.to_parent().is_ok() && !held(&requirer), "navigation releases them");
        at_lib(&mut requirer);
        assert!(requirer.has_config() && held(&requirer));
        assert!(requirer.reset("@lib/x.luau").is_ok() && !held(&requirer), "reset releases them");
        assert!(requirer.to_parent().is_ok() && requirer.has_config() && held(&requirer));
        let lua = mlua::Lua::new();
        let _ = requirer.loader(&lua);
        assert!(!held(&requirer), "loading releases them");
    }

    /// A named pipe where a configuration would be is not a configuration: reading it would wait for a writer. The
    /// regular `.config.luau` beside it is the folder's configuration.
    #[cfg(unix)]
    #[test]
    fn a_named_pipe_at_luaurc_is_passed_over() {
        let dir = std::env::temp_dir().join(format!("neoc-luaurc-fifo-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("lib")).unwrap();
        std::fs::write(dir.join("lib/util.luau"), "return 'util'").unwrap();
        std::fs::write(dir.join(".config.luau"), "return { luau = { aliases = { util = './lib/util' } } }")
            .unwrap();
        let status = std::process::Command::new("mkfifo").arg(dir.join(".luaurc")).status().unwrap();
        assert!(status.success(), "mkfifo failed");
        // Run where a hang can be told from an answer: a resolver that opens the pipe never returns.
        let (send, receive) = std::sync::mpsc::channel();
        let main = dir.join("main.luau");
        std::thread::spawn(move || {
            let lua = mlua::Lua::new();
            let require = lua.create_require_function(LuteRequirer::new(Arc::new(crate::resolve::FsSource)));
            let answer = require.and_then(|require| lua.globals().set("require", require)).and_then(|()| {
                lua.load("return require('@util')").set_name(format!("@{}", main.display())).eval::<String>()
            });
            let _ = send.send(answer.map_err(|error| error.to_string()));
        });
        let answer = receive.recv_timeout(std::time::Duration::from_secs(5));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(answer, Ok(Ok("util".to_owned())), "a pipe at .luaurc must not be opened");
    }

    #[test]
    fn a_project_alias_resolves_from_its_configuration() {
        let files =
            [(".luaurc", r#"{"aliases": {"util": "./lib/util"}}"#), ("lib/util/init.luau", "return 'util'")];
        assert_eq!(run(&files, "return require('@util')").ok().as_deref(), Some("util"));
    }
}
