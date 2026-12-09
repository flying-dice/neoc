//! `neoc compile`: one executable of an app, made from pieces that are already built, with no compiler in it.
//!
//! It is a copy of this `neoc` with a payload appended (`@neoc/compile`'s, see `neoc-vm-lib-compile`): the app as a bundle
//! (the entry and every Luau file it requires, as `neoc bundle` writes them), the modules `neoc.json` allows, and the
//! native libraries among them. A library is found where the bundled scripts' literal `require` of a path or an alias
//! leads inside the app's folder (`require("@my_lib")` with `.luaurc` `{"aliases": {"my_lib": "./native/my_lib"}}`),
//! as the runtime's own resolver answers it, and is carried at that path with the configuration files that resolver
//! read on the way (no Luau file is run and no library opened to find out). There is no lookup by a bare name (decision
//! 033, NEOC-728): a grant that no literal `require` of a path or an alias reaches, built (one required by its bare
//! name, by a name built at run time, or not at all), is refused with the alias to add, and `LUA_CPATH` is never read.
//! What is carried is held to a package's limits (decision 014), and each library is checked from the bytes carried,
//! never opened here. When the executable starts it extracts the libraries to the cache (`native.rs`), reaches each at
//! its path in the app and loads it as any library, ABI check included. Nothing is built here: a library that is not
//! built yet is reached by nothing, and refused so.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use clap::Args;
use neoc_package::{MAX_ENTRIES, MAX_FILES, MAX_PATH, bundle, literal_requires};
use neoc_vm::PackageConfig;
use neoc_vm::luau_require::is_path;
use neoc_vm::mlua::{self, Function, Lua};
use neoc_vm::modules::lib::compile::{Allowed, Native, pack_carrying};
use neoc_vm::package::module_of_file;
use neoc_vm::resolve::{ModuleSource, NativeLoader, PathStyle, lute_path, normalize};

use crate::config::{Config, FILE_NAME};
use crate::errors::NeocError;
use crate::package::Project;

/// `neoc compile`.
#[derive(Debug, Args)]
pub struct Compile {
    /// The app's folder (where `neoc.json` is).
    #[arg(default_value = ".")]
    pub dir: PathBuf,
    /// The script the executable runs.
    #[arg(long, default_value = "main.luau")]
    pub entry: String,
    /// The executable to write. Default: the folder's name, in the folder.
    #[arg(short, long)]
    pub output: Option<PathBuf>,
}

/// What an executable carries besides its bundle, counted against decision 014's limits on a package (entries, bytes,
/// path length) before any of it is read: the bundle, then each library and `.luaurc` found.
#[derive(Debug, Default)]
struct Budget {
    entries: usize,
    total: usize,
}

impl Budget {
    /// Counts `bytes` of the bundle itself.
    fn bundle(&mut self, bytes: usize) -> Result<(), String> {
        self.count("the bundle", bytes)
    }

    fn count(&mut self, shown: &str, size: usize) -> Result<(), String> {
        self.entries += 1;
        if self.entries > MAX_ENTRIES {
            return Err(format!(
                "the executable would carry more than {MAX_ENTRIES} files"
            ));
        }
        if shown.len() > MAX_PATH {
            return Err(format!(
                "{shown}: a path over {MAX_PATH} characters cannot be carried"
            ));
        }
        self.total = self.total.saturating_add(size).saturating_add(shown.len());
        if self.total > MAX_FILES {
            return Err(format!(
                "{shown}: the executable's files would be over {} MiB",
                MAX_FILES / 1024 / 1024
            ));
        }
        Ok(())
    }

    /// The bytes of `file` (named `shown`), counted first by the size the file system gives and read no further than
    /// that: what is checked is then exactly what is carried.
    fn read(&mut self, file: &Path, shown: &str) -> Result<Vec<u8>, String> {
        let unreadable = |e: std::io::Error| format!("{shown}: {e}");
        let opened = std::fs::File::open(file).map_err(unreadable)?;
        let size = opened.metadata().map_err(unreadable)?.len();
        let size = usize::try_from(size).unwrap_or(usize::MAX);
        self.count(shown, size)?;
        let mut bytes = Vec::with_capacity(size);
        opened
            .take(u64::try_from(size).unwrap_or(u64::MAX))
            .read_to_end(&mut bytes)
            .map_err(unreadable)?;
        Ok(bytes)
    }
}

/// The most `require`s compile asks the resolver to find the app's libraries: each literal `require` of a path or an
/// alias in a file it reads, and the one alias it asks from each file ([`NO_ALIAS`]).
const MAX_REQUIRES: usize = bundle::MAX_REQUIRES;

/// What compile reads to find the app's libraries, besides what it carries: the Luau files the resolver reaches,
/// followed to find their own `require`s (never run, never carried). Bounded on its own, so an app cannot make compile
/// read or resolve without end: at most [`MAX_ENTRIES`] files followed, [`MAX_FILES`] bytes of their source in all
/// (each counted by the size the file system gives before it is read, and read no further), and [`MAX_REQUIRES`]
/// `require`s asked.
#[derive(Debug, Default)]
struct Discovery {
    followed: usize,
    read: usize,
    asked: usize,
}

impl Discovery {
    /// Counts `count` more `require`s to ask, from `file`.
    fn ask(&mut self, file: &str, count: usize) -> Result<(), String> {
        self.asked = self.asked.saturating_add(count);
        if self.asked > MAX_REQUIRES {
            return Err(format!(
                "{file}: neoc compile would resolve more than {MAX_REQUIRES} requires to find the app's libraries"
            ));
        }
        Ok(())
    }

    /// Counts one more Luau file followed, `shown`.
    fn follow(&mut self, shown: &str) -> Result<(), String> {
        self.followed += 1;
        if self.followed > MAX_ENTRIES {
            return Err(format!(
                "{shown}: neoc compile would follow more than {MAX_ENTRIES} Luau files to find the app's libraries"
            ));
        }
        Ok(())
    }

    /// Counts `size` bytes of the source of the Luau file `shown`.
    fn size(&mut self, shown: &str, size: usize) -> Result<(), String> {
        self.read = self.read.saturating_add(size);
        if self.read > MAX_FILES {
            return Err(format!(
                "{shown}: the Luau files neoc compile reads to find the app's libraries would be over {} MiB",
                MAX_FILES / 1024 / 1024
            ));
        }
        Ok(())
    }

    /// The source of the Luau file `file` (named `shown`), counted first, by the size the file system gives, and read
    /// no further than that; `None` when it cannot be opened (the executable cannot read it either).
    fn read(&mut self, file: &Path, shown: &str) -> Result<Option<Vec<u8>>, String> {
        self.follow(shown)?;
        let Ok(opened) = std::fs::File::open(file) else {
            return Ok(None);
        };
        let Ok(size) = opened.metadata().map(|metadata| metadata.len()) else {
            return Ok(None);
        };
        let size = usize::try_from(size).unwrap_or(usize::MAX);
        self.size(shown, size)?;
        let mut bytes = Vec::with_capacity(size);
        let limit = u64::try_from(size).unwrap_or(u64::MAX);
        Ok(opened
            .take(limit)
            .read_to_end(&mut bytes)
            .ok()
            .map(|_| bytes))
    }
}

/// Why the granted native module `name`, which a literal `require` of a path or an alias in the app leads to, is carried
/// by nothing: no library is at any of the files the resolver looked for (`looked`).
fn not_built(name: &str, looked: &[&str]) -> String {
    format!(
        "native module `{name}` is allowed in {FILE_NAME} but is not built: looked for {}. Build it first, with \
         `cargo build --release` in its crate, or take it out of \"allow\"",
        looked.join(", ")
    )
}

/// Why the granted native module `name` is carried by nothing: no literal `require` of a path or an alias in the app
/// leads to a library of it, and a bare name no longer finds one (decision 033, NEOC-728).
fn unreached(name: &str) -> String {
    format!(
        "native module `{name}` is allowed in {FILE_NAME}, but no `require` of a path or an alias in the app reaches \
         its library, and a bare `require(\"{name}\")` no longer finds a native library: build it (`cargo build \
         --release` in its crate, inside the app's folder), add {{ \"aliases\": {{ \"{name}\": \"./path/to/lib{name}\" \
         }} }} to the app's .luaurc and `require(\"@{name}\")`, or require it by its relative path \
         (`require(\"./path/to/lib{name}\")`), or take it out of \"allow\""
    )
}

/// The library at `path` as the native module `name`: its bytes, read once under the limits ([`Budget`]) and checked
/// to be a library this neoc can load from those bytes alone, without opening it ([`neoc_native::inspect_bytes`]).
/// Carried as `file`.
fn carry(
    budget: &mut Budget,
    path: &Path,
    shown: &str,
    file: String,
    name: &str,
) -> Result<Native, String> {
    let bytes = budget.read(path, shown)?;
    neoc_native::inspect_bytes(&bytes, name, shown)?;
    Ok(Native { file, bytes })
}

/// What the bundled scripts reach by a literal `require` of a path or an alias, as the executable will resolve it
/// where it runs: the native libraries (their paths, relative to the app's folder, as the resolver names them, and the
/// file each is), and the configuration files (`.luaurc`, `.config.luau`) the resolver read on the way, with the bytes
/// read. Only what is inside the app's folder is reached ([`inside`]), and each configuration file is read once, under
/// the limits.
#[derive(Debug, Default, PartialEq, Eq)]
struct Reached {
    libraries: BTreeMap<String, PathBuf>,
    /// The library files a `require` led the resolver to look for where none is (not built yet), normalised.
    missing: BTreeSet<String>,
    configs: BTreeMap<String, Vec<u8>>,
}

/// The file at `path` (normalised, relative to the app's folder `root`, which is canonical), when it is a file inside
/// that folder: neither absolute nor climbing out, and not a link out of it either (it is resolved, then contained).
fn inside(root: &Path, path: &str) -> Option<PathBuf> {
    if path.is_empty() || path.starts_with('/') || path.split('/').any(|part| part == "..") {
        return None;
    }
    std::fs::canonicalize(root.join(path))
        .ok()
        .filter(|file| file.starts_with(root) && file.is_file())
}

/// What the runtime's own resolver touched while it resolved the `require`s it was asked for: the libraries it would
/// open, the configuration files it read (with the bytes it was given, which are the bytes carried), and the Luau files
/// it would run. Paths are normalised.
#[derive(Debug, Default)]
struct Touched {
    libraries: BTreeSet<String>,
    /// The library files the resolver looked for and did not find.
    missing: BTreeSet<String>,
    configs: BTreeMap<String, Vec<u8>>,
    /// What the configuration files are counted against, before each is read ([`Budget::read`]).
    budget: Budget,
    /// Why a configuration file could not be read under [`Budget`]: compile stops with it.
    refused: Option<String>,
    /// The configuration file read last: the one a `require` that fails reading configuration could not read.
    last_config: Option<String>,
    modules: BTreeSet<String>,
}

type Record = Arc<Mutex<Touched>>;

/// Notes into `record` what `note` adds.
fn note(record: &Record, note: impl FnOnce(&mut Touched)) {
    note(&mut record.lock().unwrap_or_else(PoisonError::into_inner));
}

/// The app's files as the runtime's resolver reads them where `neoc run` runs (the file system, the app's folder
/// `root` being the working directory), with these differences: a Luau file it would run is not read (it is noted, and
/// its `require` fails), so no app code runs at compile time; and a configuration file is there only inside the app's
/// folder ([`inside`]), as in the executable, which carries no other. One inside is counted against the [`Budget`]
/// before it is read, read once, and the bytes the resolver is given are the ones carried: one over the limits is
/// refused (noted, and compile stops with why).
struct Probe {
    root: PathBuf,
    record: Record,
}

impl Probe {
    /// Where the file system has `path` of the source (relative to `root`; `""` is `root`).
    fn at(&self, path: &str) -> PathBuf {
        self.root.join(path)
    }

    /// The bytes of the configuration file at `path` (normalised): the ones read before, or read now under the
    /// [`Budget`]; `None` outside the app's folder, or once a configuration file has been refused.
    fn config(&self, path: String) -> Option<Vec<u8>> {
        let mut touched = self.record.lock().unwrap_or_else(PoisonError::into_inner);
        let bytes = match touched.configs.get(&path) {
            Some(bytes) => bytes.clone(),
            None if touched.refused.is_some() => return None,
            None => {
                let file = inside(&self.root, &path)?;
                match touched.budget.read(&file, &path) {
                    Ok(bytes) => {
                        touched.configs.insert(path.clone(), bytes.clone());
                        bytes
                    }
                    Err(why) => {
                        touched.refused = Some(why);
                        return None;
                    }
                }
            }
        };
        touched.last_config = Some(path);
        Some(bytes)
    }
}

impl ModuleSource for Probe {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        let path = normalize(path);
        crate::native::is_luau_config(&path)
            .then(|| self.config(path))
            .flatten()
    }

    fn exists(&self, path: &str) -> bool {
        let normalized = normalize(path);
        if crate::native::is_luau_config(&normalized) {
            return inside(&self.root, &normalized).is_some();
        }
        self.at(path).is_file()
    }

    fn read_or_why(&self, path: &str) -> Result<Vec<u8>, String> {
        note(&self.record, |touched| {
            touched.modules.insert(normalize(path));
        });
        Err(UNREAD.to_owned())
    }

    fn is_dir(&self, path: &str) -> bool {
        self.at(path).is_dir()
    }

    fn library_file(&self, path: &str) -> Option<String> {
        Some(path.to_owned())
    }

    fn path_style(&self) -> PathStyle {
        PathStyle::NATIVE
    }
}

/// Why a Luau file the resolver reached is not run at compile time.
const UNREAD: &str = "not run by neoc compile";

/// Native libraries as the runtime finds them (a file there is a library), never opened: the one the resolver would
/// open is noted, and its `require` fails.
struct Unopened {
    root: PathBuf,
    record: Record,
}

impl NativeLoader for Unopened {
    fn exists(&self, path: &str) -> bool {
        let found = self.root.join(path).is_file();
        if !found {
            note(&self.record, |touched| {
                touched.missing.insert(normalize(path));
            });
        }
        found
    }

    fn open(&self, _: &Lua, path: &str, _: &str) -> mlua::Result<Option<Function>> {
        note(&self.record, |touched| {
            touched.libraries.insert(normalize(path));
        });
        Err(mlua::Error::runtime("not opened by neoc compile"))
    }

    fn link(&self, _: &str) -> mlua::Result<()> {
        Err(mlua::Error::runtime("not opened by neoc compile"))
    }
}

/// An alias no configuration defines: requiring it walks every configuration file from the requiring file's folder up,
/// as an alias the file computes where it runs would, and fails saying it is no alias once they are all read.
const NO_ALIAS: &str = "@neoc-compile-no-such-alias";

/// Requires each name given, under `pcall`, from the chunk this is loaded as: what each that fails says, by name.
const ASK: &str = "local failed = {} for _, spec in ipairs((...)) do local ok, why = pcall(require, spec) \
                   if not ok then failed[spec] = tostring(why) end end return failed";

/// What `require` of each of `specs` fails with in `lua`, from a chunk named `chunk`, by the name required.
fn ask(lua: &Lua, chunk: &str, specs: Vec<String>) -> Result<BTreeMap<String, String>, String> {
    lua.load(ASK)
        .set_name(chunk)
        .call(specs)
        .map_err(|e| format!("{chunk}: {e}"))
}

/// What the runtime's own resolver says of a configuration file it cannot read, from the error of the `require` that
/// read it: the words after `error requiring module "<spec>": `.
fn why_unreadable<'a>(spec: &str, error: &'a str) -> Option<&'a str> {
    let why = error
        .strip_prefix(&format!("error requiring module \"{spec}\": "))
        .unwrap_or(error);
    (why != format!("{spec} is not a valid alias")).then_some(why)
}

/// What the bundle `source`'s files reach (see [`Reached`]), read from the app's folder `root` (canonical), and a
/// warning for each configuration file there the runtime cannot read. The runtime's own resolver answers (`require` in
/// an engine made as `neoc run` makes it, over [`Probe`] and [`Unopened`]), so compile reads each `.luaurc` exactly as
/// the executable will, and never with a grammar of its own. Each literal `require` of a path or an alias in a bundled
/// file is asked from a chunk named as the executable names that file, and so is an alias no file defines ([`NO_ALIAS`]),
/// so the configuration on each file's way is carried for an alias it computes where it runs too. A Luau file inside
/// the app the resolver reaches is followed the same way, since the executable reads it from disk, within the bounds of
/// [`Discovery`]. A configuration file is read once, inside the app's folder and under `budget`, before the resolver
/// is given it, and those bytes are what is carried ([`Probe`]); one over the limits stops compile. A configuration
/// file the runtime cannot read is carried as it is, so the executable's `require` that reads it fails as `neoc run`'s
/// does, and nothing is reached through it.
fn reached(
    root: &Path,
    source: &str,
    budget: &mut Budget,
) -> Result<(Reached, Vec<String>), String> {
    let record = Record::default();
    let config = PackageConfig {
        allowed: Some(Vec::new()),
        ..PackageConfig::default()
            .reading(Arc::new(Probe {
                root: root.to_owned(),
                record: record.clone(),
            }))
            .loading_native(Arc::new(Unopened {
                root: root.to_owned(),
                record: record.clone(),
            }))
    };
    let lua =
        neoc_vm::package::make_engine(neoc_vm::Life::new(), &config).map_err(|e| e.to_string())?;
    // the configuration files are counted as the resolver reads them, against what the bundle left
    note(&record, |touched| touched.budget = std::mem::take(budget));
    let mut discovery = Discovery::default();
    let mut reached = Reached::default();
    let mut unreadable = BTreeMap::new();
    let mut files: Vec<(String, String, String)> = bundle::chunks(source)
        .iter()
        .map(|chunk| {
            (
                format!("@{}", chunk.file),
                normalize(chunk.file),
                chunk.text.to_owned(),
            )
        })
        .collect();
    let mut seen: BTreeSet<String> = files.iter().map(|(_, file, _)| file.clone()).collect();
    while let Some((chunk, file, text)) = files.pop() {
        note(&record, |touched| touched.last_config = None);
        discovery.ask(&file, 1)?;
        let failed = ask(&lua, &chunk, vec![NO_ALIAS.to_owned()])?;
        let last = {
            let mut touched = record.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(why) = touched.refused.take() {
                return Err(why);
            }
            touched.last_config.take()
        };
        if let (Some(error), Some(config)) = (failed.get(NO_ALIAS), last)
            && let Some(why) = why_unreadable(NO_ALIAS, error)
        {
            unreadable.entry(config.clone()).or_insert_with(|| {
                format!(
                    "{config}: the runtime cannot read this configuration ({why}): a require of an alias from {file} \
                     that reaches it fails where the executable runs, as it does under neoc run"
                )
            });
        }
        let specs: Vec<String> = literal_requires(&text)
            .into_iter()
            .filter(|spec| is_path(spec))
            .collect();
        discovery.ask(&file, specs.len())?;
        // each fails here (a Luau file is not run, a library not opened, or it is not there): what it touched is noted
        ask(&lua, &chunk, specs)?;
        let modules = {
            let mut touched = record.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(why) = touched.refused.take() {
                return Err(why);
            }
            std::mem::take(&mut touched.modules)
        };
        for module in modules {
            if let Some(path) = inside(root, &module)
                && seen.insert(module.clone())
                && let Some(bytes) = discovery.read(&path, &module)?
            {
                let text = String::from_utf8_lossy(&bytes).into_owned();
                files.push((format!("@{}", lute_path(&module)), module, text));
            }
        }
    }
    let touched = std::mem::take(&mut *record.lock().unwrap_or_else(PoisonError::into_inner));
    *budget = touched.budget;
    reached.missing = touched.missing;
    for library in touched.libraries {
        if let Some(file) = inside(root, &library) {
            reached.libraries.insert(library, file);
        }
    }
    // the bytes the resolver was given, read once under the limits, inside the app's folder ([`Probe::config`])
    reached.configs = touched.configs;
    Ok((reached, unreadable.into_values().collect()))
}

/// The configuration files `reached` holds, carried at their paths, as read, so the executable's aliases lead where
/// they did here.
fn configs(reached: &Reached) -> Vec<Native> {
    reached
        .configs
        .iter()
        .map(|(path, bytes)| Native {
            file: path.clone(),
            bytes: bytes.clone(),
        })
        .collect()
}

/// Why `neoc compile` wrote no executable.
#[derive(Debug)]
pub enum Failure {
    /// `neoc.json` grants a module neoc has no such name for (`lib:json`, `@neoc/jsn`): refused as `neoc run` refuses
    /// it (`neoc::E0005`).
    Refused(Box<NeocError>),
    /// Anything else, in a line.
    Error(String),
}

impl From<String> for Failure {
    fn from(message: String) -> Self {
        Self::Error(message)
    }
}

impl Failure {
    /// What stderr gets: the refusal as its diagnostic, anything else as `error: <what>`.
    pub fn report(self) -> String {
        match self {
            Self::Refused(refusal) => format!("{:?}", miette::Report::new(*refusal)),
            Self::Error(message) => format!("error: {message}"),
        }
    }
}

/// The grants of `allow` that are native libraries to find and bundle: the bare names. A built-in grant carries its
/// scope (`@neoc/time`, `@lute/system`) and is in neoc already. A scoped or namespaced name that is no module of neoc's,
/// a former built-in name (`lib:json`) included, is refused first, as `neoc run` refuses it, so it is never looked for
/// as a library that is "not built".
fn native_grants<'a>(allow: &'a [String], origin: &str) -> Result<Vec<&'a str>, Box<NeocError>> {
    crate::check_known(allow, origin)?;
    Ok(allow
        .iter()
        .map(String::as_str)
        .filter(|name| !neoc_vm::modules::is_scoped(name))
        .collect())
}

/// What `neoc.json` grants, and where that was written, as a refusal names it: nothing, from `neoc.json`, when the app
/// has none.
fn granted_in(config: Option<&Config>) -> (Vec<String>, String) {
    config.map_or_else(
        || (Vec::new(), FILE_NAME.to_owned()),
        |config| (config.allow.clone(), config.path.display().to_string()),
    )
}

/// The native libraries to bundle for the grants `allow` (written in `origin`): each that the app's `require` of a
/// path or an alias reaches ([`reached`]), at its path in the app. A grant nothing reaches is refused ([`unreached`]):
/// there is no bare-name lookup to fall back on. A grant neoc has no such name for is refused before any is looked
/// for.
fn natives(
    reached: &Reached,
    allow: &[String],
    origin: &str,
    budget: &mut Budget,
) -> Result<Vec<Native>, Failure> {
    let mut natives = Vec::new();
    for name in native_grants(allow, origin).map_err(Failure::Refused)? {
        let planned = plan(reached, name);
        if planned.is_empty() {
            let looked: Vec<&str> = reached
                .missing
                .iter()
                .filter(|path| module_of_file(path) == name)
                .map(String::as_str)
                .collect();
            return Err(Failure::Error(if looked.is_empty() {
                unreached(name)
            } else {
                not_built(name, &looked)
            }));
        }
        for planned in planned {
            natives.push(carry(
                budget,
                &planned.file,
                &planned.shown,
                planned.carried,
                name,
            )?);
        }
    }
    Ok(natives)
}

/// A library to carry: the file to read, the path a refusal names, and the path it is carried at.
#[derive(Debug, PartialEq, Eq)]
struct Planned {
    file: PathBuf,
    shown: String,
    carried: String,
}

/// The libraries of the grant `name` that a path or an alias reaches, in path order, each carried at its path in the
/// app.
fn plan(reached: &Reached, name: &str) -> Vec<Planned> {
    reached
        .libraries
        .iter()
        .filter(|(path, _)| module_of_file(path) == name)
        .map(|(path, file)| Planned {
            file: file.clone(),
            shown: path.clone(),
            carried: path.clone(),
        })
        .collect()
}

/// A bundle that would hold too many bytes through a file a path reached is told as the bound on the Luau files compile
/// reads to find libraries, naming the file; any other failure of the bundle is its own.
fn bundle_failure(error: String) -> String {
    let told = |suffix: &str| {
        error
            .strip_suffix(&format!(": {suffix}"))
            .map(str::to_owned)
    };
    if let Some(file) = told(bundle::OVER_BY_PATH) {
        return format!(
            "{file}: the Luau files neoc compile reads to find the app's libraries would be over {} MiB",
            MAX_FILES / 1024 / 1024
        );
    }
    if let Some(file) = told(bundle::OVER_FILES_FOLLOWED) {
        return format!(
            "{file}: neoc compile would follow more than {MAX_ENTRIES} Luau files to find the app's libraries"
        );
    }
    if let Some(file) = told(bundle::OVER_REQUIRES) {
        return format!(
            "{file}: neoc compile would resolve more than {MAX_REQUIRES} requires to find the app's libraries"
        );
    }
    error
}

/// Writes the executable and returns where.
///
/// coverage: it changes the process's working directory and copies the running executable, so the integration tests
/// (`tests/package.rs`) drive it; what it decides is unit-tested ([`granted_in`], [`natives`], [`Failure::report`]).
///
/// # Errors
/// `neoc.json` or the entry cannot be read, `neoc.json` grants a module neoc has no such name for, a native module it
/// allows is not built (or was built for another neoc), or the executable cannot be written.
pub fn run(args: &Compile) -> Result<PathBuf, Failure> {
    // an output given relative is relative to where the person is, not to the app
    let output = match &args.output {
        Some(output) => output.clone(),
        None => args.dir.join(crate::init::folder_name(&args.dir)?),
    };
    let output = std::path::absolute(output).map_err(|e| e.to_string())?;
    // paths in the project are in the working directory's namespace
    std::env::set_current_dir(&args.dir).map_err(|e| format!("{}: {e}", args.dir.display()))?;
    let project = Project::open()?;
    let entry = Path::new(&args.entry);
    if !entry.is_file() {
        return Err(Failure::Error(format!(
            "{}: there is no script to run (--entry)",
            entry.display()
        )));
    }
    let source = project.bundle(entry).map_err(bundle_failure)?;
    // a Luau file the app reaches by a path or an alias is one compile reads to find libraries, so the bound on those
    // is told first, naming the file, as it was when only the resolver read them; the bundle's own size comes after
    let mut discovery = Discovery::default();
    for chunk in bundle::chunks(&source)
        .iter()
        .filter(|chunk| chunk.reached_by_path())
    {
        discovery.follow(chunk.file)?;
        discovery.size(chunk.file, chunk.text.len())?;
    }
    let (allow, origin) = granted_in(project.config.as_ref());
    let root = std::fs::canonicalize(".").map_err(|e| format!("{}: {e}", args.dir.display()))?;
    let mut budget = Budget::default();
    budget.bundle(source.len())?;
    let (reached, failures) = reached(&root, &source, &mut budget)?;
    for failure in &failures {
        eprintln!("warning: {failure}");
    }
    let natives = natives(&reached, &allow, &origin, &mut budget)?;
    let files = configs(&reached);
    let stub = std::env::current_exe().map_err(|e| format!("cannot find neoc itself: {e}"))?;
    let allowed = Allowed {
        allow: &allow,
        natives: &natives,
    };
    pack_carrying(&stub, source.as_bytes(), allowed, &files, &output).map_err(|e| e.to_string())?;
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use neoc_vm::resolve::NATIVE_EXTENSION;

    fn grants(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    /// The bundle's bounds are told in compile's words, naming the file; any other failure is its own.
    #[test]
    fn a_bundles_bounds_are_told_as_compiles_own() {
        for (error, told) in [
            (
                format!("lib/big.luau: {}", bundle::OVER_BY_PATH),
                "lib/big.luau: the Luau files neoc compile reads to find the app's libraries would be over 32 MiB",
            ),
            (
                format!("f1.luau: {}", bundle::OVER_FILES_FOLLOWED),
                "f1.luau: neoc compile would follow more than 2000 Luau files to find the app's libraries",
            ),
            (
                format!("main.luau: {}", bundle::OVER_REQUIRES),
                "main.luau: neoc compile would resolve more than 20000 requires to find the app's libraries",
            ),
            ("there is no main.luau".to_owned(), "there is no main.luau"),
        ] {
            assert_eq!(bundle_failure(error), told);
        }
    }

    #[test]
    fn only_a_bare_grant_is_a_native_library_to_bundle() {
        let allow = grants(&["@neoc/time", "@lute/system", "my_lib"]);
        assert_eq!(
            native_grants(&allow, "neoc.json").map_err(|e| e.to_string()),
            Ok(vec!["my_lib"])
        );
        assert_eq!(
            native_grants(&[], "neoc.json").map_err(|e| e.to_string()),
            Ok(Vec::new())
        );
    }

    #[test]
    fn a_former_built_in_name_is_refused_with_its_new_name_not_looked_for_as_a_library() {
        let Err(refused) = native_grants(&grants(&["my_lib", "lib:json"]), "neoc.json") else {
            panic!("lib:json was taken for a library");
        };
        let report = Failure::Refused(refused).report();
        assert!(report.contains("neoc::E0005"), "{report}");
        assert!(
            report.contains(r#"unknown module "lib:json" in neoc.json"#),
            "{report}"
        );
        assert!(report.contains("lib:json is now @neoc/json"), "{report}");
        assert!(!report.contains("not built"), "{report}");
    }

    #[test]
    fn an_unknown_scoped_or_namespaced_grant_is_refused() {
        for name in ["@neoc/jsn", "@acme/x", "neocloud:kv"] {
            let allow = grants(&[name]);
            let refused = native_grants(&allow, "neoc.json").map_err(|e| *e);
            assert!(
                matches!(&refused, Err(NeocError::UnknownAllowed { message, .. })
                    if message == &format!("unknown module {name:?} in neoc.json")),
                "{name}: {refused:?}"
            );
        }
    }

    #[test]
    fn the_grants_are_neoc_jsons_and_named_by_its_path() {
        assert_eq!(granted_in(None), (Vec::new(), "neoc.json".to_owned()));
        let config = Config::parse(
            Path::new("app/neoc.json"),
            r#"{ "allow": ["@neoc/fs", "my_lib"] }"#,
        )
        .unwrap();
        assert_eq!(
            granted_in(Some(&config)),
            (grants(&["@neoc/fs", "my_lib"]), "app/neoc.json".to_owned())
        );
    }

    #[test]
    fn a_native_library_is_looked_for_only_after_every_grant_is_known() {
        let budget = &mut Budget::default();
        let Ok(none) = natives(
            &Reached::default(),
            &grants(&["@neoc/time", "@lute/system"]),
            "neoc.json",
            budget,
        ) else {
            panic!("a built-in grant was looked for as a library");
        };
        assert!(none.is_empty());
        let Err(Failure::Refused(_)) = natives(
            &Reached::default(),
            &grants(&["lib:json"]),
            "neoc.json",
            budget,
        ) else {
            panic!("lib:json was not refused");
        };
    }

    /// A granted library that no literal `require` of a path or an alias reaches (required by its bare name, by a name
    /// built at run time, not built, or not at all) is refused, saying how to add the alias: nothing looks for it by its
    /// bare name, `LUA_CPATH` included.
    #[test]
    fn a_grant_nothing_reaches_is_refused_with_the_alias_to_add() {
        let (_dir, root) = app(&[(&format!("libmy_lib.{NATIVE_EXTENSION}"), "x")]);
        let source = "--[[neoc-chunk main.luau]]\nlocal m = require(\"my_lib\")\n";
        let budget = &mut Budget::default();
        let (reached, _) = reached(&root, source, budget).unwrap();
        assert!(reached.libraries.is_empty());
        let Err(Failure::Error(unreached)) =
            natives(&reached, &grants(&["my_lib"]), "neoc.json", budget)
        else {
            panic!("a grant nothing reaches was not refused");
        };
        assert!(
            unreached.contains(
                "native module `my_lib` is allowed in neoc.json, but no `require` of a path or an alias in the app \
                 reaches its library, and a bare `require(\"my_lib\")` no longer finds a native library"
            ) && unreached.contains(
                "add { \"aliases\": { \"my_lib\": \"./path/to/libmy_lib\" } } to the app's .luaurc and \
                 `require(\"@my_lib\")`"
            ),
            "{unreached}"
        );
    }

    /// A granted library that a `require` of a path or an alias leads to but that is not there yet is refused as not
    /// built, naming the file looked for and the build to run.
    #[test]
    fn a_grant_a_require_leads_to_but_not_built_names_the_file_to_build() {
        let (_dir, root) = app(&[("main.luau", "")]);
        let source = "--[[neoc-chunk main.luau]]\nlocal m = require(\"./libmy_lib\")\n";
        let budget = &mut Budget::default();
        let (reached, _) = reached(&root, source, budget).unwrap();
        let Err(Failure::Error(missing)) =
            natives(&reached, &grants(&["my_lib"]), "neoc.json", budget)
        else {
            panic!("a library not built was not refused");
        };
        assert!(
            missing.contains(&format!(
                "native module `my_lib` is allowed in neoc.json but is not built: looked for libmy_lib.{NATIVE_EXTENSION}"
            )) && missing.contains("cargo build --release"),
            "{missing}"
        );
    }

    /// The files of a scratch app folder, and the folder, canonical as `run` has it.
    fn app(files: &[(&str, &str)]) -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        for (path, text) in files {
            let file = dir.path().join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        }
        let root = std::fs::canonicalize(dir.path()).unwrap();
        (dir, root)
    }

    /// The libraries a bundle with `main.luau` requiring `specs` reaches in an app of `files`, by path, and the
    /// warnings.
    fn reach(files: &[(&str, &str)], main: &str) -> (Vec<String>, Vec<String>, Vec<String>) {
        let (_dir, root) = app(files);
        let source = format!("--[[neoc-chunk main.luau]]\n{main}\n");
        let (reached, warnings) = reached(&root, &source, &mut Budget::default()).unwrap();
        (
            reached.libraries.into_keys().collect(),
            reached.configs.into_keys().collect(),
            warnings,
        )
    }

    /// Compile reads a `.luaurc` with the runtime's own resolver, so it takes what Luau takes (a `//` comment after
    /// the first key, trailing commas, single quotes) and refuses what Luau refuses (an unquoted key, an unknown key), carrying the file either
    /// way: a library is reached only through one the runtime reads, and one it cannot read is named in a warning.
    #[test]
    fn a_luaurc_is_read_by_the_runtimes_own_resolver() {
        let library = format!("native/my_lib.{NATIVE_EXTENSION}");
        let main = "require(\"@libs/my_lib\")";
        for (luaurc, reached) in [
            (
                "{\"aliases\": { // libraries\n \"libs\": \"./native\",},}",
                true,
            ),
            ("{ \"aliases\": { 'libs': './native' } }", true),
            ("{ \"aliases\": { libs: \"./native\" } }", false),
            ("{ aliases: { \"libs\": \"./native\" } }", false),
            (
                "{ \"aliases\": { \"libs\": \"./native\" }, \"bogus\": 1 }",
                false,
            ),
            ("{ \"aliases\": ", false),
            // Luau's lexer keeps a `--` comment as a token, which its JSON reader refuses
            (
                "{ \"aliases\": { -- libraries\n \"libs\": \"./native\" } }",
                false,
            ),
            // not JSON to mlua, which runs it as Luau configuration: a syntax error there
            (
                "{ // libraries\n \"aliases\": {\"libs\": \"./native\"}}",
                false,
            ),
        ] {
            let (libraries, configs, warnings) =
                reach(&[(".luaurc", luaurc), (library.as_str(), "x")], main);
            assert_eq!(libraries.is_empty(), !reached, "{luaurc}: {libraries:?}");
            assert_eq!(configs, [".luaurc"], "{luaurc}");
            assert_eq!(
                warnings.len(),
                usize::from(!reached),
                "{luaurc}: {warnings:?}"
            );
            if let Some(warning) = warnings.first() {
                assert!(
                    warning.starts_with(".luaurc: the runtime cannot read this configuration (")
                        && warning.contains("from main.luau"),
                    "{warning}"
                );
            }
        }
    }

    /// The nearest configuration that defines an alias wins, relative to its folder, whatever the alias's case; a path
    /// is relative to the requiring file's folder; and a Luau file the resolver reaches is followed, never run.
    #[test]
    fn a_require_reaches_what_the_runtime_resolves() {
        let library = |path: &str| format!("{path}.{NATIVE_EXTENSION}");
        let (libraries, configs, warnings) = reach(
            &[
                (".luaurc", r#"{"aliases": {"Libs": "./native"}}"#),
                ("src/deep/.luaurc", r#"{"aliases": {"libs": "../vendor"}}"#),
                (
                    "src/deep/a.luau",
                    "error('ran') require(\"@LIBS/my_lib\") require(\"../../near/x\")",
                ),
                (library("native/my_lib").as_str(), "x"),
                (library("src/vendor/my_lib").as_str(), "x"),
                (library("near/x").as_str(), "x"),
            ],
            "require(\"@libs/my_lib\") require(\"./src/deep/a\")",
        );
        assert_eq!(
            libraries,
            [
                library("native/my_lib"),
                library("near/x"),
                library("src/vendor/my_lib")
            ]
        );
        assert_eq!(configs, [".luaurc", "src/deep/.luaurc"]);
        assert!(warnings.is_empty(), "{warnings:?}");
    }

    /// What the runtime resolves, compile reaches: an alias of `.config.luau`, and `@self`.
    #[test]
    fn an_alias_of_config_luau_and_self_reach_a_library() {
        let library = |path: &str| format!("{path}.{NATIVE_EXTENSION}");
        let (libraries, configs, warnings) = reach(
            &[
                (
                    "src/.config.luau",
                    "return { luau = { aliases = { libs = \"../native\" } } }",
                ),
                ("src/main.luau", "require(\"@libs/a\") require(\"@self/b\")"),
                (library("native/a").as_str(), "x"),
                (library("src/main/b").as_str(), "x"),
            ],
            "require(\"./src/main\")",
        );
        assert_eq!(libraries, [library("native/a"), library("src/main/b")]);
        assert_eq!(configs, ["src/.config.luau"]);
        assert!(warnings.is_empty(), "{warnings:?}");
    }

    #[test]
    fn the_configuration_on_each_bundled_and_named_files_way_is_carried_and_nothing_else() {
        let (_dir, root) = app(&[
            (".luaurc", r#"{"aliases":{"shared":"./shared"}}"#),
            ("lib/.config.luau", "return {}"),
            ("lib/util.luau", "return 1"),
            ("unrelated/.luaurc", "{}"),
            ("main.luau", "return 1"),
        ]);
        let source = "--[[neoc-chunk main.luau]]\nreturn require(\"./lib/util\")\n";
        let (reached, _) = reached(&root, source, &mut Budget::default()).unwrap();
        assert_eq!(
            reached.configs.keys().collect::<Vec<_>>(),
            [".luaurc", "lib/.config.luau"]
        );
    }

    #[test]
    fn a_library_is_reached_where_a_literal_require_leads_and_carried_at_that_path() {
        let library = format!("native/my_lib.{NATIVE_EXTENSION}");
        let (_dir, root) = app(&[
            (".luaurc", r#"{"aliases": {"mine": "./native/my_lib"}}"#),
            (library.as_str(), "not a library"),
        ]);
        let source = "--[[neoc-chunk main.luau]]\nlocal a = require(\"@mine\")\nlocal b = require(\"./nothing\")\n";
        let budget = &mut Budget::default();
        let (reached, _) = reached(&root, source, budget).unwrap();
        assert_eq!(
            reached.libraries,
            BTreeMap::from([(library.clone(), root.join(&library))])
        );
        assert_eq!(reached.configs.keys().collect::<Vec<_>>(), [".luaurc"]);
        // only the grant's own library is carried, and it is checked first, from the bytes read: this one is not a
        // library
        assert!(plan(&reached, "other").is_empty());
        let Err(Failure::Error(refused)) =
            natives(&reached, &grants(&["my_lib"]), "neoc.json", budget)
        else {
            panic!("a file that is not a library was carried");
        };
        assert!(refused.contains("is not a shared library"), "{refused}");
    }

    /// Every library of the grant a path or an alias reaches is carried, in path order, at its path in the app.
    #[test]
    fn each_library_a_path_or_an_alias_reaches_is_carried_at_its_path() {
        let library = |path: &str| format!("{path}.{NATIVE_EXTENSION}");
        let (_dir, root) = app(&[
            (library("a/my_lib").as_str(), "a"),
            (library("b/my_lib").as_str(), "b"),
        ]);
        let reached = Reached {
            libraries: [library("b/my_lib"), library("a/my_lib")]
                .into_iter()
                .map(|path| (path.clone(), root.join(path)))
                .collect(),
            ..Reached::default()
        };
        let carried: Vec<String> = plan(&reached, "my_lib")
            .into_iter()
            .map(|planned| planned.carried)
            .collect();
        assert_eq!(carried, [library("a/my_lib"), library("b/my_lib")]);
    }

    /// Nothing outside the app's folder is reached or read: not by an alias that climbs out or is absolute, not a
    /// `.luaurc` above it, not through a link (Unix) out of it.
    #[test]
    fn nothing_outside_the_apps_folder_is_reached_or_read() {
        let library = |path: &str| format!("{path}.{NATIVE_EXTENSION}");
        let (_outer, outer) = app(&[
            (
                ".luaurc",
                r#"{"aliases": {"above": "./app/native/my_lib"}}"#,
            ),
            (library("outside/my_lib").as_str(), "x"),
        ]);
        let root = outer.join("app");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join(".luaurc"),
            format!(
                r#"{{"aliases": {{"up": "../outside/my_lib", "abs": "{}", "linked": "./linked/my_lib"}}}}"#,
                outer.join("outside/my_lib").to_string_lossy().replace('\\', "/")
            ),
        )
        .unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(outer.join("outside"), root.join("linked")).unwrap();
        let source = "--[[neoc-chunk main.luau]]\nrequire(\"@up\") require(\"@abs\") require(\"@linked\") \
                      require(\"@above\") require(\"../outside/my_lib\")\n\
                      --[[neoc-chunk ../shared/x.luau]]\nrequire(\"@above\")\n";
        let (reached, _) = reached(&root, source, &mut Budget::default()).unwrap();
        assert!(reached.libraries.is_empty(), "{reached:?}");
        assert_eq!(reached.configs.keys().collect::<Vec<_>>(), [".luaurc"]);
        assert_eq!(inside(&root, ""), None);
        assert_eq!(inside(&root, "/etc/hosts"), None);
    }

    /// Decision 014's limits hold for what an executable carries: counted from the size the file system gives,
    /// before a file is read, and by the path it is carried at.
    #[test]
    fn what_an_executable_carries_is_held_to_a_packages_limits() {
        let (_dir, root) = app(&[("small", "abc")]);
        let big = root.join("big");
        std::fs::File::create(&big)
            .unwrap()
            .set_len(u64::try_from(MAX_FILES).unwrap() + 1)
            .unwrap();
        let over = Budget::default().read(&big, "big").unwrap_err();
        assert!(over.contains("over 32 MiB"), "{over}");
        let mut budget = Budget::default();
        assert_eq!(budget.read(&root.join("small"), "small").unwrap(), b"abc");
        let long = "x".repeat(MAX_PATH + 1);
        assert!(
            budget
                .read(&root.join("small"), &long)
                .unwrap_err()
                .contains("over 240 characters")
        );
        let mut budget = Budget::default();
        for _ in 0..MAX_ENTRIES {
            budget.bundle(0).unwrap();
        }
        assert!(
            budget
                .bundle(0)
                .unwrap_err()
                .contains("more than 2000 files")
        );
        assert!(
            Budget::default()
                .read(&root.join("missing"), "missing")
                .is_err()
        );
    }

    /// A configuration file outside the app's folder is not there for the resolver (the executable carries none), so
    /// it is neither read nor carried; one inside is read once, and the bytes the resolver is given are the ones
    /// carried, whatever the file holds later.
    #[test]
    fn a_configuration_file_is_read_once_inside_the_app_and_its_bytes_carried() {
        let (_outer, outer) = app(&[(".luaurc", r#"{"aliases": {"above": "./app"}}"#)]);
        let root = outer.join("app");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join(".luaurc"), "{}").unwrap();
        let record = Record::default();
        let probe = Probe {
            root: root.clone(),
            record: record.clone(),
        };
        assert!(!probe.exists("../.luaurc"));
        assert_eq!(probe.read("../.luaurc"), None);
        assert!(probe.exists(".luaurc"));
        assert_eq!(probe.read(".luaurc").as_deref(), Some(&b"{}"[..]));
        std::fs::write(root.join(".luaurc"), r#"{"aliases": {}}"#).unwrap();
        assert_eq!(probe.read("./.luaurc").as_deref(), Some(&b"{}"[..]));
        let touched = record.lock().unwrap();
        assert_eq!(
            touched.configs,
            BTreeMap::from([(".luaurc".to_owned(), b"{}".to_vec())])
        );
        assert_eq!(touched.budget.entries, 1);
        assert!(touched.refused.is_none());
    }

    /// A configuration file is counted against the package's limits before it is read: one over them stops compile
    /// with the limit, rather than being read, used and dropped.
    #[test]
    fn a_configuration_file_over_the_limits_stops_compile() {
        let (_dir, root) = app(&[]);
        std::fs::File::create(root.join(".luaurc"))
            .unwrap()
            .set_len(u64::try_from(MAX_FILES).unwrap() + 1)
            .unwrap();
        let source = "--[[neoc-chunk main.luau]]\nrequire(\"@x/y\")\n";
        let over = reached(&root, source, &mut Budget::default()).unwrap_err();
        assert!(
            over.starts_with(".luaurc: ") && over.contains("over 32 MiB"),
            "{over}"
        );
        let (_dir, root) = app(&[(".luaurc", "{}")]);
        let mut full = Budget::default();
        for _ in 0..MAX_ENTRIES {
            full.bundle(0).unwrap();
        }
        let over = reached(&root, source, &mut full).unwrap_err();
        assert!(over.contains("more than 2000 files"), "{over}");
        // what was counted stays counted for what is carried next
        let mut budget = Budget::default();
        reached(&root, source, &mut budget).unwrap();
        assert_eq!(budget.entries, 1);
    }

    /// Finding the libraries has bounds of its own: the Luau files followed, the bytes of their source (counted before
    /// each is read) and the `require`s asked.
    #[test]
    fn finding_the_libraries_is_bounded() {
        let (_dir, root) = app(&[("small.luau", "return 1")]);
        let big = root.join("big.luau");
        std::fs::File::create(&big)
            .unwrap()
            .set_len(u64::try_from(MAX_FILES).unwrap() + 1)
            .unwrap();
        let source = "--[[neoc-chunk main.luau]]\nrequire(\"./small\") require(\"./big\")\n";
        let over = reached(&root, source, &mut Budget::default()).unwrap_err();
        assert_eq!(
            over,
            "big.luau: the Luau files neoc compile reads to find the app's libraries would be over 32 MiB"
        );
        let mut discovery = Discovery::default();
        assert_eq!(
            discovery.read(&root.join("small.luau"), "small.luau"),
            Ok(Some(b"return 1".to_vec()))
        );
        assert_eq!(
            discovery.read(&root.join("missing.luau"), "missing.luau"),
            Ok(None)
        );
        discovery.followed = MAX_ENTRIES;
        let over = discovery
            .read(&root.join("small.luau"), "small.luau")
            .unwrap_err();
        assert!(over.contains("more than 2000 Luau files"), "{over}");
        let mut discovery = Discovery::default();
        discovery.ask("main.luau", MAX_REQUIRES).unwrap();
        let over = discovery.ask("main.luau", 1).unwrap_err();
        assert!(
            over.starts_with("main.luau: ") && over.contains("more than 20000 requires"),
            "{over}"
        );
    }

    #[test]
    fn any_other_failure_is_reported_as_an_error_line() {
        let failure = Failure::from("main.luau: there is no script to run (--entry)".to_owned());
        assert_eq!(
            failure.report(),
            "error: main.luau: there is no script to run (--entry)"
        );
    }
}
