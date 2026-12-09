//! The bundle: a package as one `.luau` file that runs as it is.
//!
//! ```text
//! --[==[neoc-bundle 1
//! { "allow": ["@neoc/json"] }
//! ]==]
//! --[[neoc-chunk a.luau]]do local __module = function(...) ... a module's source ...
//! end
//! package.preload["a"] = __module
//! end
//! --[[neoc-chunk main.luau]]... the entry's source ...
//! ```
//!
//! Each file starts on the line of its marker, so [`chunks`] gives a host the pieces to run as chunks named for the
//! files, and an error says `a.luau:3` rather than a line of the whole text.
//!
//! The header comment holds the manifest (the contents of `neoc.json` or `neocloud.json`) for whoever reads the file
//! with [`header`]. Each module the entry requires, directly or through another, is an entry of `package.preload`, as
//! the Lua manual's §5.3 has it: which files those are is decided when the bundle is written, by searching the `path`
//! it is given (a `package.path`) over the [`ModuleSource`] for every literal `require` in a file. So inside a bundle
//! `require` is the engine's own: a module runs once, whoever requires it, and one that requires itself is an error.
//! A name that is not a Luau file there (a built-in `@neoc/*` module, a native library, a name built at
//! run time) is left to the loaders the program has. Native libraries are never inside a bundle.
//!
//! A file a literal `require("./x")`, `require("../x")` or `require("@alias/x")` reaches is in the bundle as well, when
//! the engine's own `require` of that path finds a Luau file ([`relative_module`], [`alias_module`]; an alias only when
//! the nearest `.luaurc` defines it as plain JSON, as a folder inside the app). It is a `package.preload` entry under
//! [`FILE_NAME`] and its path, loaded with no arguments, and a file that requires one starts with a [`shim`]: a
//! `require` of its own that answers those names from `package.preload` and gives every other one to the engine's, so
//! the bundle runs from a folder that holds none of the app's files. What the engine refuses is not in the bundle.

use crate::{
    MAX_ENTRIES, MAX_FILES, PackageError,
    scan::{computed_requires, literal_requires_within, package_path_assignments},
};
use neoc_vm_core::Life;
use neoc_vm_core::mlua::{self, Lua};
use neoc_vm_core::package::{PackageConfig, make_engine};
use neoc_vm_core::resolve::{
    ModuleSource, NativeLoader, PathStyle, expand, normalize, not_a_file_name, templates,
};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt::Write as _;
use std::sync::{Arc, Mutex, PoisonError};

/// The word after the comment's opening bracket.
pub(crate) const MAGIC: &str = "neoc-bundle";
/// What a marker line starts with, then the file's name and `]]`.
const CHUNK: &str = "--[[neoc-chunk ";
/// The format's version, after [`MAGIC`].
pub(crate) const VERSION: u32 = 1;
/// What a file reached by a path is loaded with: a path's module is run with no arguments, where a bare name's gets its
/// name (the Lua loaders' way), so `select('#', ...)` in it counts the same as under `neoc run`. It is run once, and what
/// it returned is kept here, since `require` takes a module that returned `false` for one not loaded and asks the loader
/// again, where a path's module is cached whatever it returned.
const PATH_LOADER: &str = "(function() local done, value return function() if not done then value = __module() done = true end return value end end)()";
/// What a bundle's error ends with, after the file that took it past the limit on what a package may hold, when a path
/// reached that file (`neoc compile` words it as the bound on what it reads to find libraries)...
pub const OVER_BY_PATH: &str = "the Luau files a bundle reads by a path would be over 32 MiB";
/// ...and when a bare name or the entry did.
pub const OVER_LIMIT: &str = "the bundle's files would be over 32 MiB";
/// ...and when more Luau files than compile's own bound would be followed...
pub const OVER_FILES_FOLLOWED: &str = "neoc bundle would follow more than 2000 Luau files";
/// ...or more literal requires than its bound would be asked.
pub const OVER_REQUIRES: &str = "neoc bundle would resolve more than 20000 requires";
/// The most requires a bundle asks the resolver (the bound `neoc compile` has on the same work).
pub const MAX_REQUIRES: usize = 10 * MAX_ENTRIES;

/// ...and when a configuration file the resolver read did.
pub const OVER_CONFIG: &str =
    "the configuration read to resolve the bundle's requires would take its files over 32 MiB";

/// What a name in `package.preload` starts with when it stands for a file a literal `require("./x")` or `require("../x")`
/// reaches: the name is not a path (so it is a module name the Lua loaders ask `package.preload` about), then the
/// file's path in the app.
const FILE_NAME: &str = "neoc-bundle:";

/// A string as a Luau literal.
fn quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            // every byte of the character's UTF-8, so the literal is the same string as the name (a C1 control,
            // U+0080 to U+009F, is two bytes; one escape of its code point was a different key)
            c if c.is_control() => {
                for byte in c.encode_utf8(&mut [0; 4]).bytes() {
                    let _ = write!(out, "\\{byte:03}");
                }
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// What a bundle's writer found by following the literal `require`s from the entry.
struct Reach {
    /// The files reachable from the entry, by path, with their source.
    files: BTreeMap<String, String>,
    /// For each file a literal `require` of a bare name reaches, the module names that reach it: the first file
    /// `path`'s templates name for each.
    names: BTreeMap<String, BTreeSet<String>>,
    /// For each file, what its literal `require`s of a relative path (`./x`, `../x`) reach: the name as written, and the
    /// file it stands for, as the requiring file's own folder reads it.
    relative: BTreeMap<String, BTreeMap<String, String>>,
    warnings: Vec<String>,
}

/// Whether `name` is a path relative to the requiring file, which `require` of a path reads from that file's folder.
fn is_relative(name: &str) -> bool {
    name.starts_with("./") || name.starts_with("../")
}

/// The runtime's own `require`, asked where a literal `require` of a relative path or an alias leads: an engine made
/// as `neoc run` makes it, over the app's files, in which no Luau file is run (the one `require` reaches is noted and
/// its load refused) and no library is opened. So the path walk, an `init` file's scope, an alias's configuration (and
/// what makes a `.luaurc` invalid) and the refusals are the engine's, never a second reading of them here. A `.config.luau` on the way runs once, in that engine, as it does for `neoc compile`.
struct Resolver {
    source: Arc<dyn ModuleSource>,
    budget: Budget,
    /// One engine for every question: what it is asked of a file is answered for all its requires at once, and a file
    /// it has reached under one name answers every other spelling of it.
    engine: std::cell::OnceCell<Lua>,
}

/// What the runtime's `require` is given as the app's files: a Luau file it would run is noted and refused.
struct Probe {
    source: Arc<dyn ModuleSource>,
    budget: Budget,
}

/// What a bundle has read against the limit on a package's files: the files, and each configuration file the resolver
/// read, whole and kept by path (counted once, however many questions read it, as `neoc compile` keeps them), and why a
/// read was refused.
#[derive(Default)]
struct Spent {
    total: usize,
    configs: BTreeMap<String, Vec<u8>>,
    refused: Option<String>,
}

type Budget = Arc<Mutex<Spent>>;

fn spent(budget: &Budget) -> std::sync::MutexGuard<'_, Spent> {
    budget.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether `path` is a file the engine reads for its aliases.
fn is_configuration(path: &str) -> bool {
    path.rsplit(['/', '\\']).next().is_some_and(|name| name == ".luaurc" || name == ".config.luau")
}

impl ModuleSource for Probe {
    /// A configuration file inside the app's folder, read no further than the room the limit leaves (and one byte more,
    /// so passing it is seen); one that passes it is refused, naming the file, and nothing of it is decoded.
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        if !is_configuration(path) || !self.source.contained(path) || !self.source.exists(path) {
            return None;
        }
        let mut spent = spent(&self.budget);
        if spent.refused.is_some() {
            return None;
        }
        // what was read whole before is what is given again, and is not counted again
        if let Some(bytes) = spent.configs.get(path) {
            return Some(bytes.clone());
        }
        let room = MAX_FILES.saturating_sub(spent.total.saturating_add(path.len()));
        let bytes = self.source.read_capped(path, room.saturating_add(1))?;
        if bytes.len() > room {
            spent.refused = Some(format!("{path}: {OVER_CONFIG}"));
            return None;
        }
        spent.total += bytes.len() + path.len();
        spent.configs.insert(path.to_owned(), bytes.clone());
        Some(bytes)
    }

    fn exists(&self, path: &str) -> bool {
        self.source.contained(path) && self.source.exists(path)
    }

    /// A Luau file the resolver reaches is never read or run: what the engine is given for it is a module that returns
    /// the file's name, so `require` answers with the file whichever way it was spelled.
    fn read_or_why(&self, path: &str) -> Result<Vec<u8>, String> {
        Ok(format!("return {}", quote(path)).into_bytes())
    }

    fn is_dir(&self, path: &str) -> bool {
        self.source.contained(path) && self.source.is_dir(path)
    }

    fn library_file(&self, path: &str) -> Option<String> {
        self.source.contained(path).then(|| self.source.library_file(path)).flatten()
    }

    fn path_style(&self) -> PathStyle {
        self.source.path_style()
    }
}

/// Native libraries as the app's files have them (a file there is a library, so it counts as a candidate as it does under
/// `neoc run`), never opened.
struct Unopened(Arc<dyn ModuleSource>);

impl NativeLoader for Unopened {
    fn exists(&self, path: &str) -> bool {
        self.0.contained(path) && self.0.exists(path)
    }

    fn open(&self, _: &Lua, _: &str, _: &str) -> mlua::Result<Option<mlua::Function>> {
        Err(mlua::Error::runtime("not opened by neoc bundle"))
    }

    fn link(&self, _: &str) -> mlua::Result<()> {
        Err(mlua::Error::runtime("not opened by neoc bundle"))
    }
}

impl Resolver {
    fn new(source: Arc<dyn ModuleSource>, budget: Budget) -> Self {
        Self { source, budget, engine: std::cell::OnceCell::new() }
    }

    /// An engine as `neoc run` makes it over the app's files.
    fn engine(&self) -> Result<&Lua, PackageError> {
        if let Some(engine) = self.engine.get() {
            return Ok(engine);
        }
        let probe = Probe { source: self.source.clone(), budget: self.budget.clone() };
        let config = PackageConfig {
            allowed: Some(Vec::new()),
            ..PackageConfig::default()
                .reading(Arc::new(probe))
                .loading_native(Arc::new(Unopened(self.source.clone())))
        };
        let engine = make_engine(Life::new(), &config).map_err(|e| PackageError::new(e.to_string()))?;
        Ok(self.engine.get_or_init(|| engine))
    }

    /// The Luau file each of `specs`, written in `file`, reaches, as the engine names it (normalised), by spec: a spec
    /// the engine reaches no Luau file by (it refuses the path, finds a library, or the path is no file of the app's)
    /// is not there. One chunk, named for `file`, asks them all.
    fn reach(&self, file: &str, specs: &[String]) -> Result<BTreeMap<String, String>, PackageError> {
        const ASK: &str = "local found = {} for _, spec in ipairs((...)) do local ok, value = pcall(require, spec) \
                           if ok and type(value) == 'string' then found[spec] = value end end return found";
        let answers: BTreeMap<String, String> = self
            .engine()?
            .load(ASK)
            .set_name(format!("@{file}"))
            .call(specs.to_vec())
            .map_err(|e| PackageError::new(format!("{file}: {e}")))?;
        if let Some(why) = spent(&self.budget).refused.clone() {
            return Err(PackageError::new(why));
        }
        let style = self.source.path_style();
        Ok(answers
            .into_iter()
            .map(|(spec, path)| (spec, normalize(&style.normalize(&path))))
            .filter(|(_, path)| matches!(path.rsplit_once('.'), Some((_, "luau" | "lua"))))
            .collect())
    }
}

/// Whether the file the engine reached is inside the app's folder: not absolute and not above it.
fn inside(path: &str) -> bool {
    !path.starts_with('/') && !path.contains(':') && path != ".." && !path.starts_with("../")
}

/// Whether the relative `spec` in `file` climbs above the app's folder, wherever the files are.
fn leaves_the_app(file: &str, spec: &str) -> bool {
    let is_init = file.rsplit('/').next().is_some_and(|name| name == "init.luau" || name == "init.lua");
    // the requirer's module is at this depth, and `./` is its parent
    let Some(mut depth) = (file.split('/').count() - usize::from(is_init)).checked_sub(1) else {
        return true;
    };
    let mut parts = spec.split('/');
    if parts.next() == Some("..") {
        let Some(up) = depth.checked_sub(1) else { return true };
        depth = up;
    }
    for part in parts {
        match part {
            ".." => match depth.checked_sub(1) {
                Some(up) => depth = up,
                None => return true,
            },
            "" | "." => {}
            _ => depth += 1,
        }
    }
    false
}

fn reach(entry: &str, source: &Arc<dyn ModuleSource>, path: &str) -> Result<Reach, PackageError> {
    let budget = Budget::default();
    let resolver = Resolver::new(source.clone(), budget.clone());
    let mut found = Reach {
        files: BTreeMap::new(),
        names: BTreeMap::new(),
        relative: BTreeMap::new(),
        warnings: Vec::new(),
    };
    let mut queue = VecDeque::from([entry.to_owned()]);
    let mut seen = BTreeSet::from([entry.to_owned()]);
    // what has been read, against the limit on a package's files, and what a path reached
    let (mut by_path, mut followed, mut asked) = (BTreeSet::new(), 0_usize, 0_usize);
    while let Some(file) = queue.pop_front() {
        // the same bounds `neoc compile` has on the Luau files it follows and the requires it asks, before any is read
        followed += 1;
        if followed > MAX_ENTRIES {
            return Err(PackageError::new(format!("{file}: {OVER_FILES_FOLLOWED}")));
        }
        // the file is read no further than the room the limit leaves (and one byte more, so passing it is seen)
        let room = MAX_FILES.saturating_sub(spent(&budget).total.saturating_add(file.len()));
        let bytes = source
            .read_capped(&file, room.saturating_add(1))
            .ok_or_else(|| PackageError::new(format!("there is no {file}")))?;
        if bytes.len() > room {
            let over = if by_path.contains(&file) { OVER_BY_PATH } else { OVER_LIMIT };
            return Err(PackageError::new(format!("{file}: {over}")));
        }
        spent(&budget).total += bytes.len() + file.len();
        let text =
            String::from_utf8(bytes).map_err(|_| PackageError::new(format!("{file} is not UTF-8 text")))?;
        // collecting stops past the requires still allowed, so no more than that is ever held
        let names = literal_requires_within(&text, MAX_REQUIRES.saturating_sub(asked))
            .ok_or_else(|| PackageError::new(format!("{file}: {OVER_REQUIRES}")))?;
        let local: Vec<String> =
            names.iter().filter(|name| is_relative(name) || name.starts_with('@')).cloned().collect();
        asked = asked.saturating_add(1 + local.len());
        if asked > MAX_REQUIRES {
            return Err(PackageError::new(format!("{file}: {OVER_REQUIRES}")));
        }
        let reached = if local.is_empty() { BTreeMap::new() } else { resolver.reach(&file, &local)? };
        for name in names {
            if is_relative(&name) || name.starts_with('@') {
                match reached.get(&name).cloned() {
                    Some(target) if inside(&target) => {
                        by_path.insert(target.clone());
                        if seen.insert(target.clone()) {
                            queue.push_back(target.clone());
                        }
                        found.relative.entry(file.clone()).or_default().insert(name, target);
                    }
                    reached if reached.is_some() || (is_relative(&name) && leaves_the_app(&file, &name)) => {
                        found.warnings.push(format!(
                            "{file}: require(\"{name}\") leaves the app's folder: that file can't be included in the bundle, and will be looked up at run time"
                        ));
                    }
                    _ => {}
                }
                continue;
            }
            if not_a_file_name(&name) {
                continue;
            }
            // a bare name is searched where `package.path` says (the app's own `LUA_PATH` included, which may name a
            // folder beside the app): that is the program's own configuration, as for `neoc run`, so unlike a
            // relative path or an alias it is not held to the app's folder
            let target = templates(path)
                .map(|template| normalize(&expand(template, &name)))
                .find(|target| source.exists(target));
            if let Some(target) = target {
                if seen.insert(target.clone()) {
                    queue.push_back(target.clone());
                }
                found.names.entry(target).or_default().insert(name);
            }
        }
        found.warnings.extend(computed_requires(&text).into_iter().map(|line| {
            format!("{file}:{line}: require with a computed name: that module can't be included in the bundle, and will be looked up at run time")
        }));
        found.warnings.extend(package_path_assignments(&text).into_iter().map(|line| {
            format!("{file}:{line}: package.path is assigned at run time: Luau files found only through it can't be included in the bundle")
        }));
        found.files.insert(file, text);
    }
    Ok(found)
}

/// What starts a file's chunk when it requires other files by a relative path: a `require` of its own that answers
/// those names from `package.preload` (each file a relative path reaches is there under [`FILE_NAME`] and its path), and
/// passes every other name, and everything else it is given, to the engine's. The bundle does not run from the folder
/// the sources were in, so a path read from the file's place in the app could not be found there. It is one line, with
/// the file's text after it, so the file's lines are still its own, and it is made of nothing but the file's names, so
/// it does not need another chunk to have run.
fn shim(relative: Option<&BTreeMap<String, String>>) -> String {
    let Some(relative) = relative.filter(|relative| !relative.is_empty()) else { return String::new() };
    let entries: Vec<String> = relative
        .iter()
        .map(|(name, target)| format!("[{}] = {}", quote(name), quote(&format!("{FILE_NAME}{target}"))))
        .collect();
    format!(
        "local require = (function(__require, __files) return function(__name, ...) local __file = __files[__name] \
         if __file then return __require(__file) end return __require(__name, ...) end end)(require, {{{}}}) ",
        entries.join(", ")
    )
}

/// A bundle's text, and what the writer could not follow.
#[derive(Debug)]
pub struct Built {
    pub text: String,
    /// One line for each `require` with a computed name (`file:line: ...`): the module it names is not in the bundle.
    pub warnings: Vec<String>,
}

/// A bundle of `entry` and every Luau file it requires, found by `path` (a `package.path`) over `source`, carrying
/// `manifest` in its header, with the warnings for the files it could not follow.
///
/// # Errors
/// The entry (or a file it requires) is missing or not UTF-8 text.
pub fn build<S: ModuleSource + Clone + 'static>(
    entry: &str,
    source: &S,
    path: &str,
    manifest: &Map<String, Value>,
) -> Result<Built, PackageError> {
    // the entry as the source reads a path (on Windows `sub\main.luau` is `sub/main.luau`; elsewhere a backslash is a
    // character of the name), so each file's name is the one the engine will call it
    let entry = source.path_style().normalize(entry);
    let source: Arc<dyn ModuleSource> = Arc::new(source.clone());
    let Reach { files, names, relative, warnings } = reach(&entry, &source, path)?;
    let reached_by_path: BTreeSet<&String> = relative.values().flat_map(BTreeMap::values).collect();
    let json = serde_json::to_string_pretty(manifest).map_err(|e| PackageError::new(e.to_string()))?;
    // a level of `=` the manifest does not close early
    let level = (0..=json.len())
        .map(|n| "=".repeat(n))
        .find(|level| !json.contains(&format!("]{level}]")))
        .unwrap_or_default();
    let mut out = format!("--[{level}[{MAGIC} {VERSION}\n{json}\n]{level}]\n");
    for (file, text) in files.iter().filter(|(file, _)| **file != entry) {
        // the source follows the marker's line, so its lines are the file's own
        let shim = shim(relative.get(file));
        let _ = write!(out, "{}do local __module = function(...) {shim}{text}\nend\n", marker(file));
        for name in names.get(file).into_iter().flatten() {
            let _ = writeln!(out, "package.preload[{}] = __module", quote(name));
        }
        if reached_by_path.contains(file) {
            let _ =
                writeln!(out, "package.preload[{}] = {PATH_LOADER}", quote(&format!("{FILE_NAME}{file}")));
        }
        out.push_str("end\n");
    }
    let _ = write!(
        out,
        "{}{}{}",
        marker(&entry),
        shim(relative.get(&entry)),
        files.get(&entry).map_or("", String::as_str)
    );
    Ok(Built { text: out, warnings })
}

/// The line that starts the chunk of `file`, a comment so a bundle is still a script that runs as it is.
fn marker(file: &str) -> String {
    format!("{CHUNK}{file}]]")
}

/// One file of a bundle, to run as a chunk named for it.
#[derive(Debug, PartialEq, Eq)]
pub struct Chunk<'a> {
    pub file: &'a str,
    /// The file's lines begin at the line of the marker, so an error's line is the file's own.
    pub text: &'a str,
}

impl Chunk<'_> {
    /// Whether a literal `require` of a relative path or an alias reached this file when the bundle was written: its
    /// chunk registers it under a [`FILE_NAME`] name.
    #[must_use]
    pub fn reached_by_path(&self) -> bool {
        let entry =
            format!("package.preload[{}] = {PATH_LOADER}", quote(&format!("{FILE_NAME}{}", self.file)));
        // the lines `package.preload[...] = ...` between the file's end and the chunk's last `end`
        self.text
            .lines()
            .rev()
            .skip(1)
            .take_while(|line| line.starts_with("package.preload["))
            .any(|line| line == entry)
    }
}

/// The files of a bundle in the order they run, the entry last; empty when the text is not a bundle.
#[must_use]
pub fn chunks(text: &str) -> Vec<Chunk<'_>> {
    let at_line_start = |text: &str, at: usize| at == 0 || text[..at].ends_with('\n');
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.match_indices(CHUNK).map(|(at, _)| at).find(|at| at_line_start(rest, *at)) {
        let after = &rest[at + CHUNK.len()..];
        let Some(end) = after.find("]]") else { break };
        let body = &after[end + 2..];
        let next = body
            .match_indices(CHUNK)
            .map(|(at, _)| at)
            .find(|at| at_line_start(body, *at))
            .unwrap_or(body.len());
        found.push(Chunk { file: &after[..end], text: &body[..next] });
        rest = &body[next..];
    }
    found
}

/// The manifest in a bundle's header: `None` when the text is not a bundle (a plain script).
///
/// # Errors
/// The text is a bundle whose header is not a JSON object, or is not closed.
pub(crate) fn header(text: &str) -> Option<Result<Map<String, Value>, PackageError>> {
    let rest = text.strip_prefix("--[")?;
    let level = rest.len() - rest.trim_start_matches('=').len();
    let rest = rest.get(level..)?.strip_prefix('[')?.strip_prefix(MAGIC)?;
    let (version, rest) = rest.split_once('\n')?;
    let close = format!("]{}]", "=".repeat(level));
    Some((|| {
        if version.trim() != VERSION.to_string() {
            return Err(PackageError::new(format!(
                "a {MAGIC} of version{version}: this build reads version {VERSION}"
            )));
        }
        let (json, _) =
            rest.split_once(&close).ok_or_else(|| PackageError::new("the bundle's header is not closed"))?;
        match serde_json::from_str(json) {
            Ok(Value::Object(manifest)) => Ok(manifest),
            _ => Err(PackageError::new("the bundle's header is not a JSON object")),
        }
    })())
}

#[cfg(test)]
mod tests {
    use super::*;
    use neoc_vm_core::resolve::{DEFAULT_PATH, MemorySource};

    fn memory(files: &[(&str, &str)]) -> MemorySource {
        MemorySource::new(files.iter().map(|(p, s)| ((*p).to_owned(), s.as_bytes().to_vec())))
    }

    #[test]
    fn a_bundle_follows_literal_requires_and_leaves_built_ins_to_the_host() {
        let source = memory(&[
            ("main.luau", "local a = require('a')\nlocal j = require('@neoc/json')\nreturn a"),
            ("a.luau", "return require('sub.b')"),
            ("sub/b.luau", "return 1"),
            ("unused.luau", "return 2"),
        ]);
        let text = build("main.luau", &source, DEFAULT_PATH, &Map::new()).unwrap().text;
        let files: Vec<_> = chunks(&text).iter().map(|chunk| chunk.file).collect();
        assert_eq!(files, ["a.luau", "sub/b.luau", "main.luau"], "{text}");
        assert!(!text.contains("unused") && !text.contains("preload[\"@neoc/json\"]"), "{text}");
        assert!(text.contains("package.preload[\"sub.b\"] = __module"), "{text}");
    }

    /// Runs the chunks of `text` the way a host does (each as a chunk named for its file, the entry last) on an engine
    /// that has no files, and returns what the entry returns.
    fn run_bundle(text: &str) -> mlua::Result<String> {
        let lua = mlua::Lua::new();
        let (package, preload, loaded) = (lua.create_table()?, lua.create_table()?, lua.create_table()?);
        package.set("preload", preload.clone())?;
        lua.globals().set("package", package)?;
        let require = lua.create_function(move |_, name: String| {
            if let Some(value) = loaded.get::<Option<mlua::Value>>(name.as_str())? {
                return Ok(value);
            }
            let Some(module) = preload.get::<Option<mlua::Function>>(name.as_str())? else {
                return Err(mlua::Error::runtime(format!("module '{name}' not found")));
            };
            let value: mlua::Value = module.call(name.as_str())?;
            loaded.set(name.as_str(), value.clone())?;
            Ok(value)
        })?;
        lua.globals().set("require", require)?;
        let mut last = String::new();
        for chunk in chunks(text) {
            last = lua
                .load(chunk.text)
                .set_name(format!("@{}", chunk.file))
                .eval::<Option<String>>()?
                .unwrap_or_default();
        }
        Ok(last)
    }

    #[test]
    fn a_relative_require_is_answered_from_the_bundle_in_each_files_own_folder() {
        let source = memory(&[
            (
                "main.luau",
                "local a = require('./a')
local b = require('./lib/b')
return a .. b",
            ),
            ("a.luau", "return 'a'"),
            ("lib/b.luau", "return require('../c') .. require('./d')"),
            ("c.luau", "return 'c'"),
            ("lib/d.luau", "return 'd'"),
        ]);
        let text = build("main.luau", &source, DEFAULT_PATH, &Map::new()).unwrap().text;
        let files: Vec<_> = chunks(&text).iter().map(|chunk| chunk.file).collect();
        assert_eq!(files, ["a.luau", "c.luau", "lib/b.luau", "lib/d.luau", "main.luau"], "{text}");
        assert_eq!(run_bundle(&text).unwrap(), "acd");
    }

    /// The files a bundle of `main.luau` over `files` holds, in order, the entry last.
    fn bundled(files: &[(&str, &str)]) -> Vec<String> {
        let text = build("main.luau", &memory(files), DEFAULT_PATH, &Map::new()).unwrap().text;
        chunks(&text).iter().map(|chunk| chunk.file.to_owned()).collect()
    }

    #[test]
    fn an_init_file_is_its_folder_and_a_folder_with_an_init_is_a_module() {
        let files = bundled(&[
            ("main.luau", "return require('./one') .. require('./two') .. require('./pkg')"),
            ("one.lua", "return '1'"),
            ("two/init.luau", "return '2' .. require('./sib')"),
            ("sib.luau", "return 's'"),
            ("pkg/init.luau", "return 'p' .. require('./other')"),
            ("other.luau", "return 'o'"),
        ]);
        assert_eq!(
            files,
            ["one.lua", "other.luau", "pkg/init.luau", "sib.luau", "two/init.luau", "main.luau"]
        );
    }

    /// Each of these is a `require` the engine refuses or does not resolve to a Luau file, so it is not in the bundle (and
    /// at run time the engine's own `require` answers it, as it did before): two candidate files, two `init` files, a
    /// file named `init` as if it were a module, an `init` file at the source's root asking for a neighbour, a folder
    /// that is not there stepped through, a folder with no `init`.
    #[test]
    fn a_path_the_engine_refuses_is_not_in_the_bundle() {
        for (what, files) in [
            ("both extensions", vec![("x.luau", "return 1"), ("x.lua", "return 2")]),
            ("both init files", vec![("x/init.luau", "return 1"), ("x/init.lua", "return 2")]),
            ("a file and a folder's init", vec![("x.luau", "return 1"), ("x/init.luau", "return 2")]),
            ("an explicit init", vec![("x/init.luau", "return 1")]),
            ("a folder with no init", vec![("x/y.luau", "return 1")]),
            ("a missing folder", vec![("y.luau", "return 1")]),
        ] {
            let spec = match what {
                "an explicit init" => "./x/init",
                "a missing folder" => "./missing/../y",
                _ => "./x",
            };
            let mut all = vec![("main.luau", format!("return require('{spec}')"))];
            all.extend(files.iter().map(|(file, text)| (*file, (*text).to_owned())));
            let all: Vec<(&str, &str)> = all.iter().map(|(file, text)| (*file, text.as_str())).collect();
            assert_eq!(bundled(&all), ["main.luau"], "{what}");
        }
        // an init file at the root has no parent folder to read `./` from
        let mut all = vec![("main.luau", "return require('./init')"), ("init.luau", "return require('./x')")];
        all.push(("x.luau", "return 1"));
        let text = build("init.luau", &memory(&all), DEFAULT_PATH, &Map::new()).unwrap().text;
        let files: Vec<_> = chunks(&text).iter().map(|chunk| chunk.file).collect();
        assert_eq!(files, ["init.luau"]);
    }

    /// A path's module runs with no arguments, as it does under `neoc run`, and a bare name's gets its name.
    #[test]
    fn a_module_reached_by_a_path_is_run_with_no_arguments() {
        let source = memory(&[
            ("main.luau", "return require('./count') .. ',' .. require('count')"),
            ("count.luau", "return tostring(select('#', ...))"),
        ]);
        let text = build("main.luau", &source, DEFAULT_PATH, &Map::new()).unwrap().text;
        assert_eq!(run_bundle(&text).unwrap(), "0,1");
        assert!(chunks(&text)[0].reached_by_path() && !chunks(&text)[1].reached_by_path());
    }

    /// A file is one module however it is named: a relative path and an alias the app's `.luaurc` defines for the same
    /// folder reach one file, so it runs once. Where the definition cannot be read from the text (code, not JSON,
    /// out of the app) the `require` is left to the engine.
    #[test]
    fn a_relative_path_and_a_local_alias_are_one_module() {
        let source = memory(&[
            (
                "main.luau",
                "local a = require('./lib/shared')
local b = require('@lib/shared')
local c = require('@LIB/shared')
return tostring(a == b and b == c) .. a.runs",
            ),
            (".luaurc", r#"{ "aliases": { "lib": "./lib" } }"#),
            (
                "lib/shared.luau",
                "_G.runs = (_G.runs or 0) + 1
return { runs = _G.runs }",
            ),
        ]);
        let text = build("main.luau", &source, DEFAULT_PATH, &Map::new()).unwrap().text;
        let files: Vec<_> = chunks(&text).iter().map(|chunk| chunk.file).collect();
        assert_eq!(files, ["lib/shared.luau", "main.luau"]);
        assert_eq!(run_bundle(&text).unwrap(), "true1");
        for (what, config) in [
            ("code", "return { aliases = { lib = './lib' } }"),
            ("not json", "{ aliases: broken"),
            ("out of the app", r#"{ "aliases": { "lib": "../lib" } }"#),
            ("absolute", r#"{ "aliases": { "lib": "/lib" } }"#),
        ] {
            let source = memory(&[
                ("main.luau", "return require('@lib/shared')"),
                (".luaurc", config),
                ("lib/shared.luau", "return 1"),
            ]);
            let text = build("main.luau", &source, DEFAULT_PATH, &Map::new()).unwrap().text;
            assert_eq!(chunks(&text).len(), 1, "{what}");
        }
        // a reserved alias is the engine's, and the nearest definition wins
        let source = memory(&[
            ("main.luau", "require('@neoc/json') require('./sub/inner')"),
            (".luaurc", r#"{ "aliases": { "neoc": "./lib", "sub": "./wrong" } }"#),
            ("sub/.luaurc", r#"{ "aliases": { "sub": "./deeper" } }"#),
            ("sub/inner.luau", "return require('@sub/x')"),
            ("sub/deeper/x.luau", "return 1"),
            ("wrong/x.luau", "return 2"),
        ]);
        let text = build("main.luau", &source, DEFAULT_PATH, &Map::new()).unwrap().text;
        let files: Vec<_> = chunks(&text).iter().map(|chunk| chunk.file).collect();
        assert_eq!(files, ["sub/deeper/x.luau", "sub/inner.luau", "main.luau"], "{text}");
    }

    /// An `init` file's alias scope is its parent's, as the engine reads it, a `.luaurc` that holds a key the engine
    /// refuses defines nothing, and `.` and an empty component in a path are the engine's to read.
    #[test]
    fn the_engine_decides_an_init_files_alias_scope_an_invalid_config_and_dots() {
        let files = [
            ("main.luau", "return require('./pkg')"),
            (".luaurc", r#"{ "aliases": { "sub": "./wrong" } }"#),
            ("pkg/.luaurc", r#"{ "aliases": { "sub": "./deeper" } }"#),
            ("pkg/init.luau", "return require('@sub/x')"),
            ("pkg/deeper/x.luau", "return 1"),
            ("wrong/x.luau", "return 2"),
        ];
        assert_eq!(bundled(&files), ["pkg/init.luau", "wrong/x.luau", "main.luau"]);
        let invalid = [
            ("main.luau", "return require('@sub/x')"),
            (".luaurc", r#"{ "aliases": { "sub": "./wrong" }, "bogus": 1 }"#),
            ("wrong/x.luau", "return 2"),
        ];
        assert_eq!(bundled(&invalid), ["main.luau"]);
        let dots = [
            ("main.luau", "return require('./sub/./x') .. require('./sub//y')"),
            ("sub/x.luau", "return 1"),
            ("sub/y.luau", "return 1"),
        ];
        assert_eq!(bundled(&dots), ["sub/x.luau", "sub/y.luau", "main.luau"]);
    }

    /// The entry is read as its source reads a path: on a Windows source a backslash separates, and anywhere else it is
    /// a character of the name.
    #[test]
    fn the_entry_is_named_as_its_source_reads_a_path() {
        #[derive(Clone)]
        struct Windows(MemorySource);
        impl ModuleSource for Windows {
            fn read(&self, path: &str) -> Option<Vec<u8>> {
                self.0.read(path)
            }
            fn is_dir(&self, path: &str) -> bool {
                self.0.is_dir(path)
            }
            fn path_style(&self) -> PathStyle {
                PathStyle::Windows
            }
        }
        let files = [("sub/main.luau", "return require('./helper')"), ("sub/helper.luau", "return 1")];
        let text = build("sub\\main.luau", &Windows(memory(&files)), DEFAULT_PATH, &Map::new()).unwrap().text;
        let names: Vec<_> = chunks(&text).iter().map(|chunk| chunk.file).collect();
        assert_eq!(names, ["sub/helper.luau", "sub/main.luau"]);
        // a backslash is a character of a name on a POSIX source
        let weird = [("we\\ird.luau", "return 1")];
        let text = build("we\\ird.luau", &memory(&weird), DEFAULT_PATH, &Map::new()).unwrap().text;
        assert_eq!(chunks(&text)[0].file, "we\\ird.luau");
    }

    /// A source whose files are as big as they are asked to be: it never gives a file whole, and notes what it was asked.
    #[derive(Clone)]
    struct Huge(Arc<Mutex<Vec<usize>>>);

    impl ModuleSource for Huge {
        fn read(&self, _: &str) -> Option<Vec<u8>> {
            panic!("a file is read capped, never whole")
        }
        fn exists(&self, path: &str) -> bool {
            path == "main.luau" || path == "lib/big.luau"
        }
        fn is_dir(&self, path: &str) -> bool {
            path.is_empty() || path == "lib"
        }
        fn read_capped(&self, path: &str, cap: usize) -> Option<Vec<u8>> {
            self.0.lock().unwrap().push(cap);
            if path == "main.luau" {
                return Some(b"require('./lib/big')".to_vec());
            }
            // a file of 40 MiB: no more than `cap` bytes of it are made
            Some(vec![b'-'; cap.min(40 * 1024 * 1024)])
        }
    }

    /// A file a path reaches is read no further than the limit leaves room for, and one past it stops the bundle, naming
    /// the file, before the rest is read.
    #[test]
    fn a_file_is_read_no_further_than_the_limit_and_one_past_it_stops_the_bundle() {
        let asked = Arc::new(Mutex::new(Vec::new()));
        let error =
            build("main.luau", &Huge(asked.clone()), DEFAULT_PATH, &Map::new()).unwrap_err().to_string();
        assert_eq!(error, format!("lib/big.luau: {OVER_BY_PATH}"));
        let caps = asked.lock().unwrap().clone();
        assert_eq!(caps.len(), 2);
        assert!(caps.iter().all(|cap| *cap <= MAX_FILES + 1), "{caps:?}");
        // the entry is counted before the next file is read: the room is what it left
        assert!(caps[1] < caps[0], "{caps:?}");
    }

    /// A source of one entry, a configuration file of 40 MiB that is never given whole, and a library folder.
    #[derive(Clone)]
    struct HugeConfig(Arc<Mutex<Vec<(String, usize)>>>);

    impl ModuleSource for HugeConfig {
        fn read(&self, path: &str) -> Option<Vec<u8>> {
            panic!("{path} is read capped, never whole")
        }
        fn exists(&self, path: &str) -> bool {
            ["main.luau", ".luaurc", "lib/a.luau"].contains(&path)
        }
        fn is_dir(&self, path: &str) -> bool {
            path.is_empty() || path == "lib"
        }
        fn read_capped(&self, path: &str, cap: usize) -> Option<Vec<u8>> {
            self.0.lock().unwrap().push((path.to_owned(), cap));
            match path {
                "main.luau" => Some(b"require('@lib/a')".to_vec()),
                ".luaurc" => Some(vec![b' '; cap.min(40 * 1024 * 1024)]),
                _ => Some(b"return 1".to_vec()),
            }
        }
    }

    /// A configuration file is read no further than the limit leaves room for and never decoded past it: the bundle
    /// stops, naming the file.
    #[test]
    fn a_configuration_file_is_read_no_further_than_the_limit_and_one_past_it_stops_the_bundle() {
        let asked = Arc::new(Mutex::new(Vec::new()));
        let error = build("main.luau", &HugeConfig(asked.clone()), DEFAULT_PATH, &Map::new()).unwrap_err();
        assert_eq!(error.to_string(), format!(".luaurc: {OVER_CONFIG}"));
        let asked = asked.lock().unwrap().clone();
        let caps: Vec<usize> =
            asked.iter().filter(|(path, _)| path == ".luaurc").map(|(_, cap)| *cap).collect();
        assert!(!caps.is_empty() && caps.iter().all(|cap| *cap <= MAX_FILES + 1), "{asked:?}");
    }

    /// A source that says a path is outside its folder has nothing there read or evaluated for the bundle: no file
    /// of it is reached and no configuration in it is asked for.
    #[test]
    fn nothing_outside_the_sources_folder_is_reached_or_read() {
        #[derive(Clone)]
        struct Fenced(MemorySource, Arc<Mutex<Vec<String>>>);
        impl ModuleSource for Fenced {
            fn read(&self, path: &str) -> Option<Vec<u8>> {
                self.1.lock().unwrap().push(path.to_owned());
                self.0.read(path)
            }
            fn is_dir(&self, path: &str) -> bool {
                self.0.is_dir(path)
            }
            fn contained(&self, path: &str) -> bool {
                !path.starts_with("out")
            }
        }
        let files = [
            ("main.luau", "return require('./out/x') .. require('./in/y') .. require('@o/x')"),
            (".luaurc", r#"{ "aliases": { "o": "./out" } }"#),
            ("out/x.luau", "return 1"),
            ("out/.luaurc", r#"{ "aliases": {} }"#),
            ("in/y.luau", "return 1"),
        ];
        let read = Arc::new(Mutex::new(Vec::new()));
        let source = Fenced(memory(&files), read.clone());
        let text = build("main.luau", &source, DEFAULT_PATH, &Map::new()).unwrap().text;
        let names: Vec<_> = chunks(&text).iter().map(|chunk| chunk.file).collect();
        assert_eq!(names, ["in/y.luau", "main.luau"]);
        assert!(
            read.lock().unwrap().iter().all(|path| !path.starts_with("out")),
            "{:?}",
            read.lock().unwrap()
        );
    }

    /// The bounds `neoc compile` has on the files it follows and the requires it asks hold for a bundle before the files
    /// beyond them are read, and the failure names the file.
    #[test]
    fn a_bundle_stops_at_the_bound_on_the_files_it_follows_and_the_requires_it_asks() {
        #[derive(Clone)]
        struct Counted(Arc<Mutex<Vec<String>>>, MemorySource);
        impl ModuleSource for Counted {
            fn read(&self, path: &str) -> Option<Vec<u8>> {
                self.0.lock().unwrap().push(path.to_owned());
                self.1.read(path)
            }
            fn is_dir(&self, path: &str) -> bool {
                self.1.is_dir(path)
            }
        }
        // a chain of files, each requiring the next
        let mut chain = vec![("main.luau".to_owned(), "return require('./f0')".to_owned())];
        for n in 0..=MAX_ENTRIES {
            chain.push((format!("f{n}.luau"), format!("return require('./f{}')", n + 1)));
        }
        let files: Vec<(&str, &str)> =
            chain.iter().map(|(file, text)| (file.as_str(), text.as_str())).collect();
        let error = build("main.luau", &memory(&files), DEFAULT_PATH, &Map::new()).unwrap_err().to_string();
        assert_eq!(error, format!("f{}.luau: {OVER_FILES_FOLLOWED}", MAX_ENTRIES - 1));
        // one file with more requires than may be asked: the others are never read
        let many = (0..=MAX_REQUIRES).fold(String::new(), |mut text, n| {
            let _ = writeln!(text, "require('./m{n}')");
            text
        });
        let source =
            Counted(Arc::default(), memory(&[("main.luau", many.as_str()), ("m0.luau", "return 1")]));
        let error = build("main.luau", &source, DEFAULT_PATH, &Map::new()).unwrap_err().to_string();
        assert_eq!(error, format!("main.luau: {OVER_REQUIRES}"));
        assert_eq!(*source.0.lock().unwrap(), ["main.luau"]);
        // collecting stops past the limit
        assert!(literal_requires_within(&many, 10).is_none());
        assert_eq!(literal_requires_within("require('a') require('b')", 2).unwrap().len(), 2);
    }

    /// A computed require's literal part is no file to follow: it keeps its warning, and a file it begins is not read.
    #[test]
    fn a_computed_require_is_a_warning_and_its_literal_part_is_not_followed() {
        #[derive(Clone)]
        struct Counted(Arc<Mutex<Vec<String>>>, MemorySource);
        impl ModuleSource for Counted {
            fn read(&self, path: &str) -> Option<Vec<u8>> {
                self.0.lock().unwrap().push(path.to_owned());
                self.1.read(path)
            }
            fn is_dir(&self, path: &str) -> bool {
                self.1.is_dir(path)
            }
        }
        let source = Counted(
            Arc::default(),
            memory(&[
                (
                    "main.luau",
                    "local suffix = 'x'\nreturn require('./prefix' .. suffix) .. require('mod_' .. suffix)",
                ),
                ("prefix.luau", "return 'unrelated'"),
                ("mod_.luau", "return 'unrelated'"),
            ]),
        );
        let built = build("main.luau", &source, DEFAULT_PATH, &Map::new()).unwrap();
        let names: Vec<_> = chunks(&built.text).iter().map(|chunk| chunk.file).collect();
        assert_eq!(names, ["main.luau"]);
        assert_eq!(*source.0.lock().unwrap(), ["main.luau"]);
        assert_eq!(built.warnings.len(), 2, "{:?}", built.warnings);
        assert!(
            built.warnings.iter().all(|warning| warning.starts_with("main.luau:2:")),
            "{:?}",
            built.warnings
        );
    }

    /// A configuration file is read once however many requires ask for it, and what is given each time is all of it.
    #[test]
    fn a_configuration_file_is_read_once_and_given_whole_each_time() {
        #[derive(Clone)]
        struct Counted(Arc<Mutex<Vec<(String, usize)>>>, MemorySource);
        impl ModuleSource for Counted {
            fn read(&self, path: &str) -> Option<Vec<u8>> {
                self.1.read(path)
            }
            fn is_dir(&self, path: &str) -> bool {
                self.1.is_dir(path)
            }
            fn read_capped(&self, path: &str, cap: usize) -> Option<Vec<u8>> {
                self.0.lock().unwrap().push((path.to_owned(), cap));
                self.1.read_capped(path, cap)
            }
        }
        let files = [
            ("main.luau", "require('@lib/a') require('@lib/b') require('./c') require('@lib/c')"),
            (".luaurc", r#"{ "aliases": { "lib": "./lib" } }"#),
            ("lib/a.luau", "return 1"),
            ("lib/b.luau", "return 1"),
            ("c.luau", "return 1"),
        ];
        let source = Counted(Arc::default(), memory(&files));
        let text = build("main.luau", &source, DEFAULT_PATH, &Map::new()).unwrap().text;
        let names: Vec<_> = chunks(&text).iter().map(|chunk| chunk.file).collect();
        assert_eq!(names, ["c.luau", "lib/a.luau", "lib/b.luau", "main.luau"]);
        let reads = source.0.lock().unwrap().iter().filter(|(path, _)| path == ".luaurc").count();
        assert_eq!(reads, 1);
    }

    #[test]
    fn a_relative_require_that_leaves_the_app_or_finds_no_file_is_left_to_the_engine() {
        let source = memory(&[
            (
                "sub/main.luau",
                "require('../x')
require('../../out')
require('./missing')",
            ),
            ("x.luau", "return 1"),
        ]);
        let built = build("sub/main.luau", &source, DEFAULT_PATH, &Map::new()).unwrap();
        let files: Vec<_> = chunks(&built.text).iter().map(|chunk| chunk.file).collect();
        assert_eq!(files, ["x.luau", "sub/main.luau"]);
        assert_eq!(built.warnings.len(), 1, "{:?}", built.warnings);
        assert!(
            built.warnings[0].starts_with("sub/main.luau: require(\"../../out\") leaves the app's folder")
        );
        // a file with no relative require has no shim, and the shim is a single line
        assert!(!chunks(&built.text)[0].text.contains("__files"));
        assert!(chunks(&built.text)[1].text.starts_with("local require = (function(__require, __files) "));
        assert!(!chunks(&built.text)[1].text.lines().next().unwrap().is_empty());
    }

    #[test]
    fn a_name_the_shim_does_not_know_goes_to_the_engines_require_with_its_arguments() {
        let source = memory(&[
            (
                "main.luau",
                "local a = require('./a')
return require('bare') .. a",
            ),
            ("a.luau", "return 'a'"),
        ]);
        let text = build("main.luau", &source, DEFAULT_PATH, &Map::new()).unwrap().text;
        let error = run_bundle(&text).unwrap_err().to_string();
        assert!(error.contains("module 'bare' not found"), "{error}");
        assert!(error.contains("main.luau:2"), "the line is the file's own: {error}");
    }

    #[test]
    fn a_chunk_keeps_its_files_line_numbers() {
        let source = memory(&[("main.luau", "local a = require('a')\nerror('x')"), ("a.luau", "\nreturn 1")]);
        let text = build("main.luau", &source, DEFAULT_PATH, &Map::new()).unwrap().text;
        let all = chunks(&text);
        assert_eq!(all.last().unwrap().text, "local a = require('a')\nerror('x')");
        assert!(all[0].text.starts_with("do local __module = function(...) \nreturn 1"), "{:?}", all[0]);
        assert!(chunks("print('hi')").is_empty());
    }

    #[test]
    fn the_header_round_trips_and_a_plain_script_has_none() {
        let source = memory(&[("main.luau", "return 1")]);
        let manifest =
            serde_json::from_str::<Map<String, Value>>(r#"{"allow":["@neoc/json"],"note":"]]"}"#).unwrap();
        let text = build("main.luau", &source, DEFAULT_PATH, &manifest).unwrap().text;
        assert!(text.starts_with("--[=[neoc-bundle 1\n"), "{text}");
        assert_eq!(header(&text).unwrap().unwrap(), manifest);
        assert!(header("print('hi')").is_none());
        assert!(header("--[==[neoc-bundle 9\n{}\n]==]").unwrap().is_err());
        assert!(header("--[[neoc-bundle 1\n{}").unwrap().is_err());
    }

    #[test]
    fn a_computed_require_is_a_warning_naming_the_file_and_line() {
        let source = memory(&[
            ("main.luau", "local a = require('a')\nlocal b = require('x' .. n)"),
            ("a.luau", "\n\nreturn require(name)"),
        ]);
        let built = build("main.luau", &source, DEFAULT_PATH, &Map::new()).unwrap();
        assert_eq!(built.warnings.len(), 2, "{:?}", built.warnings);
        for expected in ["a.luau:3:", "main.luau:2:", "can't be included", "looked up at run time"] {
            assert!(
                built.warnings.iter().any(|w| w.contains(expected)),
                "{expected} in {:?}",
                built.warnings
            );
        }
        let assigned = memory(&[("main.luau", "package.path = './x/?.luau;' .. package.path")]);
        let built = build("main.luau", &assigned, DEFAULT_PATH, &Map::new()).unwrap();
        assert!(
            built.warnings.iter().any(|w| w.starts_with("main.luau:1: package.path is assigned")),
            "{:?}",
            built.warnings
        );
        let plain = build("a.luau", &memory(&[("a.luau", "return 1")]), DEFAULT_PATH, &Map::new()).unwrap();
        assert!(plain.warnings.is_empty());
    }

    #[test]
    fn a_missing_entry_is_named() {
        let error = build("main.luau", &memory(&[]), DEFAULT_PATH, &Map::new()).unwrap_err();
        assert_eq!(error.to_string(), "there is no main.luau");
    }

    #[test]
    fn quoting_escapes_what_a_literal_cannot_hold() {
        assert_eq!(quote("a\"b\\c\nd"), r#""a\"b\\c\nd""#);
    }

    /// A name with a control character (C0, DEL or a two-byte C1 one) quotes to a literal Luau reads back as the same
    /// string, so `package.preload[...]` holds the module under the name `require` asks for.
    #[test]
    fn a_quoted_name_reads_back_as_the_same_string() {
        let lua = mlua::Lua::new();
        for name in ["plain", "tab\there", "del\u{7f}", "c1\u{85}name", "nel\u{9f}é"] {
            let back: mlua::LuaString = lua.load(format!("return {}", quote(name))).eval().unwrap();
            assert_eq!(back.as_bytes(), name.as_bytes(), "{name:?}");
        }
    }
}
