//! `neoc compile`: one executable of an app, made from pieces that are already built, with no compiler in it.
//!
//! It is a copy of this `neoc` with a payload appended (`@neoc/compile`'s, see `neoc-vm-lib-compile`): the app as a bundle
//! (the entry and every Luau file it requires, as `neoc bundle` writes them), the modules `neoc.json` allows, and the
//! native libraries among them. A library is found where the bundled scripts' literal `require` of a path or an alias
//! leads inside the app's folder (`require("@my_lib")` with `.luaurc` `{"aliases": {"my_lib": "./native/my_lib"}}`),
//! and is carried at that path with the `.luaurc` files that say so. A grant the bundle requires by its bare name, or
//! that no literal `require` reaches, is looked for on `package.cpath` too (`LUA_CPATH`, and the templates the app's
//! own Luau gives it) where the user's own `cargo build --release` put it, and carried first, so a `require` by the
//! bare name reaches what it did before aliases. What is carried is held to a
//! package's limits (decision 014), and each library is checked from the bytes carried, never opened here. When the
//! executable starts it extracts the libraries to the cache (`native.rs`, the code `neoc run app.zip` uses), reaches
//! each at its path in the app, puts them first on `package.cpath` and loads them as any library, ABI check included.
//! Nothing is built here: a library that is not built yet is an error that says so.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Read as _;
use std::path::{Path, PathBuf};

use clap::Args;
use neoc_package::{
    MAX_ENTRIES, MAX_FILES, MAX_PATH, bundle, literal_cpath_templates, literal_requires,
};
use neoc_vm::PackageConfig;
use neoc_vm::modules::lib::compile::{Allowed, Native, pack_carrying};
use neoc_vm::package::module_of_file;
use neoc_vm::resolve::{NATIVE_EXTENSION, child, expand, normalize, templates};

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

/// Where the native module `name` is found on `cpath`: the first file there, or every file looked for.
fn on_cpath(cpath: &str, name: &str) -> Result<String, Vec<String>> {
    let files: Vec<String> = templates(cpath)
        .map(|template| expand(template, name))
        .collect();
    files
        .iter()
        .find(|file| Path::new(file).is_file())
        .cloned()
        .ok_or(files)
}

/// Why the native module `name` was carried by no `require` and found nowhere on `package.cpath` (`looked`).
fn not_built(name: &str, looked: &[String]) -> String {
    format!(
        "native module `{name}` is allowed in {FILE_NAME} but is not built: looked for {}. Build it first, with \
         `cargo build --release` in its crate, or take it out of \"allow\"",
        looked.join(", ")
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

/// The aliases no `.luaurc` defines: neoc's and Lute's own, and Luau's `@self`.
const RESERVED_ALIASES: [&str; 5] = ["neoc", "lute", "std", "batteries", "self"];

/// What the bundled scripts reach by a literal `require` of a path or an alias, as the executable will resolve it
/// where it runs: the native libraries (their paths, relative to the app's folder and normalised as `require`
/// normalises them, and the file each is), and the `.luaurc` files read on the way, with the bytes read. Only what is
/// inside the app's folder is reached ([`inside`]), and each `.luaurc` is read once, under the limits.
#[derive(Debug, Default, PartialEq, Eq)]
struct Reached {
    libraries: BTreeMap<String, PathBuf>,
    configs: BTreeMap<String, Vec<u8>>,
    /// The names required bare (`require("my_lib")`), which the old lookup on `package.cpath` answers.
    bare: BTreeSet<String>,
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

/// The folder `file` (a normalised path) is in: `""` for the app's folder.
fn folder_of(file: &str) -> &str {
    file.rsplit_once('/').map_or("", |(folder, _)| folder)
}

/// The folder a `require` of `spec` from a file in `folder` names, when it is a path (`./x`, `../x`) or an alias a
/// `.luaurc` defines (`@x`, `@x/y`), with each `.luaurc` read on the way recorded in `configs`. The nearest `.luaurc`
/// that defines the alias wins, from `folder` up to the app's folder, and its value is relative to that file's folder,
/// as Luau has it; alias names are matched whatever their case. Only a `.luaurc` inside the app's folder is read
/// ([`inside`]), once, under the limits. (A `.config.luau` is not read: a library it leads to is looked for on
/// `package.cpath`.)
fn resolve_literal(
    root: &Path,
    spec: &str,
    folder: &str,
    configs: &mut BTreeMap<String, Vec<u8>>,
    budget: &mut Budget,
) -> Result<Option<String>, String> {
    if spec.starts_with("./") || spec.starts_with("../") {
        return Ok(Some(normalize(&child(folder, spec))));
    }
    let Some(named) = spec.strip_prefix('@') else {
        return Ok(None);
    };
    let (alias, rest) = named.split_once('/').unwrap_or((named, ""));
    let alias = alias.to_ascii_lowercase();
    if RESERVED_ALIASES.contains(&alias.as_str()) {
        return Ok(None);
    }
    let mut at = folder.to_owned();
    loop {
        let config = normalize(&child(&at, ".luaurc"));
        if !configs.contains_key(&config)
            && let Some(file) = inside(root, &config)
        {
            let bytes = budget.read(&file, &config)?;
            configs.insert(config.clone(), bytes);
        }
        if let Some(bytes) = configs.get(&config) {
            // a `.luaurc` compile cannot read would carry no library its aliases lead to, and the executable would
            // then not find it: refuse, naming the file, rather than fall back to `package.cpath` without a word
            let json = serde_json::from_slice::<serde_json::Value>(bytes).map_err(|e| {
                format!(
                    "{config}: neoc compile reads aliases as strict JSON and cannot read this file ({e}); \
                     remove any trailing comma or comment"
                )
            })?;
            let value = Some(json).and_then(|json| {
                json.get("aliases")?
                    .as_object()?
                    .iter()
                    .find(|(name, _)| name.to_ascii_lowercase() == alias)
                    .and_then(|(_, value)| value.as_str().map(str::to_owned))
            });
            if let Some(value) = value {
                let base = if value.starts_with('/') {
                    normalize(&value)
                } else {
                    normalize(&child(&at, &value))
                };
                return Ok(Some(if rest.is_empty() {
                    base
                } else {
                    normalize(&child(&base, rest))
                }));
            }
        }
        if at.is_empty() || at == ".." || at.starts_with("../") {
            return Ok(None);
        }
        at = folder_of(&at).to_owned();
    }
}

/// What the bundle `source`'s files reach (see [`Reached`]), read from the app's folder `root` (canonical).
fn reached(root: &Path, source: &str, budget: &mut Budget) -> Result<Reached, String> {
    let mut reached = Reached::default();
    for chunk in bundle::chunks(source) {
        let folder = folder_of(&normalize(chunk.file)).to_owned();
        for spec in literal_requires(chunk.text) {
            let Some(path) = resolve_literal(root, &spec, &folder, &mut reached.configs, budget)?
            else {
                if !spec.starts_with(['@', '.', '/']) {
                    reached.bare.insert(spec);
                }
                continue;
            };
            let library = format!("{path}.{NATIVE_EXTENSION}");
            if let Some(file) = inside(root, &library) {
                reached.libraries.insert(library, file);
            }
        }
    }
    Ok(reached)
}

/// Every Luau configuration file (`.luaurc`, `.config.luau`) in the app's folder `root` (canonical) that `reached` did
/// not read already, added to its `configs` under the limits. The executable reads configuration only from what it
/// carries, so a Luau file it reads from disk where it runs (a `./` path the bundle does not hold) keeps the aliases it
/// has here. Hidden folders are skipped, as a package skips them, and links are not followed.
fn app_configs(root: &Path, reached: &mut Reached, budget: &mut Budget) -> Result<(), String> {
    let walk = walkdir::WalkDir::new(root)
        .follow_links(false)
        .sort_by_file_name()
        .into_iter()
        .filter_entry(|entry| {
            entry.depth() == 0
                || !(entry.file_type().is_dir()
                    && entry.file_name().to_string_lossy().starts_with('.'))
        });
    for entry in walk {
        let entry = entry.map_err(|e| format!("{}: {e}", root.display()))?;
        if !entry.file_type().is_file()
            || !matches!(entry.file_name().to_str(), Some(".luaurc" | ".config.luau"))
        {
            continue;
        }
        let Ok(relative) = entry.path().strip_prefix(root) else {
            continue;
        };
        let path = relative
            .components()
            .map(|part| part.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/");
        if let std::collections::btree_map::Entry::Vacant(slot) = reached.configs.entry(path) {
            let bytes = budget.read(entry.path(), slot.key())?;
            slot.insert(bytes);
        }
    }
    Ok(())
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
/// path or an alias reaches ([`reached`]), and, independently, the one on `cpath` where the old bare-name lookup
/// still applies: the bundle requires the grant by its bare name, or nothing reaches it by a path or an alias (a name
/// built at run time). That one is carried first, so a `require` by the bare name reaches what it did before aliases,
/// and it must be built. An alias-only grant never looks at `cpath`. A file both reach for the same grant is carried
/// once, at its path in the app, where both still reach it. A grant neoc has no such name for is refused before any
/// is looked for.
fn natives(
    reached: &Reached,
    cpath: &str,
    allow: &[String],
    origin: &str,
    budget: &mut Budget,
) -> Result<Vec<Native>, Failure> {
    let mut natives = Vec::new();
    for name in native_grants(allow, origin).map_err(Failure::Refused)? {
        let by_alias = reached
            .libraries
            .keys()
            .any(|path| module_of_file(path) == name);
        let bare = if !by_alias || reached.bare.contains(name) {
            Some(on_cpath(cpath, name).map_err(|looked| Failure::Error(not_built(name, &looked)))?)
        } else {
            None
        };
        for planned in plan(reached, name, bare.as_deref()) {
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

/// The libraries of the grant `name`, in the order carried: the one the bare name chose on `package.cpath` (`bare`)
/// first, since the executable searches its libraries in that order, then each that a path or an alias reaches. When
/// the bare name's file is one an alias reaches too, it is carried once, at its path in the app, and still first.
fn plan(reached: &Reached, name: &str, bare: Option<&str>) -> Vec<Planned> {
    let mut planned: Vec<Planned> = reached
        .libraries
        .iter()
        .filter(|(path, _)| module_of_file(path) == name)
        .map(|(path, file)| Planned {
            file: file.clone(),
            shown: path.clone(),
            carried: path.clone(),
        })
        .collect();
    if let Some(path) = bare {
        let file = std::fs::canonicalize(path).ok();
        let first = match planned
            .iter()
            .position(|reached| Some(&reached.file) == file.as_ref())
        {
            Some(at) => planned.remove(at),
            None => Planned {
                file: PathBuf::from(path),
                shown: path.to_owned(),
                // the file's name, whichever separator the template wrote (`\` on Windows)
                carried: path.rsplit(['/', '\\']).next().unwrap_or(path).to_owned(),
            },
        };
        planned.insert(0, first);
    }
    planned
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
    let source = project.bundle(entry)?;
    let (allow, origin) = granted_in(project.config.as_ref());
    // Where a native library is built is where the app points `package.cpath` (the bundle holds every script), then
    // `LUA_CPATH`.
    let cpath =
        literal_cpath_templates(&source).join(";") + ";" + &PackageConfig::default().cpath();
    let root = std::fs::canonicalize(".").map_err(|e| format!("{}: {e}", args.dir.display()))?;
    let mut budget = Budget::default();
    budget.bundle(source.len())?;
    let mut reached = reached(&root, &source, &mut budget)?;
    app_configs(&root, &mut reached, &mut budget)?;
    let natives = natives(&reached, &cpath, &allow, &origin, &mut budget)?;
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

    fn grants(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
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
        let nowhere = "/nonexistent/neoc-compile-test/?.so";
        let budget = &mut Budget::default();
        let Ok(none) = natives(
            &Reached::default(),
            nowhere,
            &grants(&["@neoc/time", "@lute/system"]),
            "neoc.json",
            budget,
        ) else {
            panic!("a built-in grant was looked for as a library");
        };
        assert!(none.is_empty());
        let Err(Failure::Refused(_)) = natives(
            &Reached::default(),
            nowhere,
            &grants(&["lib:json"]),
            "neoc.json",
            budget,
        ) else {
            panic!("lib:json was not refused");
        };
        let Err(Failure::Error(missing)) = natives(
            &Reached::default(),
            nowhere,
            &grants(&["my_lib"]),
            "neoc.json",
            budget,
        ) else {
            panic!("an unbuilt library was not reported");
        };
        assert!(
            missing.contains("native module `my_lib` is allowed in neoc.json but is not built"),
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

    #[test]
    fn a_luaurc_compile_cannot_read_is_refused_by_name() {
        let (_dir, root) = app(&[("src/.luaurc", r#"{"aliases": {"libs": "./native",},}"#)]);
        let refused = resolve_literal(
            &root,
            "@libs/my_lib",
            "src",
            &mut BTreeMap::new(),
            &mut Budget::default(),
        )
        .unwrap_err();
        assert!(
            refused.starts_with("src/.luaurc: neoc compile reads aliases as strict JSON"),
            "{refused}"
        );
    }

    #[test]
    fn every_configuration_in_the_app_is_carried_but_hidden_folders() {
        let (_dir, root) = app(&[
            (".luaurc", "{}"),
            ("lib/.luaurc", r#"{"aliases":{"x":"./x"}}"#),
            ("lib/deep/.config.luau", "return {}"),
            (".git/.luaurc", "{}"),
            ("lib/main.luau", "return 1"),
        ]);
        let mut reached = Reached::default();
        reached
            .configs
            .insert(".luaurc".to_owned(), b"as read".to_vec());
        app_configs(&root, &mut reached, &mut Budget::default()).unwrap();
        assert_eq!(
            reached.configs.keys().collect::<Vec<_>>(),
            [".luaurc", "lib/.luaurc", "lib/deep/.config.luau"]
        );
        assert_eq!(reached.configs[".luaurc"], b"as read");
    }

    #[test]
    fn a_path_is_relative_to_the_requiring_files_folder() {
        let (_dir, root) = app(&[]);
        let mut configs = BTreeMap::new();
        let mut resolve = |spec, folder| {
            resolve_literal(&root, spec, folder, &mut configs, &mut Budget::default()).unwrap()
        };
        assert_eq!(resolve("./native/x", "").as_deref(), Some("native/x"));
        assert_eq!(resolve("../x", "src/a").as_deref(), Some("src/x"));
        assert_eq!(resolve("x", ""), None);
        assert_eq!(resolve("@x", ""), None);
        assert!(configs.is_empty());
    }

    #[test]
    fn the_nearest_luaurc_that_defines_an_alias_wins_relative_to_its_folder() {
        let top = r#"{"aliases": {"Libs": "./native", "top": "/opt/x"}}"#;
        let (_dir, root) = app(&[
            (".luaurc", top),
            ("src/.luaurc", r#"{"aliases": {"other": "./o"}}"#),
            ("src/deep/.luaurc", r#"{"aliases": {"libs": "../vendor"}}"#),
        ]);
        let mut configs = BTreeMap::new();
        let resolve = |spec, folder, configs: &mut BTreeMap<String, Vec<u8>>| {
            resolve_literal(&root, spec, folder, configs, &mut Budget::default()).unwrap()
        };
        assert_eq!(
            resolve("@libs/my_lib", "src", &mut configs).as_deref(),
            Some("native/my_lib")
        );
        assert_eq!(
            configs.keys().collect::<Vec<_>>(),
            [".luaurc", "src/.luaurc"]
        );
        assert_eq!(configs[".luaurc"], top.as_bytes());
        assert_eq!(
            resolve("@LIBS/my_lib", "src/deep", &mut configs).as_deref(),
            Some("src/vendor/my_lib")
        );
        assert_eq!(resolve("@top", "", &mut configs).as_deref(), Some("/opt/x"));
        assert_eq!(resolve("@missing/x", "src", &mut configs), None);
        assert_eq!(resolve("@neoc/fs", "", &mut configs), None);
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
        let reached = reached(&root, source, budget).unwrap();
        assert_eq!(
            reached.libraries,
            BTreeMap::from([(library.clone(), root.join(&library))])
        );
        assert_eq!(reached.configs.keys().collect::<Vec<_>>(), [".luaurc"]);
        // only the grant's own library is carried, and it is checked first, from the bytes read: this one is not a
        // library
        assert!(plan(&reached, "other", None).is_empty());
        let Err(Failure::Error(refused)) =
            natives(&reached, "", &grants(&["my_lib"]), "neoc.json", budget)
        else {
            panic!("a file that is not a library was carried");
        };
        assert!(refused.contains("is not a shared library"), "{refused}");
    }

    /// The library the bare name chose on `package.cpath` is carried first, ahead of every one an alias reaches, and
    /// once when an alias reaches that same file, which keeps its path in the app; without a bare-name choice, only
    /// what the aliases reach, in path order.
    #[test]
    fn the_bare_names_library_is_carried_first_and_once() {
        let library = |path: &str| format!("{path}.{NATIVE_EXTENSION}");
        let (_dir, root) = app(&[
            (library("a/my_lib").as_str(), "a"),
            (library("b/my_lib").as_str(), "b"),
            (library("build/my_lib").as_str(), "c"),
        ]);
        let reached = Reached {
            libraries: [library("a/my_lib"), library("b/my_lib")]
                .into_iter()
                .map(|path| (path.clone(), root.join(path)))
                .collect(),
            ..Reached::default()
        };
        let carried = |bare: Option<&Path>| -> Vec<String> {
            let bare = bare.map(|path| path.to_string_lossy().into_owned());
            plan(&reached, "my_lib", bare.as_deref())
                .into_iter()
                .map(|planned| planned.carried)
                .collect()
        };
        assert_eq!(carried(None), [library("a/my_lib"), library("b/my_lib")]);
        assert_eq!(
            carried(Some(&root.join(library("build/my_lib")))),
            [library("my_lib"), library("a/my_lib"), library("b/my_lib")]
        );
        assert_eq!(
            carried(Some(&root.join(library("b/my_lib")))),
            [library("b/my_lib"), library("a/my_lib")]
        );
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
        let reached = reached(&root, source, &mut Budget::default()).unwrap();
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

    #[test]
    fn any_other_failure_is_reported_as_an_error_line() {
        let failure = Failure::from("main.luau: there is no script to run (--entry)".to_owned());
        assert_eq!(
            failure.report(),
            "error: main.luau: there is no script to run (--entry)"
        );
    }
}
