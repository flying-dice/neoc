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

use crate::engine::{load_on, load_source, module_environment};
use crate::lute::LuteModule;
use crate::modules::{call_site, permission_denied, policy};
use crate::package::Natives;
use crate::resolve::{ModuleSource, NATIVE_EXTENSION, PathStyle, gone_or_unreadable, normalize};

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
    /// The module or folder below the root, as Luau's navigator walks it: normalised where it was reset or jumped to,
    /// then a `/` and a component for each step into a child, as Lute's `ModulePath` has it, so `a\b` from an alias's
    /// path is one component on every system and `..` removes it whole. `""` is the source's root; an absolute path
    /// starts at its own ([`PathStyle::root`]). The file system reads it [normalised](Self::file_path).
    path: String,
    /// The file `path` resolves to, with its extension, as the file system reads it; `None` for a folder with no `init`
    /// file.
    resolved: Option<String>,
    /// The native module `resolved` stands for, below `@lute` (found once, when the path resolved).
    native: Option<&'static LuteModule>,
    /// The built-in module `resolved` stands for, below `@neoc`, by its name (`@neoc/fs`).
    built_in: Option<&'static str>,
    /// The configuration file [`has_config`](Require::has_config) found, read, for [`config`](Require::config) to hand
    /// over: mlua asks for it right after.
    config: std::sync::Mutex<Option<Vec<u8>>>,
    /// Why the path being walked cannot be resolved, once a step up went above the outermost `..` a relative path names:
    /// the rest of the path is walked to a module whose loader raises this. A step up is taken this way whether it is a
    /// `..` of the path or of an alias's value, or a step of the search for configuration; only the search then asks
    /// whether there is configuration there ([`has_config`](Require::has_config)), which ends it.
    refused: std::sync::Mutex<Option<String>>,
    /// Whether the search for configuration reached the outermost `..` and ended there: its next step up finds nothing.
    search_ended: std::sync::atomic::AtomicBool,
    /// The native modules offered, by their `@lute/` names (`None`: every one the program links), as
    /// [`PackageConfig::allowed`](crate::package::PackageConfig::allowed) offers the built-in ones.
    allowed: Option<Arc<[String]>>,
    /// What finds and loads a native library (`<name>.so`, `<name>.dylib`) where a `.luau` file would resolve
    /// (decision 033); `None` where the engine has none, and then no library is ever looked for.
    libraries: Option<Arc<Natives>>,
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

/// The registry key of the file each global table's code was read from ([`note_file`]), with weak keys.
const FILES: &str = "neoc.luau_require.files";

/// The table with weak keys the registry holds at `key` (made the first time).
fn weak_keyed(lua: &Lua, key: &str) -> mlua::Result<mlua::Table> {
    if let Some(table) = lua.named_registry_value::<Option<mlua::Table>>(key)? {
        return Ok(table);
    }
    let table = lua.create_table()?;
    let weak = lua.create_table()?;
    weak.raw_set("__mode", "k")?;
    table.set_metatable(Some(weak))?;
    lua.set_named_registry_value(key, &table)?;
    Ok(table)
}

/// The global tables of Lute's library's files, as a table with weak keys (made the first time).
fn library_globals(lua: &Lua) -> mlua::Result<mlua::Table> {
    weak_keyed(lua, LIBRARY_GLOBALS)
}

/// Records that the code running on `globals` was read from `file`, by the path its source read it: what a call site
/// in that code is told by ([`file_of`]), as its chunk name (`./a/b.lua`) may be another file's too (`a\b.lua` and
/// `a/b.lua` where `\` is no separator). A module found by path runs on a global table of its own in a read-only
/// engine, and is noted when it loads; the script an embedder runs is noted with [`note_script`].
///
/// # Errors
/// The record cannot be made.
pub fn note_file(lua: &Lua, globals: &mlua::Table, file: &str) -> mlua::Result<()> {
    weak_keyed(lua, FILES)?.raw_set(globals, file)
}

/// Records that the script about to run on the engine's global table was read from `file` ([`note_file`]).
///
/// # Errors
/// The record cannot be made.
pub fn note_script(lua: &Lua, file: &str) -> mlua::Result<()> {
    note_file(lua, &lua.globals(), file)
}

/// The file the code of `function`, in the chunk named `chunk` (without its `@`), was read from: the one noted for its
/// global table ([`note_file`]), when that file is the one Lute names `chunk`. `None` for code no file was noted for,
/// and for other code on a noted table (a chunk `luau.load` named), whose own name is all there is to go by.
#[must_use]
pub fn file_of(lua: &Lua, function: &Function, chunk: &str) -> Option<String> {
    let globals = function.environment()?;
    let file = weak_keyed(lua, FILES).and_then(|files| files.raw_get::<Option<String>>(globals)).ok()??;
    (crate::resolve::lute_path(&file) == chunk).then_some(file)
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
            refused: std::sync::Mutex::default(),
            search_ended: std::sync::atomic::AtomicBool::new(false),
            allowed: None,
            libraries: None,
            caller: None,
        }
    }

    /// Reads the requiring chunk from `caller` when the chunk mlua names is the engine's `require` ([`REQUIRE_CHUNK`]).
    #[must_use]
    pub fn noting(mut self, caller: Caller) -> Self {
        self.caller = Some(caller);
        self
    }

    /// Finds native libraries where a `.luau` file would resolve, and loads them with `libraries` (the permission for the
    /// library's name, the ABI check, `luaopen_<name>`).
    #[must_use]
    pub(crate) fn finding_libraries(mut self, libraries: Arc<Natives>) -> Self {
        self.libraries = Some(libraries);
        self
    }

    /// The file of the file system the native loader opens for `file`, when `file` is a native library the engine can
    /// open: a path with this platform's library extension that the source puts on the file system
    /// ([`ModuleSource::library_file`]: the file system's own path, or a compiled executable's library where it was extracted;
    /// never a path of the working directory for an archive) and that the native loader finds there.
    fn library_file(&self, file: &str) -> Option<String> {
        if !file.strip_suffix(NATIVE_EXTENSION).is_some_and(|rest| rest.ends_with('.')) {
            return None;
        }
        let libraries = self.libraries.as_ref()?;
        self.source.library_file(file).filter(|opened| libraries.has_library(opened))
    }

    /// Whether `file` is a native library the engine can open ([`library_file`](Self::library_file)).
    fn is_library(&self, file: &str) -> bool {
        self.library_file(file).is_some()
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
            Root::Source => self.source.exists(path) || self.is_library(path),
            Root::Mount(mount) => neoc_vm_lute::file(mount, path).is_some(),
            Root::Native => crate::lute::file(path).is_some_and(|module| self.offers(module.name)),
            Root::BuiltIn => self.built_in_of(path).is_some(),
        }
    }

    /// How paths below `root` are read: the script's files as their source reads them (on Windows `\` separates and
    /// `//server/share` is a root), Lute's and `@neoc`'s as the `/`-separated names they are.
    fn style(&self, root: Root) -> PathStyle {
        match root {
            Root::Source => self.source.path_style(),
            Root::Mount(_) | Root::Native | Root::BuiltIn => PathStyle::Posix,
        }
    }

    /// The navigator's `path` below `root` as the file system reads it, normalised by the source's style (on Windows
    /// `a\b` is the folder `a/b`), as Lute hands the path it walked to the file system.
    fn file_path(&self, root: Root, path: &str) -> String {
        self.style(root).normalize(path)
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

    /// The file a module path names: `path.luau` or `path.lua` or a native library `path.so` / `path.dylib`, else
    /// `path/init.luau` or `path/init.lua` (a library has no `init`). A folder with none is a step on the way
    /// (`Ok(None)`); two candidates are ambiguous.
    fn resolve(&self, root: Root, path: &str) -> Result<Option<String>, NavigateError> {
        let mut found = None;
        // the last component as the navigator walked it, as Lute's `ModulePath::getRealPath` tells an `init` module
        let is_init = path.rsplit('/').next() == Some("init");
        let file_path = self.file_path(root, path);
        if !path.is_empty() && !is_init {
            for extension in EXTENSIONS {
                let candidate = format!("{file_path}.{extension}");
                if self.is_file(root, &candidate) && found.replace(candidate).is_some() {
                    return Err(NavigateError::Ambiguous);
                }
            }
            let candidate = format!("{file_path}.{NATIVE_EXTENSION}");
            if root == Root::Source && self.is_library(&candidate) && found.replace(candidate).is_some() {
                return Err(NavigateError::Ambiguous);
            }
        }
        if self.is_dir(root, &file_path) {
            for extension in EXTENSIONS {
                let candidate = self.style(root).join(&file_path, &format!("init.{extension}"));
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

    /// Why the path being walked cannot be resolved, when a step up went above what neoc resolves.
    fn refusal(&self) -> Option<String> {
        self.refused.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
    }

    /// Sets (or, with `None`, clears) why the path being walked cannot be resolved.
    fn set_refusal(&self, refusal: Option<String>) {
        *self.refused.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = refusal;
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
            crate::package::note_native(lua, (module.open)(lua)?)
        })
    }
}

/// The module a file is, as Luau's require-by-string names it: the path without its extension, and a folder for its
/// `init` file (`test/init.luau` is the module `test`), wherever the folder is, as Lute's `ModulePath` takes every
/// `init` file for its folder (`lute/require/src/modulepath.cpp:18-37`, on the absolute path, so `init.luau` where neoc
/// runs is that folder, the source's root `""`, and `../init.luau` is `..`). Only a Luau file (`.luau`, `.lua`) is an
/// `init` file: a file named `init` is itself, and so is one whose name only ends in `init` (`pluginsinit.luau`). A root,
/// as `style` reads paths, keeps its separator (`/init.luau` is `/`; `C:/init.luau` is `C:/` on Windows, and the folder
/// `C:` elsewhere).
fn module_of(file: &str, style: PathStyle) -> &str {
    let Some(module) = EXTENSIONS
        .iter()
        .find_map(|extension| file.strip_suffix(extension).and_then(|rest| rest.strip_suffix('.')))
    else {
        return file;
    };
    match module.strip_suffix("init") {
        Some("") => "",
        // `init` is the whole last component, or the file is not an `init` file (`//server/pluginsinit`)
        Some(folder) if !folder.ends_with('/') => module,
        Some(root) if style.root(root) == Some(root) => root,
        Some(folder) => &folder[..folder.len() - 1],
        None => module,
    }
}

/// A module's loader that raises `message` as a plain string, as Luau raises its own refusals, from the engine's
/// `require`'s chunk, so no frame of it is taken for the caller's. It calls the engine's own `error`
/// ([`built_ins`](crate::engine::built_ins)), whatever the script made of its global `error`.
fn raising(lua: &Lua, message: String) -> mlua::Result<Function> {
    let chunk = lua.load("error((...), 0)").set_name(REQUIRE_CHUNK);
    chunk.set_environment(crate::engine::built_ins(lua)?).into_function()?.bind(message)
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
        self.set_refusal(None);
        self.search_ended.store(false, std::sync::atomic::Ordering::Relaxed);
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
        // a file of the script's name is normalised as Lute's `FileVfs::doReset` normalises it, `\` a separator too,
        // with the root its source has (`//x` is a network root only on Windows)
        let (root, file) = mounted.unwrap_or_else(|| {
            let file = chunk_name.strip_prefix('@').unwrap_or(chunk_name);
            (Root::Source, self.style(Root::Source).lute_normalize(file))
        });
        // A chunk's name is its file; the requirer stands at the file's module, which `@self` names and whose parent
        // `./` is relative to. A chunk with no file behind it (a script handed over as text) still stands where its
        // name says.
        let path = module_of(&file, self.style(root)).to_owned();
        let resolved = self.is_file(root, &file).then_some(file);
        (self.root, self.path, self.resolved, self.native, self.built_in) =
            (root, path, resolved, None, None);
        Ok(())
    }

    fn jump_to_alias(&mut self, path: &str) -> Result<(), NavigateError> {
        // as Lute's `FileVfs::jumpToAlias` (through `doReset`) normalises an alias's path, `\` a separator too, with the
        // root its source has
        self.go(Root::Source, self.style(Root::Source).lute_normalize(path))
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
        if self.search_ended.load(std::sync::atomic::Ordering::Relaxed) {
            return Err(NavigateError::NotFound);
        }
        if self.refusal().is_some() {
            // the path already climbed above what neoc resolves: the rest of it is walked only to reach the refusal
            return Ok(());
        }
        let root = self.style(self.root).root(&self.path);
        if self.path.is_empty() || root == Some(self.path.as_str()) {
            // The source's root (for the file system the folder neoc runs in, which a path does not climb above: story
            // 031), or the root an absolute path is below (`/`; on Windows `C:/` or a network share): Luau stops
            // looking for configuration here, and a path cannot climb above it.
            return Err(NavigateError::NotFound);
        }
        if self.path.rsplit('/').next() == Some("..") {
            // A path that ends in `..` stands above the source's root: what is above it is not known from the path.
            // A step up from here is told why it cannot be taken, not that a parent is missing: the walk goes on to a
            // module whose loader raises that, as a plain string, as Luau's own refusals are (Luau gives a step no
            // words of its own, and mlua raises a step's error as a value of its own). The search for configuration
            // takes the same step, and ends at its next question (`has_config`).
            self.set_refusal(Some(format!(
                "could not get parent of \"{}\": neoc does not resolve a path above its leading \"..\" yet",
                self.path
            )));
            return Ok(());
        }
        // the last component goes, whole (Lute's `ModulePath::toParent`), and what is left of an absolute path is never
        // less than its root: the parent of `/tools` is `/`, not the source's root
        let parent = match (self.path.rsplit_once('/'), root) {
            (Some((parent, _)), Some(root)) if parent.len() < root.len() => root,
            (Some((parent, _)), _) => parent,
            (None, _) => "",
        };
        self.go(self.root, parent.to_owned())
    }

    fn to_child(&mut self, name: &str) -> Result<(), NavigateError> {
        if self.refusal().is_some() {
            return Ok(());
        }
        // the component as Luau's navigator hands it over, split only at `/` (`a\b` from an alias's path is one, as Lute's
        // `ModulePath::toChild` keeps it); only the file system reads it normalised (`file_path`)
        let path = crate::resolve::child(&self.path, name);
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
        self.refusal().is_some() || self.resolved.as_deref().is_some_and(|file| self.is_file(self.root, file))
    }

    fn cache_key(&self) -> String {
        if let Some(refusal) = self.refusal() {
            // its loader raises, so nothing is ever kept under it
            return format!("refused:{refusal}");
        }
        let file = self.resolved.as_deref().unwrap_or(&self.path);
        match self.root {
            // the file, as Lute keys a file by its real path (`RequireVfs::getCacheKey`), not by its chunk name, and as
            // its source reads the path: `a\b.luau` and `a/b.luau` are one file and one key on Windows, and two where
            // `\` is no separator, though both are named `./a/b.luau`
            Root::Source if let Some(opened) = self.library_file(file) => {
                // one library is one module however it was reached (a relative path, an absolute alias, a link): it
                // runs `luaopen_` once, and the key is the real path of the file opened
                let normalised = self.style(Root::Source).normalize(&opened);
                format!(
                    "file:{}",
                    std::fs::canonicalize(&normalised)
                        .map_or(normalised, |real| { real.to_string_lossy().into_owned() })
                )
            }
            Root::Source => format!("file:{}", self.style(Root::Source).normalize(file)),
            Root::Mount(_) | Root::Native | Root::BuiltIn => self.chunk_name(file),
        }
    }

    fn has_config(&self) -> bool {
        if self.refusal().is_some() {
            // Only the search for configuration asks this after a step up: the step it took above what neoc resolves
            // ends it, and it stays where it was (whose configuration it has read).
            self.set_refusal(None);
            self.search_ended.store(true, std::sync::atomic::Ordering::Relaxed);
            self.config.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take();
            return false;
        }
        // Only a regular file is a configuration: a named pipe or a device there would block the read.
        let folder = self.file_path(self.root, &self.path);
        let found = (self.root == Root::Source && self.source.is_dir(&folder))
            .then(|| {
                let style = self.style(Root::Source);
                CONFIGS.iter().map(|config| style.join(&folder, config)).find_map(|config| {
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
        if let Some(refusal) = self.refusal() {
            return raising(lua, refusal);
        }
        let file = self.resolved.as_deref().unwrap_or(&self.path);
        if let Some(module) = self.native {
            return Self::native_loader(lua, module);
        }
        if let (Root::Source, Some(libraries)) = (self.root, &self.libraries)
            && let Some(opened) = self.resolved.as_deref().and_then(|file| self.library_file(file))
        {
            return libraries.library_loader(lua, file, &opened);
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
                // string raised by the engine's own `error`. Lute reads such a file as empty and then complains of its
                // return value (`.issues/lute/an-unreadable-module-is-read-as-empty.md`)
                let name = self.chunk_name(file);
                let message = format!(
                    "could not read module \"{}\": {reason}",
                    name.strip_prefix('@').unwrap_or(&name)
                );
                return raising(lua, message);
            }
        };
        neoc_moved::keep_source(lua, &self.chunk_name(file), &bytes)?;
        let chunk = load_source(lua, bytes.as_slice()).set_name(self.chunk_name(file));
        // In an engine made read-only, each module runs on a global table of its own, as Lute runs it; a file of Lute's
        // library always does, so its code is known to be the library's
        let globals = match self.root {
            Root::Mount(_) => Some(library_environment(lua)?),
            Root::Source | Root::Native | Root::BuiltIn => module_environment(lua)?,
        };
        // a call site in the module's code is told the file it was read from, not only its name
        if let (Root::Source, Some(globals)) = (self.root, &globals) {
            note_file(lua, globals, file)?;
        }
        let chunk = match globals {
            Some(globals) => load_on(lua, globals, chunk)?,
            None => chunk.into_function()?,
        };
        // Two threads that require the module while its top level waits share that one run (the engine's `require`)
        let once =
            lua.try_app_data_ref::<crate::package::RequireOnce>().ok().flatten().map(|once| once.0.clone());
        match once {
            Some(wrap) => {
                let name = self.chunk_name(file);
                let label = name.strip_prefix('@').unwrap_or(&name).to_owned();
                wrap.call((format!("path:{}", self.cache_key()), label, chunk))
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
    use crate::resolve::{MemorySource, PathStyle};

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

    /// A requiring chunk named with `\` (a Windows path, as an embedder or `luau.load` may name it) requires from its
    /// own folder, as Lute normalises the name it resets to (`FileVfs::doReset`); the module it finds is named with
    /// `/`.
    #[test]
    fn a_chunk_named_with_backslashes_requires_from_its_folder() {
        let lua = mlua::Lua::new();
        let source =
            MemorySource::new([("lib/sub/b.luau".to_owned(), b"return debug.info(1, 's')".to_vec())]);
        lua.globals()
            .set("require", lua.create_require_function(LuteRequirer::new(Arc::new(source))).unwrap())
            .unwrap();
        let named: String = lua.load("return require('./b')").set_name(r"@lib\sub\main.luau").eval().unwrap();
        assert_eq!(named, "./lib/sub/b.luau");
    }

    /// An alias whose path is written with `\` resolves as the same path written with `/`, as Lute's has it.
    #[test]
    fn an_alias_written_with_backslashes_resolves() {
        let files =
            [(".luaurc", r#"{"aliases": {"util": "lib\\util"}}"#), ("lib/util.luau", "return 'util'")];
        let answer = run(&files, "return require('@util')");
        assert_eq!(answer.as_deref().map_err(ToString::to_string), Ok("util"));
    }

    /// Files by the exact path asked for, as an operating system of `style` is handed it: nothing is normalised, so a
    /// test sees the path a lookup reaches the files with, but on Windows `\` is a separator, so `a\b.luau` opens the
    /// file `a/b.luau`.
    struct ExactSource(std::collections::HashMap<String, Vec<u8>>, PathStyle);

    impl ExactSource {
        /// Files on Linux or macOS.
        fn new(files: &[(&str, &str)]) -> Arc<Self> {
            Self::styled(files, PathStyle::Posix)
        }

        /// Files on Windows.
        fn windows(files: &[(&str, &str)]) -> Arc<Self> {
            Self::styled(files, PathStyle::Windows)
        }

        fn styled(files: &[(&str, &str)], style: PathStyle) -> Arc<Self> {
            let files = files.iter().map(|(path, text)| ((*path).to_owned(), text.as_bytes().to_vec()));
            Arc::new(Self(files.collect(), style))
        }

        /// `path` as the operating system reads it.
        fn opened(&self, path: &str) -> String {
            match self.1 {
                PathStyle::Posix => path.to_owned(),
                PathStyle::Windows => path.replace('\\', "/"),
            }
        }
    }

    impl crate::resolve::ModuleSource for ExactSource {
        fn read(&self, path: &str) -> Option<Vec<u8>> {
            self.0.get(&self.opened(path)).cloned()
        }

        fn is_dir(&self, path: &str) -> bool {
            let path = self.opened(path);
            let folder = if path.ends_with('/') { path.clone() } else { format!("{path}/") };
            path.is_empty() || self.0.keys().any(|file| file.starts_with(&folder))
        }

        fn path_style(&self) -> PathStyle {
            self.1
        }
    }

    /// Files in memory, by their names (normalised).
    fn memory(files: &[(&str, &str)]) -> Arc<MemorySource> {
        Arc::new(MemorySource::new(
            files.iter().map(|(path, text)| ((*path).to_owned(), text.as_bytes().to_vec())),
        ))
    }

    /// `script` run as the chunk `chunk`, requiring from `source`: its answer, or the error's text.
    fn run_from(
        source: Arc<dyn crate::resolve::ModuleSource>,
        chunk: &str,
        script: &str,
    ) -> Result<String, String> {
        let lua = mlua::Lua::new();
        let require = lua.create_require_function(LuteRequirer::new(source)).map_err(|e| e.to_string())?;
        lua.globals().set("require", require).map_err(|e| e.to_string())?;
        lua.load(script).set_name(chunk).eval::<String>().map_err(|e| e.to_string())
    }

    /// On Windows, an alias to a network folder (`\\server\share\util`) reaches the files at that network root, written
    /// `//server/share/...` (which Windows opens as the same network path), not at `/server/share/...` on the current
    /// drive; the module is named from that root too. On Linux and macOS the same alias is the absolute path
    /// `/server/share/util`, as Lute normalises it there.
    #[test]
    fn an_alias_to_a_network_folder_keeps_its_root_on_windows() {
        let files = [
            // a Luau string, so the alias's path has one `\` where it is written `\\` (Luau's JSON keeps escapes)
            (".config.luau", r#"return { luau = { aliases = { util = "\\\\server\\share\\util" } } }"#),
            ("//server/share/util.luau", "return debug.info(1, 's')"),
            ("/server/share/util.luau", "return 'absolute ' .. debug.info(1, 's')"),
        ];
        let answer = run_from(ExactSource::windows(&files), "main.luau", "return require('@util')");
        assert_eq!(answer.as_deref(), Ok("//server/share/util.luau"));
        let answer = run_from(ExactSource::new(&files), "main.luau", "return require('@util')");
        assert_eq!(answer.as_deref(), Ok("absolute /server/share/util.luau"));
    }

    /// On Windows, a script whose chunk is named at a network root, written either way, requires its neighbours from
    /// that root, and their own neighbours from there: every join keeps the root, and a path does not climb above the
    /// share.
    #[test]
    fn a_chunk_at_a_network_root_requires_from_that_root_on_windows() {
        let files = [
            ("//server/share/lib/a.luau", "return require('./b') .. require('../c')"),
            ("//server/share/lib/b.luau", "return 'b'"),
            ("//server/share/c.luau", "return 'c'"),
            ("/server/share/lib/a.luau", "return 'the current drive'"),
            ("//server/x.luau", "return 'above the share'"),
        ];
        for chunk in ["@//server/share/main.luau", r"@\\server\share\main.luau"] {
            let answer = run_from(ExactSource::windows(&files), chunk, "return require('./lib/a')");
            assert_eq!(answer.as_deref(), Ok("bc"), "{chunk}");
        }
        let answer =
            run_from(ExactSource::windows(&files), "@//server/share/main.luau", "return require('../x')");
        assert!(answer.is_err(), "{answer:?}");
    }

    /// On Linux and macOS a leading `//` is the root, `/` (`//opt/project/main.luau` is `/opt/project/main.luau`), so
    /// a script named so requires from its folder and climbs above it as from any absolute path: there is no network
    /// share to stop at.
    #[test]
    fn a_double_slash_is_the_root_on_posix() {
        let files = [
            ("/opt/project/lib.luau", "return 'lib'"),
            ("/opt/shared.luau", "return 'shared ' .. debug.info(1, 's')"),
            ("/server/x.luau", "return 'x'"),
            ("/server/share/main.luau", "return require('../x')"),
        ];
        let answer = run_from(
            ExactSource::new(&files),
            "@//opt/project/main.luau",
            "return require('./lib') .. ', ' .. require('../shared')",
        );
        assert_eq!(answer.as_deref(), Ok("lib, shared /opt/shared.luau"));
        let answer =
            run_from(ExactSource::new(&files), "@//server/share/main.luau", "return require('../x')");
        assert_eq!(answer.as_deref(), Ok("x"));
    }

    /// An alias to the root (`/`, on Windows the current drive's) reaches the files below it: joining keeps the root's
    /// one separator, so `/` and `tools` are `/tools`, never the network path `//tools`.
    #[test]
    fn an_alias_to_the_root_reaches_the_files_below_it() {
        let files = [
            (".luaurc", r#"{"aliases": {"root": "/"}}"#),
            ("/tools/helper.luau", "return debug.info(1, 's')"),
            ("//tools/helper.luau", "return 'a network path'"),
        ];
        for source in [ExactSource::new(&files), ExactSource::windows(&files)] {
            let answer = run_from(source, "main.luau", "return require('@root/tools/helper')");
            assert_eq!(answer.as_deref(), Ok("/tools/helper.luau"));
        }
    }

    /// Below a root (`/`; on Windows also a drive's, `C:/`, and a network share's, `//server/share`) the parent of a
    /// folder is that root, never the folder neoc runs in, and a path cannot climb above it: `..` there fails as it does
    /// at the source's own root.
    #[test]
    fn a_path_climbs_to_its_root_and_no_further() {
        let files = [
            // a Luau string, so `\\` is one `\` (Luau's JSON keeps escapes)
            (
                ".config.luau",
                r#"return { luau = { aliases = { root = "/", drive = "C:\\", share = "\\\\server\\share" } } }"#,
            ),
            ("helper.luau", "return 'the working directory'"),
            ("/tools/x.luau", "return 'x'"),
            ("/helper.luau", "return debug.info(1, 's')"),
            ("C:/tools/x.luau", "return 'x'"),
            ("C:/helper.luau", "return debug.info(1, 's')"),
            ("//server/share/tools/x.luau", "return 'x'"),
            ("//server/share/helper.luau", "return debug.info(1, 's')"),
        ];
        // files in memory with absolute names, as an embedder may hold them, have the root `/` too
        let sources: [(&str, Arc<dyn crate::resolve::ModuleSource>); 3] = [
            ("posix", ExactSource::new(&files)),
            ("windows", ExactSource::windows(&files)),
            ("memory", memory(&files)),
        ];
        for (name, source) in sources {
            let answer = run_from(source.clone(), "main.luau", "return require('@root/tools/../helper')");
            assert_eq!(answer.as_deref(), Ok("/helper.luau"), "{name}");
            let answer = run_from(source, "main.luau", "return require('@root/../helper')");
            assert!(answer.as_ref().is_err_and(|e| e.contains("could not get parent")), "{name}: {answer:?}");
        }
        let windows = ExactSource::windows(&files);
        for (alias, file) in [("drive", "C:/helper.luau"), ("share", "//server/share/helper.luau")] {
            let script = format!("return require('@{alias}/tools/../helper')");
            assert_eq!(run_from(windows.clone(), "main.luau", &script).as_deref(), Ok(file), "{alias}");
            let script = format!("return require('@{alias}/../helper')");
            let answer = run_from(windows.clone(), "main.luau", &script);
            assert!(
                answer.as_ref().is_err_and(|e| e.contains("could not get parent")),
                "{alias}: {answer:?}"
            );
        }
    }

    /// A script named by an absolute path looks for configuration up to the root it is below and reads the root's own
    /// (`/.luaurc`, on Windows `C:/.luaurc` too), never the configuration of the folder neoc runs in.
    #[test]
    fn a_configuration_search_from_an_absolute_path_ends_at_its_root() {
        let files = [
            (".luaurc", r#"{"aliases": {"util": "./cwd"}}"#),
            ("cwd.luau", "return 'the working directory'"),
            ("/.luaurc", r#"{"aliases": {"util": "./lib/util"}}"#),
            ("/project/main.luau", "return 'main'"),
            ("/lib/util.luau", "return debug.info(1, 's')"),
            ("C:/.luaurc", r#"{"aliases": {"util": "./lib/util"}}"#),
            ("C:/project/main.luau", "return 'main'"),
            ("C:/lib/util.luau", "return debug.info(1, 's')"),
        ];
        let sources: [(&str, Arc<dyn crate::resolve::ModuleSource>); 3] = [
            ("posix", ExactSource::new(&files)),
            ("windows", ExactSource::windows(&files)),
            ("memory", memory(&files)),
        ];
        for (name, source) in sources {
            let answer = run_from(source, "@/project/main.luau", "return require('@util')");
            assert_eq!(answer.as_deref(), Ok("/lib/util.luau"), "{name}");
        }
        let answer =
            run_from(ExactSource::windows(&files), r"@C:\project\main.luau", "return require('@util')");
        assert_eq!(answer.as_deref(), Ok("C:/lib/util.luau"));
    }

    /// A script named by a relative path that starts above the source's root (`../project/main.luau`, a sibling of the
    /// folder neoc runs in) climbs as far as that leading `..` and no further: the parent of `..` is not known from the
    /// path, and it is never the source's root, which is below it. So the configuration search reads `../project` and
    /// `..`, never the working folder's, and `../../x` is refused rather than read from the working folder.
    #[test]
    fn a_path_that_starts_above_the_root_climbs_to_its_leading_parent_and_stops() {
        let files = [
            ("../.luaurc", r#"{"aliases": {"above": "./project/lib"}}"#),
            ("../project/main.luau", "return 'main'"),
            ("../project/lib.luau", "return debug.info(1, 's')"),
            ("../sibling.luau", "return 'sibling'"),
            (".luaurc", r#"{"aliases": {"here": "./x"}}"#),
            ("x.luau", "return 'the working folder'"),
        ];
        let sources: [(&str, Arc<dyn crate::resolve::ModuleSource>); 2] =
            [("posix", ExactSource::new(&files)), ("windows", ExactSource::windows(&files))];
        for (name, source) in sources {
            let script = "return require('@above') .. ', ' .. require('../sibling')";
            let answer = run_from(source.clone(), "@../project/main.luau", script);
            assert_eq!(answer.as_deref(), Ok("../project/lib.luau, sibling"), "{name}");
            let answer = run_from(source.clone(), "@../project/main.luau", "return require('@here')");
            assert!(
                answer.as_ref().is_err_and(|e| e.contains("@here is not a valid alias")),
                "{name}: {answer:?}"
            );
            // the refusal says why: the path climbs above the leading `..` of the script's path
            let script = "local ok, e = pcall(require, '../../x') return `{ok} {typeof(e)} {e}`";
            let answer = run_from(source, "@../project/main.luau", script);
            assert_eq!(
                answer.as_deref(),
                Ok(
                    r#"false string could not get parent of "..": neoc does not resolve a path above its leading ".." yet"#
                ),
                "{name}"
            );
        }
    }

    /// An alias whose relative value climbs above the outermost `..` (`shared = "../shared"` in `../.luaurc`, for a
    /// script run as `../project/main.luau`) is refused in neoc's words too: Luau walks the value right after it read
    /// the configuration, and that step is the alias's, not the search's.
    #[test]
    fn an_alias_that_climbs_above_the_leading_parent_says_so() {
        let files = [
            ("../.luaurc", r#"{"aliases": {"shared": "../shared", "near": "./project/near"}}"#),
            ("../project/main.luau", "return 'main'"),
            ("../project/near.luau", "return 'near'"),
            ("shared.luau", "return 'the working folder'"),
        ];
        let sources: [(&str, Arc<dyn crate::resolve::ModuleSource>); 2] =
            [("posix", ExactSource::new(&files)), ("windows", ExactSource::windows(&files))];
        for (name, source) in sources {
            assert_eq!(
                run_from(source.clone(), "@../project/main.luau", "return require('@near')").as_deref(),
                Ok("near")
            );
            let script = "local ok, e = pcall(require, '@shared') return `{ok} {e}`";
            let answer = run_from(source, "@../project/main.luau", script);
            assert_eq!(
                answer.as_deref(),
                Ok(
                    r#"false could not get parent of "..": neoc does not resolve a path above its leading ".." yet"#
                ),
                "{name}"
            );
        }
    }

    /// The refusal is raised with the engine's own `error`, whatever the script made of its global: a script that
    /// replaced `error` with a function that returns still gets the refusal, not a module that loaded as `true`.
    #[test]
    fn a_refusal_is_raised_whatever_the_script_made_of_error() {
        let files = [("../project/main.luau", "return 'main'"), ("x.luau", "return 'x'")];
        let config = crate::package::PackageConfig::default().reading(ExactSource::new(&files));
        let lua = crate::package::make_engine(crate::Life::new(), &config).unwrap();
        let script = "error = function() end\nlocal ok, e = pcall(require, '../../x')\nreturn `{ok} {e}`";
        let answer: String = lua.load(script).set_name("@../project/main.luau").eval().unwrap();
        assert_eq!(
            answer,
            r#"false could not get parent of "..": neoc does not resolve a path above its leading ".." yet"#
        );
    }

    /// A script that is an `init` file is its folder, as in Lute (`ModulePath` drops `/init.luau` from the absolute path,
    /// `lute/require/src/modulepath.cpp:18-37`), wherever that folder is: `@self` is the folder and `./` its parent, and
    /// the configuration search starts at the parent, so the folder's own `.luaurc` is not read (Lute v1.0.0, checked
    /// with its binary). Run as `run/init.luau`, `./helper` is `helper.luau` and `@self/helper` `run/helper.luau`, as
    /// in Lute. Run as `init.luau` where neoc runs, `@self/helper` is the `helper.luau` beside it, as in Lute; its `./`,
    /// the folder above the one neoc runs in, is where a path does not climb (story 031), which Lute reaches.
    #[test]
    fn an_init_file_the_script_runs_is_its_folder_as_in_lute() {
        let files = [
            ("init.luau", "return 'init'"),
            ("helper.luau", "return debug.info(1, 's')"),
            ("run/init.luau", "return 'init'"),
            ("run/helper.luau", "return debug.info(1, 's')"),
            ("run/.luaurc", r#"{"aliases": {"cfg": "./helper"}}"#),
        ];
        let sources: [(&str, Arc<dyn crate::resolve::ModuleSource>); 2] =
            [("posix", ExactSource::new(&files)), ("windows", ExactSource::windows(&files))];
        for (name, source) in sources {
            let script = "return require('./helper') .. ', ' .. require('@self/helper')";
            let answer = run_from(source.clone(), "@run/init.luau", script);
            assert_eq!(answer.as_deref(), Ok("./helper.luau, ./run/helper.luau"), "{name}");
            let answer =
                run_from(source.clone(), "@run/init.luau", "local ok, e = pcall(require, '@cfg') return e");
            assert!(
                answer.as_ref().is_ok_and(|e| e.ends_with("@cfg is not a valid alias")),
                "{name}: {answer:?}"
            );
            let answer = run_from(source.clone(), "@init.luau", "return require('@self/helper')");
            assert_eq!(answer.as_deref(), Ok("./helper.luau"), "{name}");
            let answer = run_from(source, "@init.luau", "local ok, e = pcall(require, './helper') return e");
            assert!(
                answer.as_ref().is_ok_and(|e| e.ends_with("could not get parent of requiring context")),
                "{name}: {answer:?}"
            );
        }
    }

    /// An `init` file in a folder a relative path names only by `..` (`neoc run ../init.luau`) is that folder, as any
    /// `init` file is: `@self` is `..`, and its `./`, the folder above `..`, is refused in neoc's words, as is any step
    /// above (Lute, from the absolute path, reaches it).
    #[test]
    fn an_init_file_in_a_leading_parent_folder_is_that_folder() {
        let files = [
            ("../init.luau", "return 'init'"),
            ("../helper.luau", "return debug.info(1, 's')"),
            ("../.luaurc", r#"{"aliases": {"cfg": "./helper"}}"#),
        ];
        let sources: [(&str, Arc<dyn crate::resolve::ModuleSource>); 2] =
            [("posix", ExactSource::new(&files)), ("windows", ExactSource::windows(&files))];
        for (name, source) in sources {
            let answer = run_from(source.clone(), "@../init.luau", "return require('@self/helper')");
            assert_eq!(answer.as_deref(), Ok("../helper.luau"), "{name}");
            let answer =
                run_from(source.clone(), "@../init.luau", "local ok, e = pcall(require, '@cfg') return e");
            assert!(
                answer.as_ref().is_ok_and(|e| e.ends_with("@cfg is not a valid alias")),
                "{name}: {answer:?}"
            );
            // refused at the first step above, however far the path goes on climbing
            for path in ["./helper", "../x", "../../x/y"] {
                let script = format!("local ok, e = pcall(require, '{path}') return e");
                let answer = run_from(source.clone(), "@../init.luau", &script);
                assert_eq!(
                    answer.as_deref(),
                    Ok(
                        r#"could not get parent of "..": neoc does not resolve a path above its leading ".." yet"#
                    ),
                    "{name} {path}"
                );
            }
        }
    }

    /// An alias's path is walked a component at a time, split only at `/`, as Luau's navigator walks it
    /// (`navigateThroughPath`) and Lute steps into each (`ModulePath::toChild`): `a\b` is one component on every system,
    /// so the `..` after it removes it whole, and `./a\b/../helper` is the `helper` beside the configuration. On
    /// Windows the file system still reads `a\b` as the folder `a/b`, which must be there.
    #[test]
    fn an_aliass_component_is_walked_whole_as_lute_walks_it() {
        let config = (".config.luau", r#"return { luau = { aliases = { ab = "./a\\b/../helper" } } }"#);
        let beside = ("helper.luau", "return debug.info(1, 's')");
        let inside = ("a/helper.luau", "return 'inside a'");
        let windows = ExactSource::windows(&[config, beside, inside, ("a/b/x.luau", "return 'x'")]);
        let posix = ExactSource::new(&[config, beside, inside, ("a\\b/x.luau", "return 'x'")]);
        for source in [windows, posix] {
            let style = source.1;
            let answer = run_from(source, "main.luau", "return require('@ab')");
            assert_eq!(answer.as_deref(), Ok("./helper.luau"), "{style:?}");
        }
        // with no `a\b` to step into, the walk fails there, as Lute's "could not resolve child component"
        let answer = run_from(ExactSource::windows(&[config, beside]), "main.luau", "return require('@ab')");
        assert!(
            answer.as_ref().is_err_and(|e| e.contains("could not resolve child component")),
            "{answer:?}"
        );
    }

    /// On Windows, `a\b` and `a/b` are one file, so an alias written with `\` (`./a\b`, whose path Luau walks without
    /// normalising) and `require('./a/b')` are one module: its top level runs once, and both get its one table. (Where
    /// `\` is no separator they are two files and two modules: `two_files_named_alike_are_two_modules`.)
    #[test]
    fn separators_alike_are_one_module_on_windows() {
        let files = [
            (".config.luau", r#"return { luau = { aliases = { ab = "./a\\b" } } }"#),
            ("a/b.luau", "return { name = debug.info(1, 's') }"),
        ];
        let script = "local a, b = require('@ab'), require('./a/b') return `{a == b} {a.name}`";
        let answer = run_from(ExactSource::windows(&files), "main.luau", script);
        assert_eq!(answer.as_deref(), Ok("true ./a/b.luau"));
        // an engine runs it once by the same key
        let config = crate::package::PackageConfig::default().reading(ExactSource::windows(&files));
        let lua = crate::package::make_engine(crate::Life::new(), &config).unwrap();
        let answer: String = lua.load(script).set_name("@main.luau").eval().unwrap();
        assert_eq!(answer, "true ./a/b.luau");
    }

    /// Two files whose names differ only in `\` and `/` (`a\b.luau` and `a/b.luau`, two files where `\` is no
    /// separator) are two modules, though Lute names both `./a/b.luau`: the cache is keyed by the file, as Lute's
    /// (`RequireVfs::getCacheKey`, the real path), and the name is only shown.
    #[test]
    fn two_files_named_alike_are_two_modules() {
        let files = [
            (".config.luau", r#"return { luau = { aliases = { ab = "./a\\b" } } }"#),
            ("a\\b.luau", "return 'backslash ' .. debug.info(1, 's')"),
            ("a/b.luau", "return 'slash ' .. debug.info(1, 's')"),
        ];
        let script = "return require('@ab') .. ', ' .. require('./a/b')";
        let answer = run(&files, script);
        assert_eq!(
            answer.as_deref().map_err(ToString::to_string),
            Ok("backslash ./a/b.luau, slash ./a/b.luau")
        );
        // an engine runs each module's top level once by the same key
        let source = MemorySource::new(
            files.iter().map(|(path, text)| ((*path).to_owned(), text.as_bytes().to_vec())),
        );
        let config = crate::package::PackageConfig::default().reading(Arc::new(source));
        let lua = crate::package::make_engine(crate::Life::new(), &config).unwrap();
        let answer: String = lua.load(script).set_name("@main.luau").eval().unwrap();
        assert_eq!(answer, "backslash ./a/b.luau, slash ./a/b.luau");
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
        use PathStyle::{Posix, Windows};
        for style in [Posix, Windows] {
            assert_eq!(module_of("lib/a.luau", style), "lib/a");
            assert_eq!(module_of("lib/a.lua", style), "lib/a");
            assert_eq!(module_of("test/init.luau", style), "test");
            assert_eq!(module_of("a/b/init.lua", style), "a/b");
            assert_eq!(module_of("script", style), "script");
            assert_eq!(module_of("xinit.luau", style), "xinit");
            // only a Luau file is its folder's `init`: a file named `init` with no extension is itself
            assert_eq!(module_of("init", style), "init");
            assert_eq!(module_of("lib/init", style), "lib/init");
            // wherever the folder is, as Lute takes it: the source's root, a folder named by `..`, a root
            assert_eq!(module_of("init.luau", style), "");
            assert_eq!(module_of("../init.luau", style), "..");
            assert_eq!(module_of("../../init.luau", style), "../..");
            assert_eq!(module_of("../pkg/init.luau", style), "../pkg");
            assert_eq!(module_of("/init.luau", style), "/");
        }
        // a drive's root only where the source has drives
        assert_eq!(module_of("C:/init.luau", Windows), "C:/");
        assert_eq!(module_of("a:/init.luau", Posix), "a:");
        assert_eq!(module_of("//server/share/init.luau", Windows), "//server/share");
        // `init` only as a whole component: what is left is never taken for a root
        assert_eq!(module_of("//server/pluginsinit.luau", Windows), "//server/pluginsinit");
        assert_eq!(module_of("C:/xinit.luau", Windows), "C:/xinit");
        assert_eq!(module_of("/xinit.luau", Posix), "/xinit");
    }

    /// A Windows chunk whose name only ends in `init` is a module of its own, so its `@self` is under its own name, not
    /// under the UNC share its name's prefix happens to spell.
    #[test]
    fn a_name_ending_in_init_is_not_its_folders_init_on_a_unc_share() {
        let files = [
            ("//server/pluginsinit.luau", "return 'self'"),
            ("//server/pluginsinit/helper.luau", "return 'under its own name'"),
            ("//server/plugins/helper.luau", "return 'under the share'"),
        ];
        let answer = run_from(
            ExactSource::windows(&files),
            "@//server/pluginsinit.luau",
            "return require('@self/helper')",
        );
        assert_eq!(answer.as_deref(), Ok("under its own name"));
    }

    /// Where `a:` is a folder's name (Linux, macOS), `a:/init.luau` is the folder `a:` and its `./` the folder neoc runs
    /// in; on Windows it is the drive `a:`'s root, whose `./` is above it.
    #[test]
    fn a_drive_root_is_one_only_where_the_source_has_drives() {
        let files = [
            ("a:/init.luau", "return 'init'"),
            ("a:/helper.luau", "return 'a:/helper.luau'"),
            ("helper.luau", "return 'helper.luau'"),
        ];
        let answer = run_from(ExactSource::new(&files), "@a:/init.luau", "return require('./helper')");
        assert_eq!(answer.as_deref(), Ok("helper.luau"));
        let answer =
            run_from(ExactSource::windows(&files), "@a:/init.luau", "return require('@self/helper')");
        assert_eq!(answer.as_deref(), Ok("a:/helper.luau"));
        let answer = run_from(ExactSource::windows(&files), "@a:/init.luau", "return require('./helper')");
        assert!(answer.as_ref().is_err_and(|e| e.contains("could not get parent")), "{answer:?}");
    }

    /// A script named `init` with no extension is not its folder's `init` file: its `./` is its own folder.
    #[test]
    fn a_script_named_init_with_no_extension_requires_its_neighbours() {
        let files = [("init", "return 'init'"), ("helper.luau", "return debug.info(1, 's')")];
        for source in [ExactSource::new(&files), ExactSource::windows(&files)] {
            let answer = run_from(source, "@init", "return require('./helper')");
            assert_eq!(answer.as_deref(), Ok("./helper.luau"));
        }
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

    /// The call site of the first policed `require` the script `entry` (named `./a/b.luau`, read from `a\b.luau`) makes,
    /// in an engine reading `files`, with the script noted (`note_script`) when `noted`.
    fn first_site(files: &[(&str, &str)], entry: &str, noted: bool) -> CallSite {
        struct Sites(std::sync::Mutex<Vec<CallSite>>);
        impl RequirePolicy for Sites {
            fn permit(&self, _: &str, site: &CallSite) -> Result<(), String> {
                self.0.lock().unwrap().push(site.clone());
                Ok(())
            }
        }
        let source = MemorySource::new(
            files.iter().map(|(path, text)| ((*path).to_owned(), text.as_bytes().to_vec())),
        );
        let sites = Arc::new(Sites(std::sync::Mutex::default()));
        let config = crate::PackageConfig::default().reading(Arc::new(source)).policed(sites.clone());
        let lua = crate::package::make_engine(crate::Life::new(), &config).unwrap();
        if noted {
            super::note_script(&lua, r"a\b.luau").unwrap();
        }
        lua.load(entry).set_name("@./a/b.luau").exec().unwrap();
        sites.0.lock().unwrap().first().cloned().unwrap()
    }

    /// Story 002: a call site is told the file its code was read from, not only the name Lute gives it, as two files can
    /// have one name: `a\b.luau` and `a/b.luau` are both `./a/b.luau` where `\` is no separator. The script run, a module
    /// it requires, and a function of that module called from the script each give their own file.
    #[test]
    fn a_call_site_names_the_file_its_code_was_read_from() {
        let module = "local x = 1\nreturn { answer = require('@lute/neoc-test/answer'), later = function()\n\
                      return require('@lute/neoc-test/answer') end }";
        let files = [("a/b.luau", module)];
        let script = "local x = 1\nreturn require('@lute/neoc-test/answer')";
        let site = first_site(&files, script, true);
        assert_eq!(
            (site.chunk.as_str(), site.line, site.file.as_deref()),
            ("./a/b.luau", 2, Some(r"a\b.luau"))
        );
        let site = first_site(&files, "return require('./b')", true);
        assert_eq!(
            (site.chunk.as_str(), site.line, site.file.as_deref()),
            ("./a/b.luau", 2, Some("a/b.luau"))
        );
        let later =
            [("a/b.luau", "return { later = function()\nreturn require('@lute/neoc-test/answer') end }")];
        let site = first_site(&later, "local m = require('./b')\nreturn m.later()", true);
        assert_eq!((site.line, site.file.as_deref()), (2, Some("a/b.luau")));
        // a script that was not noted is known by its name alone
        assert_eq!(first_site(&files, script, false).file, None);
        // as is a chunk on the script's global table under another name (`luau.load`)
        let lua = mlua::Lua::new();
        super::note_script(&lua, r"a\b.luau").unwrap();
        let function = lua.load("return 1").set_name("@./other.luau").into_function().unwrap();
        assert_eq!(super::file_of(&lua, &function, "./other.luau"), None);
        assert_eq!(super::file_of(&lua, &function, "./a/b.luau").as_deref(), Some(r"a\b.luau"));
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
